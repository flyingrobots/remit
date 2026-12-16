"""[AI] Per-receipt checks must catch tampering even when both readers agree."""

import unittest
from hashlib import sha256

from compare import Observation
from replay import match


class CompareBytes(unittest.TestCase):
    def test_refusal_has_no_receipt_but_still_has_restriction(self) -> None:
        rejected = Observation(
            "-",
            "-",
            "-",
            "fork",
            "rejected",
            "X",
            "-",
            "-",
            "-",
            "-",
            b"WITHHELD".hex(),
            "1",
            "2",
        )
        match(rejected, rejected)
        extra = rejected._replace(restricted=b"WITHHELD\n".hex())
        with self.assertRaisesRegex(ValueError, "disclosure"):
            match(extra, extra)
        leak = rejected._replace(receipt="00")
        with self.assertRaisesRegex(ValueError, "receipt"):
            match(leak, leak)

    def test_shared_fabrication_fails(self) -> None:
        raw = b"wrong bytes"
        obs = Observation(
            "10000",
            "111110",
            "-",
            "evaluate",
            "admitted",
            "A",
            "7",
            "00" * 32,
            sha256(raw).hexdigest(),
            raw.hex(),
            b"WITHHELD".hex(),
            "1",
            "2",
        )
        with self.assertRaisesRegex(ValueError, "frame"):
            match(obs, obs)
        corrupt = obs._replace(digest="01" * 32)
        with self.assertRaisesRegex(ValueError, "digest"):
            match(corrupt, corrupt)
