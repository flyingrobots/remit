"""The provider certificate and independent roster answer different questions."""

import unittest

from bridge import bind, compare_union
from host import decode


class Bridge(unittest.TestCase):
    def test_terminal_evidence_does_not_change_the_roster(self) -> None:
        u = decode(["row\tfirst\tu\t1\ta1,a2,a3", "end\t1\ttick:a\tadmission:a"])
        empty = decode(["end\t0\ttick:b\tadmission:b"])
        self.assertEqual(compare_union(u, {"u": u}), "rwvb")
        with self.assertRaisesRegex(ValueError, "inventory"):
            compare_union(empty, {"u": u})
        with self.assertRaisesRegex(ValueError, "inventory"):
            compare_union(u, {})

    def test_recognized_heads_do_not_replace_original_content(self) -> None:
        trusted = "d1.e1.registered.base.2.1"
        with self.assertRaisesRegex(ValueError, "body"):
            bind(trusted + " w=" + "0" * 64, {"w": "w/1/-/2/-/end"}, ("fresh.2",))
        self.assertEqual(
            bind(trusted + " v=" + "0" * 64, {}, ("fresh.2",)), trusted + "\tfresh.2"
        )
