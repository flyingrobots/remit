"""Run one or all frozen Remit studies against a fresh private working copy."""

import os
import shutil
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

INPUTS = Path(__file__).resolve().parent
PY = (sys.executable, "-BS")
CARGO = ("cargo", "--locked", "--offline")


class Fixtures(unittest.TestCase):
    root: Path
    work: Path

    @classmethod
    def setUpClass(cls) -> None:
        temp = TemporaryDirectory(prefix="remit-")
        cls.addClassCleanup(temp.cleanup)
        cls.work = Path(temp.name)
        cls.root = cls.work / "remit"
        os.environ["CARGO_TARGET_DIR"] = str(cls.root / "target")
        os.environ["CARGO_BUILD_BUILD_DIR"] = str(cls.root / "build")
        os.environ["REMIT_ROOT"] = str(cls.root)
        os.environ["REMIT_PYTHON"] = sys.executable
        os.environ["CAPTURE"] = str(cls.work / "capture")
        shutil.copytree(
            INPUTS / "remit", cls.root, ignore=shutil.ignore_patterns("target")
        )
        cls.call(*CARGO, "build", "--example", "portable")

    @classmethod
    def call(
        cls, *args: str, cwd: Path | None = None, save: Path | None = None
    ) -> None:
        folder = cls.root if cwd is None else cwd
        if save is None:
            subprocess.run(args, cwd=folder, check=True, timeout=300)
        else:
            with save.open("xb") as output:
                subprocess.run(args, cwd=folder, check=True, timeout=90, stdout=output)

    def equal_file(self, expected: Path, actual: Path) -> None:
        if expected.read_bytes() != actual.read_bytes():
            self.fail(f"{actual.name} differs from {expected.name}")

    def test_portable(self) -> None:
        self.call(*CARGO, "test", "--quiet")
        output = self.work / "portable"
        output.mkdir()
        for key, folder, profile in (
            ("2", "portable", "2"),
            ("9", "portable", "9"),
            ("j", "portable/jim", "2"),
        ):
            self.call(
                *PY, "portable/consume.py", folder, profile, save=output / ("p" + key)
            )
            self.call(
                "target/debug/examples/portable",
                folder,
                profile,
                save=output / ("r" + key),
            )
        self.call(*PY, "portable/compare.py", str(output), save=output / "comparison")
        omitted = [
            row
            for row in (output / "comparison").read_bytes().splitlines(keepends=True)
            if row.count(b"\t") == 3 and b"-minus-" in row.partition(b"\t")[0]
        ]
        self.assertEqual(len(omitted), 31)
        self.assertEqual(
            b"".join(omitted), (self.root / "portable/omissions.tsv").read_bytes()
        )

        for command, pattern in (
            (
                (*PY, "portable/consume.py"),
                rb"Median ns per world,[^\n]+\n\d+ \d+ \d+ \d+\n",
            ),
            (("target/debug/examples/portable",), rb"(?:\d+ ns\n){3}"),
        ):
            with self.subTest(reader=command[0]):
                full = subprocess.run(
                    [*command, "portable", "measure"],
                    cwd=self.root,
                    capture_output=True,
                    check=True,
                    timeout=90,
                )
                self.assertRegex(full.stdout, b"^" + pattern + b"$")
                empty = subprocess.run(
                    [*command, "portable/jim", "measure"],
                    cwd=self.root,
                    capture_output=True,
                    check=False,
                    timeout=90,
                )
                self.assertNotEqual(empty.returncode, 0)
                self.assertEqual(empty.stdout, b"")
                self.assertIn(b"512 benchmark worlds", empty.stderr)
                self.assertNotIn(b"Traceback", empty.stderr)

    def test_oracle(self) -> None:
        self.call(*PY, "-m", "unittest", "discover", "-s", "study")
        output = self.work / "forecasts"
        self.call(*PY, "study/repeat.py", str(output))
        self.equal_file(
            self.root / "study/results-v2.tsv", output / "second/results.tsv"
        )

        self.call(
            *PY, "-m", "rulings.compare_pair", str(output), cwd=self.root / "study"
        )

    def test_invocation(self) -> None:
        out = self.work / "capture"
        out.mkdir()
        probe = INPUTS / "parley/probe"
        self.call(
            "bun",
            "--no-install",
            "test",
            "authority.test.ts",
            "review.test.ts",
            cwd=probe,
        )
        self.equal_file(probe / "predictions.tsv", out / "observations.tsv")

    def test_history(self) -> None:
        self.call(*PY, "-m", "unittest", "discover", "-s", "history")
        provider = str(
            shutil.copytree(INPUTS / "warp", self.work / "warp", symlinks=True)
        )
        output = self.work / "history"
        self.call(*PY, "history/verify.py", provider)
        self.call(*PY, "history/compare_history.py", provider, str(output))
        self.equal_file(self.root / "history/comparison.tsv", output / "comparison.tsv")
        for case in ("verify_adapter", "verify_cases"):
            self.call(*PY, f"history/{case}.py", provider, str(output))
        self.call(*PY, "history/twins.py", provider, str(self.work / "twins"))


if __name__ == "__main__":
    os.umask(0o077)
    os.environ["CARGO_INCREMENTAL"] = "0"
    os.environ["CARGO_NET_OFFLINE"] = "true"
    suite = sys.argv[1:]
    if suite not in (
        [],
        ["all"],
        ["portable"],
        ["oracle"],
        ["invocation"],
        ["history"],
    ):
        raise SystemExit("Choose all, portable, oracle, invocation or history")
    tests = [] if suite in ([], ["all"]) else ["Fixtures.test_" + suite[0]]
    unittest.main(argv=[sys.argv[0], "-v", *tests])
