"""[AI] Cases and obligations from the accepted study, Tables 1, 4, 5 and 7."""

import unittest

from controls import controls
from freeze import frozen, manifest, negative, trials


class Freeze(unittest.TestCase):
    def test_all_numbered_predictions_are_fixed(self) -> None:
        groups = [
            "UUDA",
            "D",
            "AUD",
            "UD",
            "ADD",
            "DUUX",
            "UXUUXX",
            "XXA",
            "ADAUAX",
            "UUAD",
            "IADA",
            "UAIAD",
            "DDU",
        ]
        names = controls()
        self.assertEqual(sorted(names), list(range(1, 49)))
        self.assertEqual(
            "".join(names[n].expected for n in sorted(names)), "".join(groups)
        )

    def test_omissions_match_hidden_worlds_byte_for_byte(self) -> None:
        inputs = {(t.key, t.variant): t.packet for t in trials()}
        self.assertGreater(len(inputs), 112)
        for a, b in [(1, 2), (46, 47)]:
            self.assertEqual(inputs[f"C{a:02}", "base"], inputs[f"C{b:02}", "base"])
        self.assertEqual(inputs["C03", "omit-v"], inputs["C04", "omit-v"])
        self.assertEqual(inputs["C06", "omit-b"], inputs["C07", "base"])
        self.assertEqual(inputs["C06", "omit-w"], inputs["C09", "base"])

    def test_bad_comparator_gets_both_definitive_answers_wrong(self) -> None:
        self.assertEqual(negative(), [(4, "D", "A"), (8, "A", "D")])

    def test_replay_finds_the_expected_original(self) -> None:
        rows = trials()
        self.assertTrue(rows)
        for t in rows:
            if t.variant == "base":
                self.assertEqual(t.prediction().verdict, t.case.expected, t.key)

    def test_each_artifact_has_a_separate_prediction(self) -> None:
        self.assertEqual(sum(t.variant == "base" for t in trials()), 112)
        for t in trials():
            if t.variant == "base":
                variants = [x for x in trials() if x.key == t.key]
                self.assertEqual(len(variants), 3 + len(t.packet.delivery))
                self.assertEqual(len({x.variant for x in variants}), len(variants))

    def test_manifest_reproduces_the_sealed_study(self) -> None:
        self.assertTrue(manifest())
        self.assertEqual(frozen(), manifest())
