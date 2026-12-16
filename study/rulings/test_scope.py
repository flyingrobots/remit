"""Compare both unlabelled readers with the eight independently frozen predictions."""

import os
import unittest
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from compare import occurrence, premises, supported
from controls import Case
from domain import History, Packet
from forecast_v2 import Revised
from isolate import executable, paired
from replay import match

FORECAST = Path(__file__).with_name("forecast.tsv")
PIN = "d0f744a7b3467cc1df743851b239fb169008c5f420895d5bdadfe8640e056f7d"


class Rulings(unittest.TestCase):
    def cases(self) -> list[list[str]]:
        raw = FORECAST.read_bytes()
        self.assertEqual(sha256(raw).hexdigest(), PIN)
        cases = [line.split("\t") for line in raw.decode("ascii").splitlines()[1:]]
        self.assertEqual(len(cases), 8)
        return cases

    def trial(self, row: list[str]) -> Revised:
        owner = (
            History(0, cut=1, law="final", initial="-")
            if row[0].startswith("T")
            else History(0, request="apply", law="final", initial="a6")
        )
        packet = Packet(row[6], tuple(row[7].split()))
        self.assertEqual(owner.view("wb", delivery=packet.delivery[1:-4]), packet)
        return Revised(row[0], Case(owner, packet, "-", "unlabelled"), "base", packet)

    def test_dispute_audit(self) -> None:
        for row in self.cases():
            if row[3] == "conflict":
                self.assertTrue(supported(self.trial(row), row[4]), row[0])

    def test_forecast_model(self) -> None:
        for row in self.cases():
            key = row[0]
            with self.subTest(case=key):
                predicted = self.trial(row).prediction()
                self.assertEqual(
                    (
                        predicted.sources,
                        predicted.flags,
                        predicted.disposition,
                        predicted.verdict,
                    ),
                    tuple(row[1:5]),
                )

    def test_scope(self) -> None:
        cases = self.cases()
        inputs = ["\t".join(row[6:]) for row in cases]
        with TemporaryDirectory() as scratch:
            folder = Path(os.environ.get("REMIT_RULINGS_OUT", scratch)) / "readers"
            rust, python = paired(executable(), folder, inputs)
            self.assertEqual((len(rust), len(python)), (8, 8))
            for reader, results in (("Rust", rust), ("Python", python)):
                for row, observed in zip(cases, results, strict=True):
                    key = row[0]
                    with self.subTest(reader=reader, case=key):
                        self.assertEqual(
                            (
                                observed.sources,
                                observed.flags,
                                observed.disposition,
                                observed.answer,
                                observed.units,
                            ),
                            tuple(row[1:6]),
                        )
                        self.assertEqual(observed.receipt != "-", row[3] == "evaluate")
                        if key.startswith("T"):
                            self.assertEqual(observed.receipt, results[0].receipt)
                        reports = sorted(
                            token
                            for token in row[7].split()
                            if token.startswith("report.")
                        )
                        expected: list[str] = []
                        for token in reports:
                            state = (
                                "prior" if key.startswith("T") else token.split(".")[-1]
                            )
                            expected.append(f"{token}=office.{state}")
                        self.assertEqual(observed.testimony, ",".join(expected) or "-")
            for row, left, right in zip(cases, rust, python, strict=True):
                with self.subTest(comparison=row[0]):
                    match(left, right)
                with self.subTest(audit=row[0]):
                    trial = self.trial(row)
                    premises(trial, left, right)
                    occurrence(trial, left)
