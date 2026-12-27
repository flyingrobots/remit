"""[AI] Demand pre-deduplication limits and an independent traversal budget."""

import unittest

from bounds import charge, ingress
from freeze import trials


class Limits(unittest.TestCase):
    def test_cost_includes_all_visits_and_final_resolution(self) -> None:
        controls = {t.key: t for t in trials() if t.variant == "base"}
        for key, units in [
            ("C14", 1),
            ("C06", 7),
            ("C04", 12),
            ("C12", 12),
            ("C42", 3),
            ("C44", 8),
        ]:
            self.assertEqual(charge(controls[key]), units, key)

    def test_byte_and_occurrence_limits_are_independent(self) -> None:
        first = trials()[0].packet
        rows = ingress(first)
        self.assertEqual([len(s) for s in rows[:2]], [65536, 65537])
        self.assertEqual([len(s.split()) for s in rows[2:]], [64, 65])
        for raw in rows:
            self.assertEqual(set(raw.split()), set(first.delivery))
