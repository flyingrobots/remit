"""Preserve the original disagreement and test the repair in a separate tree."""

import os
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from shutil import copyfile
from tempfile import TemporaryDirectory

from compare import check
from isolate import HERE
from rulings.check_overlay import FOLDER, verify_rows

ROOT = HERE.parent


def compare_pair(historical: Path) -> None:
    for name in ("baseline.sha256", "comparison.sha256"):
        for line in (FOLDER / name).read_text("ascii").splitlines():
            digest, path = line.split("  ", 1)
            check(sha256((ROOT / path).read_bytes()).hexdigest() == digest, path)
    # Keep Cargo under the staged vendor configuration during offline replay.
    with TemporaryDirectory(dir=ROOT) as scratch:
        work = Path(scratch).resolve()
        verify_rows("original.tsv", work / "original")
        tree = work / "copy"
        for pattern in (
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "clippy.toml",
            "src/**/*.rs",
            "tests/coverage.rs",
            "tests/coverage/*.rs",
            "study/*.py",
            "study/*.tsv",
            "study/rulings/*.py",
            "study/rulings/*.tsv",
        ):
            for source in ROOT.glob(pattern):
                target = tree / source.relative_to(ROOT)
                target.parent.mkdir(parents=True, exist_ok=True)
                copyfile(source, target)
        subprocess.run(
            ["git", "apply", str(FOLDER / "candidate.patch")],
            cwd=tree,
            check=True,
            timeout=30,
            env={"PATH": os.environ["PATH"], "GIT_CEILING_DIRECTORIES": str(work)},
        )
        subprocess.run(
            [
                sys.executable,
                "-BS",
                "-m",
                "unittest",
                "-v",
                "rulings.test_scope",
                "rulings.check_overlay",
            ],
            cwd=tree / "study",
            check=True,
            timeout=600,
            env={
                **os.environ,
                "REMIT_RULINGS_OUT": str(work),
                "REMIT_RULINGS_HISTORY": str(historical.resolve(strict=True)),
                "CARGO_TARGET_DIR": str(tree / "target"),
                "CARGO_BUILD_BUILD_DIR": str(tree / "build"),
            },
        )


if __name__ == "__main__":
    compare_pair(Path(sys.argv[1]))
