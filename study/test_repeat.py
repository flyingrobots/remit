"""A change to reader bytes, inputs or the forecast must block success."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from repeat import unchanged, verify_freeze


class Rerun(unittest.TestCase):
    def test_frozen_participants(self) -> None:
        self.assertGreaterEqual(verify_freeze(), 24)

    def test_replay_discards_only_timing(self) -> None:
        with TemporaryDirectory() as directory:
            a = Path(directory) / "left"
            b = Path(directory) / "right"
            line = "\t".join(["same"] * 11)
            a.write_text(line + "\t12\t15\n")
            b.write_text(line + "\t20\t27\n")
            unchanged(a, b)
            b.write_text(line.replace("same", "other", 1) + "\t20\t27\n")
            with self.assertRaises(ValueError):
                unchanged(a, b)
            b.write_bytes(b"")
            with self.assertRaises(ValueError):
                unchanged(a, b)
