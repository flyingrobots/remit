"""[AI] The independent predictions in Tables 3–5 are test oracles."""

import unittest
from collections import Counter

from oracle import allows, possible, predict, refinements, rows, witness


class Oracle(unittest.TestCase):
    def test_exactly_the_visible_partition_survives(self) -> None:
        deliveries = rows()
        self.assertEqual(len(deliveries), 64)
        inputs: dict[str, set[str]] = {}
        for row in deliveries:
            inputs.setdefault(row.view, set()).add(row.packet.line())
        self.assertEqual(len(inputs), 27)
        self.assertEqual(len({line for group in inputs.values() for line in group}), 27)
        self.assertTrue(all(len(s) == 1 for s in inputs.values()))

    def test_every_class_has_the_predicted_weight(self) -> None:
        histogram = Counter(r.view for r in rows())
        self.assertEqual(Counter(map(predict, histogram)), {"A": 5, "D": 11, "U": 11})
        self.assertEqual(
            Counter(predict(r.view) for r in rows()), {"A": 7, "D": 19, "U": 38}
        )
        for key, count in histogram.items():
            self.assertEqual(count, 2 ** key.count("?"))
            self.assertEqual(
                {r.world for r in rows() if r.view == key}, set(possible(key))
            )

    def test_counterexamples_differ_in_one_consequential_fact(self) -> None:
        mixed = {r.view for r in rows() if predict(r.view) == "U"}
        self.assertEqual(len(mixed), 11)
        for key in mixed:
            yes, no = witness(key)
            self.assertIn(yes, possible(key))
            self.assertIn(no, possible(key))
            self.assertEqual((allows(yes), allows(no)), (True, False))
            self.assertEqual((yes ^ no).bit_count(), 1)

    def test_revealing_one_fact_preserves_a_definite_answer(self) -> None:
        edges = refinements()
        self.assertEqual(len(set(edges)), 54)
        for before, after in edges:
            self.assertEqual(before.count("?"), after.count("?") + 1)
            self.assertLess(set(possible(after)), set(possible(before)))
            if predict(before) != "U":
                self.assertEqual(predict(after), predict(before))

    def test_open_standing_does_not_imply_open_enumeration(self) -> None:
        self.assertEqual(
            [predict(x) for x in ("?00", "?10", "1?0", "10?")], list("UAUD")
        )

    def test_no_compatible_world_is_a_fixture_error(self) -> None:
        with self.assertRaises(ValueError):
            predict("X00")
