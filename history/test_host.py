"""Checks for the D1 history boundary, independent of the readers."""

import unittest

from host import Target, Writer, decode, recover


class Inventory(unittest.TestCase):
    header = "d1.e1.registered.base.2.1"

    def target(self) -> Target:
        return Target(
            self.header,
            "a" * 40,
            tuple(
                Writer(n, ("1" * 40,) if n == "r" else ("1" * 40, "2" * 40))
                for n in "urwvb"
            ),
        )

    def test_order_is_the_authenticated_slot_position(self) -> None:
        records = [
            "row\tsecond\tw\t2\tx7",
            "row\tfirst\tw\t1\t-",
            "end\t2\ttick:1\tadmission:1",
        ]
        view = decode(records)
        self.assertEqual(recover(self.target(), {"w": view}), {"w": "w/1/-/2/x7/end"})
        self.assertNotIn("v", recover(self.target(), {"w": view}))

    def test_empty_needs_a_covered_position(self) -> None:
        records = [
            "row\tfirst\tv\t1\t-",
            "row\tsecond\tv\t2\t-",
            "end\t2\ttick:1\tadmission:1",
        ]
        self.assertEqual(
            recover(self.target(), {"v": decode(records)})["v"], "v/1/-/2/-/end"
        )
        for bad in (
            records[:-1],
            records[1:],
            records[:1] + ["end\t1\ttick:1\tadmission:1"],
            [records[0], records[0], records[2]],
            [records[0], "row\tsecond\tv\t1\ta4,a5", records[2]],
        ):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                recover(self.target(), {"v": decode(bad)})

    def test_retirement_comes_from_the_target(self) -> None:
        only = decode(["row\tone\tr\t1\t-", "end\t1\ttick:1\tadmission:1"])
        self.assertEqual(recover(self.target(), {"r": only}), {"r": "r/1/-/2/-/end"})
        with self.assertRaises(ValueError):
            recover(self.target(), {"w": only})
        with self.assertRaises(ValueError):
            Target(self.header, "a" * 40, self.target().writers[:-1])
