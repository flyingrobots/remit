"""[AI] Guard against agreement on an unsupported answer."""

import unittest

from compare import Observation, premises, supported
from freeze import trials


class Compare(unittest.TestCase):
    def test_shared_error_in_inputs_fails_first(self) -> None:
        row = trials()[0]
        expected = row.prediction()
        record = Observation(
            *expected[1:],
            "admitted",
            expected.verdict,
            "0",
            "-",
            "-",
            "-",
            "5749544848454c44",
            "10",
            "20",
        )
        premises(row, record, record)
        bad = record._replace(flags="000000")
        with self.assertRaisesRegex(ValueError, "flags"):
            premises(row, bad, bad)

    def test_support_uses_the_independent_finite_function(self) -> None:
        for t in trials():
            if t.key.startswith("F") and t.variant == "base":
                self.assertTrue(supported(t, t.prediction().verdict))
                self.assertFalse(
                    supported(t, "A" if t.prediction().verdict != "A" else "D")
                )

    def test_irrelevant_dispute_cannot_settle_unknown_freshness(self) -> None:
        row = next(t for t in trials() if (t.key, t.variant) == ("C38", "omit-0"))
        self.assertTrue(supported(row, "U"))
        self.assertFalse(supported(row, "I"))
        self.assertFalse(supported(row, "A"))
