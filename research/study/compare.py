"""[AI] Comparator only. Never import either observer."""

from collections import Counter
from itertools import product
from typing import NamedTuple

from freeze import Trial
from oracle import possible, predict, refinements, witness


class Observation(NamedTuple):
    sources: str
    flags: str
    testimony: str
    disposition: str
    ledger: str
    answer: str
    units: str
    request: str
    digest: str
    receipt: str
    restricted: str
    host_ns: str
    total_ns: str


def check(ok: bool, what: str) -> None:
    if not ok:
        raise ValueError(what)


def premises(t: Trial, a: Observation, b: Observation) -> None:
    expected = t.prediction()
    for name, goal, x, y in zip(
        Observation._fields[:4], expected[1:], a[:4], b[:4], strict=True
    ):
        check(
            x == goal == y, f"{t.key} {t.variant} {name} expected {goal}, got {x} / {y}"
        )
    check(a.ledger == b.ledger, f"{t.key} {t.variant} ledger")


def dispute(t: Trial) -> str:
    """Audit relevance by flipping only V within each fixed completion.

    This cross-check is separate from the frozen forecast. Never rewrite a row.
    """
    expected = t.prediction()
    u, r, w, _, bar = expected.sources
    now = expected.flags[3]
    if u != "1":
        return "D" if bar == "1" else "U"
    choices = {"1": [True], "0": [False], "?": [False, True]}
    possible_answers: set[bool] = set()
    for withdrawn, other, veto, current in product(
        choices[w], choices[r], choices[bar], choices[now]
    ):
        results = {
            (other or not withdrawn or v) and current and not veto
            for v in (False, True)
        }
        if len(results) > 1:
            return "I"
        possible_answers.update(results)
    return (
        "U" if len(possible_answers) > 1 else "A" if True in possible_answers else "D"
    )


def supported(t: Trial, answer: str) -> bool:
    if t.key.startswith("F") and t.variant == "base":
        return answer == predict(t.case.change)
    if t.prediction().disposition == "conflict":
        return answer == dispute(t)
    return answer == t.prediction().verdict


def occurrence(t: Trial, o: Observation) -> None:
    # Each retained ordinal identifies its full input bytes. An invalid packet
    # fails admission as a unit. No proper subset can be credited as admitted.
    if o.disposition not in {"conflict", "evaluate"}:
        check(o.ledger == "rejected", f"{t.key} invalid packet")
        return
    entries = o.ledger.split(",")
    tokens = t.packet.delivery
    for pos, (word, entry) in enumerate(zip(tokens, entries, strict=True)):
        first = tokens.index(word)
        if pos != first:
            check(entry == f"duplicate.{first}", f"{t.key} repeat at {pos}")
        elif "/" in word:
            name = word.split("/")[0]
            if word != t.case.original.originals()[name]:
                check(entry == "unfinished", f"{t.key} false original")
            elif o.sources[0] == "?" and word.endswith("/a4,a5/end"):
                check(entry == "missing.parent", f"{t.key} parent")
            elif o.sources[0] == "?" and word.endswith("/x7/end"):
                check(entry == "withdrawal.unlinked", f"{t.key} withdrawal")
            else:
                check(entry == "admitted", f"{t.key} register")
        elif word.endswith(".other"):
            check(entry == "other", f"{t.key} unrelated")
        elif word.startswith("report."):
            check(entry == "testimony" and word + "=" in o.testimony, f"{t.key} report")
        elif word.startswith("copy."):
            registered = any("/" + word[5:] + "/" in token for token in tokens)
            check(
                entry == ("matched" if registered else "unconfirmed"),
                f"{t.key} copied body",
            )
        elif word == "proof.a4,a5":
            result = (
                "disputed"
                if o.flags[0] == "!"
                else "unconfirmed"
                if "report.6.2.in" not in tokens
                else "missing.parent"
                if o.sources[0] == "?"
                else "admitted"
            )
            check(entry == result, f"{t.key} proof")
        elif word == "uncertain.10.2":
            check(entry == "office.unknown", f"{t.key} unknown office")
        else:
            check(entry == "admitted", f"{t.key} authority")


def answer(t: Trial, a: Observation, b: Observation) -> bool:
    # Classify first. An expected diagnostic never earns an evaluator result.
    where = f"{t.key} {t.variant}"
    evaluated = a.disposition == "evaluate"
    check(
        a.answer == b.answer and supported(t, a.answer),
        f"{where} unsupported {a.answer} / {b.answer}, expected {t.prediction().verdict}",
    )
    if not evaluated:
        check(a[6:10] == b[6:10] == ("-", "-", "-", "-"), where + " spurious receipt")
    return a.answer == t.prediction().verdict


def observations(
    rows: list[Trial], left: list[Observation], right: list[Observation]
) -> list[str]:
    matched = list(zip(rows, left, right, strict=True))
    check(len(matched) == 1110, "missing or unexpected observations")
    for t, a, b in matched:
        premises(t, a, b)
        occurrence(t, a)
    errors: list[str] = []
    by_view: dict[str, str] = {}
    counts: Counter[str] = Counter()
    for t, a, b in matched:
        if not answer(t, a, b):
            errors.append(
                f"{t.key}\t{t.variant}\t{t.prediction().verdict}\t{a.answer}\t{b.answer}"
            )
        if t.key.startswith("F") and t.variant == "base":
            view = t.case.change
            check(
                a.answer == by_view.setdefault(view, a.answer), f"{view} hidden state"
            )
            counts[a.answer] += 1
            if a.answer == "U":
                pair = witness(view)
                check(all(x in possible(view) for x in pair), f"{view} witness")
    check(counts == {"A": 7, "D": 19, "U": 38} and len(by_view) == 27, "partition")
    for before, after in refinements():
        check(by_view[before] in ("U", by_view[after]), f"{before} to {after}")
    return errors
