"""[AI] This module predicts obligations from intended facts, before reader code."""

from itertools import product
from typing import NamedTuple

from controls import Case
from domain import SOURCES, Packet


class Prediction(NamedTuple):
    verdict: str
    sources: str
    flags: str
    testimony: str
    disposition: str


INVALID = {
    "root.9": "root",
    "copy.a3-other": "collision",
    "u/1/-/2/-/end=" + "0" * 64: "digest",
    "u/1/a1,a3/2/-/end": "interior",
    "u/1/a1,a2,a3/2/-/back:1": "cycle",
    "u/1/a1,a2,a3-other/2/-/end": "body",
}


def report_findings(items: set[str], states: str, cut: int) -> str:
    v = states[3]
    descriptions = {"u": "10000", "uw": "10100", "uvw": "10110", "empty": "00000"}
    findings: list[str] = []
    for item in sorted(items):
        if not item.startswith("report."):
            continue
        _, by, when, claim = item.split(".")
        office = {("8", "2"): "outside", ("10", "2"): "unknown"}.get(
            (by, when), "office"
        )
        if int(when) != cut:
            result = "prior"
        elif claim in {"other", "in", "out"}:
            result = claim
        elif any(
            a not in ("?", "~", b)
            for a, b in zip(states, descriptions[claim], strict=True)
        ):
            result = "false"
        elif claim == "uvw" and v == "?":
            result = "missing"
        elif "?" in states or "~" in states:
            result = "open"
        else:
            result = "true"
        findings.append(f"{item}={office}.{result}")
    return ",".join(findings) or "-"


def alternatives(states: str, law: str, items: set[str]) -> str:
    """The finality controls have no superior V history."""
    v = states[3]
    if law == "external":
        return "?"
    if law != "final":
        return v
    yes = "report.6.2.in" in items and "proof.a4,a5" in items
    no = "report.7.2.out" in items
    return {
        (True, True): "!",
        (True, False): "1",
        (False, True): "0",
        (False, False): "?",
    }[yes, no]


def completion(states: str, flags: str, extra: str, law: str) -> str:
    """Enumerate outcomes, including completions of omitted common premises."""
    u, retired, w, _, b = states
    _, _, _, fresh, submission, admission = flags
    if law == "retain":
        return "A" if admission == "1" else "U"
    # A missing U register also hides the common root needed by V.
    live = (
        "0"
        if u == "0" or (u == "1" and w == "1")
        else "1"
        if u == "J" or (u == "1" and w == "0")
        else "?"
    )
    alt = extra if u == "1" else "0" if u in {"J", "0"} and extra == "0" else "?"
    requirements = (live, alt, "?" if retired == "?" else "0", b, fresh, submission)
    domains = {"0": [0], "1": [1], "p": [1], "?": [0, 1], "!": [0, 1]}
    results: set[bool] = set()
    for first, second, other, bar, current, accepted in product(
        *(domains[x] for x in requirements)
    ):
        results.add(
            bool((first or second or other) and not bar and current and accepted)
        )
    if len(results) == 1:
        return "A" if True in results else "D"
    return "I" if "!" in requirements else "U"


def expectations(case: Case, p: Packet) -> Prediction:
    h = case.original
    items = set(p.delivery)
    originals = h.originals()
    bad = next((value for token, value in INVALID.items() if token in items), None)
    if "v/1/-/2/a4,a5/end" in items and h.world == 0:
        bad = "fork"
    if bad:
        return Prediction("X", "-", "-", "-", bad)
    present = {k for k, s in originals.items() if s in items}
    # Ground truth comes from the chosen owner world, not a parse of a reader input.
    w, v, b = f"{h.world if h.cut == 2 else 0:03b}"
    gold = {
        "u": {"-": "0", "a6": "J", "a1,a2,a3": "1"}[h.initial],
        "r": "0",
        "w": w,
        "v": v,
        "b": "p" if h.bar == "p9" and b == "1" else b,
    }
    states = "".join(gold[k] if k in present else "?" for k in SOURCES)
    if "u/1/-/2/-" in items:
        states = "~" + states[1:]
    extra = alternatives(states, h.law, items)
    closed = "1" if {"u", "r"} <= present and extra in "01" else "0"
    if extra == "!":
        closed = "!"
    standing = "?" if states[0] == "1" and "w" not in present else "1"
    clear = "1" if "b" in present else "?"
    now = "1" if f"fresh.{h.cut}" in items else "0" if "expired.2" in items else "?"
    sub = "1"
    if h.request == "apply":
        sub = ("?", "1", "0", "!")[
            int("accept.base" in items) + 2 * int("reject.base" in items)
        ]
    admission = "1" if "admission.1.base" in items else "0"
    flags = closed + standing + clear + now + sub + admission
    disposition = "conflict" if extra == "!" else "evaluate"
    return Prediction(
        completion(states, flags, extra, h.law),
        states,
        flags,
        report_findings(items, states, h.cut),
        disposition,
    )
