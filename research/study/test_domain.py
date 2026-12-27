"""[AI] Source owner checks derived from the registered-domain law."""

import hashlib
import unittest

from domain import History, source_law


class Domain(unittest.TestCase):
    def test_all_effective_sources_are_selected_before_delivery(self) -> None:
        for world in range(8):
            for cut in (1, 2):
                with self.subTest(world=world, cut=cut):
                    history = History(world, cut=cut)
                    self.assertEqual(set(history.originals()), set("urwvb"))
                    for name, raw in history.originals().items():
                        self.assertEqual(raw.split("/")[0], name)
                        self.assertTrue(raw.endswith("/end"))
                        head = hashlib.sha256(
                            (source_law(history) + "|" + raw).encode()
                        )
                        self.assertIn(
                            f"{name}={head.hexdigest()}", history.view("wvb").trust
                        )
                    self.assertEqual(
                        history.originals(), History(world, cut=cut).originals()
                    )

    def test_only_three_sources_change_at_the_later_cut(self) -> None:
        for name, bit in zip("wvb", (4, 2, 1), strict=True):
            for world in range(8):
                first = History(world, cut=1).originals()
                second = History(world).originals()
                changed = History(world ^ bit).originals()
                self.assertEqual([k for k in second if changed[k] != second[k]], [name])
                for k in first:
                    self.assertTrue(
                        second[k].startswith(first[k].removesuffix("end") + "2/")
                    )
                self.assertEqual(first, History(0, cut=1).originals())

    def test_producer_cannot_enroll_a_source(self) -> None:
        packet = History(7).view("v")
        self.assertEqual(packet.trust, packet.with_delivery(("root.9",)).trust)
        self.assertNotIn("w=", packet.trust)
        self.assertNotIn("b=", packet.trust)
        self.assertNotIn("/x7/", packet.line())
        self.assertNotIn("/k8/", packet.line())
