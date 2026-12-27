"""Replay either set of ruling observations without giving labels to a reader."""

import os
import unittest
from hashlib import sha256
from pathlib import Path

from compare import Observation, check, observations
from forecast_v2 import ledger, revised
from isolate import HERE, decode, executable, paired
from repeat import unchanged
from replay import match, replay
from rulings import test_scope
from run import run

FOLDER = HERE / "rulings"


def fingerprint(o: Observation) -> str:
    return sha256("\t".join(o[:11]).encode("ascii")).hexdigest()


def verify_rows(record: str, folder: Path) -> None:
    scope = test_scope.Rulings()
    cases = scope.cases()
    saved = (FOLDER / record).read_text("ascii").splitlines()[1:]
    rust, python = paired(executable(), folder, ["\t".join(c[6:]) for c in cases])
    for row, text, left, right in zip(cases, saved, rust, python, strict=True):
        model = scope.trial(row).prediction()
        match(left, right)
        actual = [
            row[0],
            row[4],
            model.flags,
            model.disposition,
            model.verdict,
            left.flags,
            left.disposition,
            left.answer,
            left.units,
            fingerprint(left),
            fingerprint(right),
            left.digest,
        ]
        check(actual == text.split("\t"), f"{record} {row[0]}")


class Overlay(unittest.TestCase):
    """Run only inside the disposable copy, after applying the six-file patch."""

    def test_candidate(self) -> None:
        work = Path(os.environ["REMIT_RULINGS_OUT"])
        verify_rows("candidate.tsv", work / "candidate")
        self.assertEqual(
            (work / "original" / "inputs.tsv").read_bytes(),
            (work / "candidate" / "inputs.tsv").read_bytes(),
        )

    def test_historical_rows(self) -> None:
        work = Path(os.environ["REMIT_RULINGS_OUT"])
        after = work / "rechecked"
        self.assertEqual(ledger(), (HERE / "frozen-v2.tsv").read_bytes())
        self.assertEqual(run(after), 2, "expected original forecast disagreement")
        for name in ("results.tsv", "differences.tsv"):
            self.assertEqual((after / name).read_bytes(), (HERE / name).read_bytes())
        for phase, count in (("ordinary", 1110), ("limits", 4064)):
            old = Path(os.environ["REMIT_RULINGS_HISTORY"]) / "second" / phase
            new = after / phase
            self.assertEqual(
                (new / "inputs.tsv").read_bytes(), (old / "inputs.tsv").read_bytes()
            )
            for reader in ("rust.tsv", "python.tsv"):
                self.assertEqual(len((new / reader).read_bytes().splitlines()), count)
                unchanged(old / reader, new / reader)
        rows = revised()
        left = decode((after / "ordinary" / "rust.tsv").read_bytes())
        right = decode((after / "ordinary" / "python.tsv").read_bytes())
        self.assertEqual(observations(rows, left, right), [])
        replay(rows, left, right)
