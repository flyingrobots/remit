"""Relevance checks independent of either reader and of historical result bytes."""

import unittest
from itertools import product

from forecast_v2 import Revised, ledger
from freeze import frozen, trials


class Relevance(unittest.TestCase):
    def test_fix_the_common_conditions_before_resolving_v(self) -> None:
        seen: dict[str, set[str]] = {}
        count = 0
        for t in trials():
            p = t.prediction()
            if (
                p.disposition != "conflict"
                or p.sources[0] != "1"
                or p.sources[2] != "0"
            ):
                continue
            count += 1
            freshness = p.flags[3]
            bar = p.sources[4]
            permits: set[bool] = set()
            for current, veto in product((False, True), repeat=2):
                if freshness not in ("?", str(int(current))) or bar not in (
                    "?",
                    str(int(veto)),
                ):
                    continue
                # U is available in either inventory. V cannot change this set.
                admitted = {"U"} if current and not veto else set[str]()
                excluded = bool(admitted)
                included = bool(
                    admitted | ({"V"} if current and not veto else set[str]())
                )
                self.assertEqual(excluded, included)
                permits.update((excluded, included))
            prediction = Revised(t.key, t.case, t.variant, t.packet).prediction()
            wanted = {
                frozenset({True}): "A",
                frozenset({False}): "D",
                frozenset({True, False}): "U",
            }
            with self.subTest(case=t.key, variant=t.variant):
                self.assertEqual(prediction.verdict, wanted[frozenset(permits)])
            if len(permits) > 1:
                seen.setdefault(t.packet.line(), set()).add(t.key + "/" + t.variant)
        self.assertEqual(count, 12)
        self.assertEqual(
            sorted(seen.values(), key=len),
            [{"C38/omit-0"}, {"C38/omit-b", "C39/omit-b"}],
        )

    def test_disputes_survive_when_they_can_decide(self) -> None:
        bases = {
            t.key: Revised(t.key, t.case, t.variant, t.packet).prediction()
            for t in trials()
            if t.variant == "base"
        }
        self.assertEqual(
            [bases[k].verdict for k in ("C37", "C38", "C39", "C43")], list("IADI")
        )
        self.assertEqual(bases["C37"].disposition, "conflict")
        self.assertEqual(bases["C43"].disposition, "evaluate")

    def test_only_forecasts_may_move(self) -> None:
        changes: list[str] = []
        for line, updated in zip(
            frozen().splitlines(), ledger().splitlines(), strict=True
        ):
            if line == updated:
                continue
            a, b = line.decode().split("\t"), updated.decode().split("\t")
            self.assertEqual(a[:2] + a[3:], b[:2] + b[3:])
            self.assertEqual((a[2], b[2]), ("I", "U"))
            changes.append("/".join(a[:2]))
        self.assertEqual(changes, ["C38/omit-0", "C38/omit-b", "C39/omit-b"])
