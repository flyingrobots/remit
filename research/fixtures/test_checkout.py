"""Check the bytes Git writes before the fixture runner sees the checkout."""

import subprocess
import unittest
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from stage import ROOT, stage_remit


class Checkout(unittest.TestCase):
    def test_pins_survive_checkout(self) -> None:
        for convert in ("true", "false"):
            with self.subTest(autocrlf=convert), TemporaryDirectory() as tmp:
                tree = Path(tmp).resolve() / "checkout"
                tree.mkdir()
                subprocess.run(
                    [
                        "git",
                        "-c",
                        f"core.autocrlf={convert}",
                        "checkout-index",
                        "--all",
                        f"--prefix={tree}/",
                    ],
                    cwd=ROOT,
                    check=True,
                    timeout=30,
                )
                staged = Path(tmp) / "staged"
                stage_remit(tree, staged)
                for line in (
                    (staged / "study/forecast-v2.sha256")
                    .read_text("ascii")
                    .splitlines()
                ):
                    digest, name = line.split("  ", 1)
                    self.assertEqual(
                        sha256((staged / name).read_bytes()).hexdigest(), digest, name
                    )
                packet = tree / "research/portable/jim/historical.mktctx"
                self.assertEqual(
                    packet.read_bytes(), (staged / "portable/jim/historical.mktctx").read_bytes()
                )
                data = packet.read_bytes()
                packet.write_bytes(bytes([data[0] ^ 1]) + data[1:])
                with self.assertRaisesRegex(
                    ValueError, "Frozen input changed: portable/jim/"
                ):
                    stage_remit(tree, Path(tmp) / "changed")
