"""[AI] The finding must distinguish completed comparisons from a full pass."""

import unittest

from run import conclusion, verify_inputs


class Summary(unittest.TestCase):
    def test_one_forecast_mismatch_blocks_a_pass(self) -> None:
        self.assertEqual(conclusion([]), "match")
        self.assertEqual(conclusion(["C38"]), "mismatch")

    def test_originals_and_ledger_still_match_the_freeze(self) -> None:
        self.assertEqual(verify_inputs(), 1110)
