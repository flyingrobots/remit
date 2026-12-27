"""[AI] Reader fixtures constructed without the generator or the Rust host."""

import unittest
from hashlib import sha256

from reader import observe


class OfflineReader(unittest.TestCase):
    target = "d1.e1.registered.base.2.1"
    ranges = ("u/1/a1,a2,a3/2/-/end", "v/1/-/2/-/end", "b/1/-/2/-/end", "r/1/-/2/-/end")

    def read(self, *extras: str, fuel: int = 4096, output: int = 131072) -> list[str]:
        sources = self.ranges + extras
        trust = self.target
        for record in sources:
            if "/" in record:
                pin = sha256(f"{self.target}|{record}".encode()).hexdigest()
                trust += f" {record[0]}={pin}"
        return observe(trust, " ".join((*sources, "fresh.2")), fuel, output).split("\t")

    def test_receipt_with_unknown_standing(self) -> None:
        fields = self.read()
        self.assertEqual(fields[:2], ["10?00", "1?1110"])
        self.assertEqual(fields[5:7], ["U", "7"])
        self.assertEqual(sha256(bytes.fromhex(fields[9])).hexdigest(), fields[8])
        self.assertEqual(bytes.fromhex(fields[10]), b"WITHHELD")

    def test_positive_and_negative_registration(self) -> None:
        self.assertEqual(self.read("w/1/-/2/-/end")[5:7], ["A", "7"])
        self.assertEqual(
            self.read("w/1/-/2/x7/end", "report.6.2.u")[2:4],
            ["report.6.2.u=office.false", "evaluate"],
        )
        self.assertEqual(self.read("w/1/-/2/x7/end")[5:7], ["D", "8"])

    def test_limits_are_distinct(self) -> None:
        self.assertEqual(self.read("w/1/-/2/-/end", fuel=6)[5:7], ["U", "6"])
        self.assertEqual(self.read(output=200)[5:7], ["U", "7"])
        self.assertEqual(self.read(output=1)[5:7], ["E", "-"])
        self.assertEqual(self.read(*(["fresh.2"] * 60))[3], "oversize")

    def test_bad_source_is_not_a_judgment(self) -> None:
        self.assertEqual(
            observe(self.target, self.ranges[0], 4096, 131072).split("\t")[3:6],
            ["binding", "rejected", "X"],
        )
        self.assertEqual(self.read("root.9")[6:10], ["-"] * 4)
