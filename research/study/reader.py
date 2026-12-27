"""[AI] Reconstruct a single D1/E1 observation from two independent input channels."""

import re
import sys
from hashlib import sha256
from time import perf_counter_ns

from receipt import Snapshot, evaluate

# Read each *entire* history as one word in the finite owner language.
PREFIX = {"u": {"a1,a2,a3": "1", "a6": "J", "-": "0"}}
LATE = {"w": {"x7": "1"}, "v": {"a4,a5": "1"}, "b": {"k8": "1", "p9": "p"}}
ORDER = "urwvb"
OFFICE = {"6": (1, 3), "7": (1, 3), "8": (1, 2)}
REPORTS = {
    "6.1.u",
    "6.2.u",
    "6.2.uw",
    "6.2.uvw",
    "6.2.empty",
    "6.2.in",
    "7.2.out",
    "7.2.other",
    "8.1.u",
    "8.2.u",
    "10.2.u",
}
MATERIAL = {
    "accept.base",
    "reject.base",
    "accept.other",
    "admission.1.base",
    "fresh.1",
    "fresh.2",
    "expired.2",
    "uncertain.10.2",
    "copy.x7",
    "copy.a1,a2,a3",
    "proof.a4,a5",
}


class Rejected(Exception):
    """The host cannot admit this observation."""


def coverage(trust: str, items: set[str]) -> tuple[str, str, int, str]:
    target, *ends = trust.split(" ")
    match = re.fullmatch(
        r"d1\.e1\.(registered|external|final|retain|recheck)\.(base|apply)\.([12])\.1",
        target,
    )
    if not match:
        raise Rejected("target")
    law, request, when = match.groups()
    pins: dict[str, str] = {}
    for end in ends:
        if not re.fullmatch("[urwvb]=[a-f0-9]{64}", end) or end[0] in pins:
            raise Rejected("binding")
        pins[end[0]] = end[2:]
    words: dict[str, str] = {}
    for source in ORDER:
        endings = {"-": "0"}
        if when == "2":
            endings.update(LATE.get(source, {}))
        for first, value in PREFIX.get(source, {"-": "0"}).items():
            for second, change in endings.items():
                tail = "" if when == "1" else "/2/" + second
                words[f"{source}/1/{first}{tail}/end"] = (
                    change if value == "0" else value
                )
    results: dict[str, str] = {}
    for item in sorted(items - MATERIAL):
        if item.startswith("report.") and item[7:] in REPORTS:
            continue
        if item == "root.9":
            raise Rejected("root")
        if item == "copy.a3-other":
            raise Rejected("collision")
        who, sep, _ = item.partition("/")
        if not sep:
            raise Rejected("unknown")
        if who not in pins:
            raise Rejected("binding")
        if who in results:
            raise Rejected("fork")
        if item == "u/1/-/2/-" and when == "2":
            results[who] = "~"
            continue
        if item not in words:
            if "/end=" in item:
                raise Rejected("digest")
            if "/back:1" in item:
                raise Rejected("cycle")
            if "a1,a3" in item:
                raise Rejected("interior")
            raise Rejected("body")
        if sha256(b"|".join((target.encode(), item.encode()))).hexdigest() != pins[who]:
            raise Rejected("fork")
        results[who] = words[item]
    return law, request, int(when), "".join(results.get(k, "?") for k in ORDER)


def finding(item: str, observed: str, at: int) -> str:
    _, issuer, time, description = item.split(".")
    issued = int(time)
    role = "unknown"
    if issuer in OFFICE:
        role = "office" if issued in range(*OFFICE[issuer]) else "outside"
    if issued != at:
        status = "prior"
    elif description in ("in", "out", "other"):
        status = description
    else:
        disclosed = set[str]() if description == "empty" else set(description)
        registered = {k for k, v in zip(ORDER, observed, strict=True) if v in "1Jp"}
        gaps = {k for k, v in zip(ORDER, observed, strict=True) if v in "?~"}
        if (registered ^ disclosed) - gaps:
            status = "false"
        elif "v" in disclosed & gaps:
            status = "missing"
        else:
            status = "open" if gaps else "true"
    return f"{item}={role}.{status}"


def ledger(tokens: list[str], seen: str, path: str, at: int) -> str:
    statuses: list[str] = []
    for index, word in enumerate(tokens):
        first = tokens.index(word)
        if first != index:
            statuses.append(f"duplicate.{first}")
            continue
        u = seen[0] == "1"
        reason = "admitted"
        if word == "u/1/-/2/-":
            reason = "unfinished"
        elif word.endswith(".other"):
            reason = "other"
        elif word.startswith("report."):
            reason = "testimony"
        elif word.startswith("uncertain."):
            reason = "office.unknown"
        elif word == "fresh.1" and at == 2:
            reason = "prior"
        elif word.startswith("copy."):
            matches = seen[2] == "1" if word.endswith("x7") else u
            reason = "matched" if matches else "unconfirmed"
        elif word.startswith("proof."):
            reason = {"!": "disputed", "1": "admitted" if u else "missing.parent"}.get(
                path, "unconfirmed"
            )
        elif not u and "/a4,a5/" in word:
            reason = "missing.parent"
        elif not u and "/x7/" in word:
            reason = "withdrawal.unlinked"
        statuses.append(reason)
    return ",".join(statuses)


def read(trust: str, delivery: str) -> tuple[Snapshot, str, str]:
    if len(delivery) > 65536:
        raise Rejected("oversize")
    if not delivery.isascii() or not trust.isascii() or len(trust) > 512:
        raise Rejected("binding")
    tokens = delivery.split(maxsplit=64)
    if len(tokens) > 64:
        raise Rejected("oversize")
    items = set(tokens)
    law, request, at, seen = coverage(trust, items)
    reports = (
        ",".join(finding(i, seen, at) for i in sorted(items) if i.startswith("report."))
        or "-"
    )
    current = f"fresh.{at}" in items
    expired = "expired.2" in items and at == 2
    if current and expired:
        raise Rejected("binding")
    fresh = "1" if current else "0" if expired else "?"
    sub = "1"
    if request == "apply":
        sub = {
            frozenset[str](): "?",
            frozenset({"accept.base"}): "1",
            frozenset({"reject.base"}): "0",
        }.get(frozenset(items & {"accept.base", "reject.base"}), "!")
    prior = law in ("retain", "recheck") and "admission.1.base" in items
    path = seen[3]
    if law == "external":
        path = "?"
    if law == "final":
        rulings = set[str]()
        if items.issuperset({"proof.a4,a5", "report.6.2.in"}):
            rulings.add("1")
        if "report.7.2.out" in items:
            rulings.add("0")
        path = "!" if len(rulings) == 2 else next(iter(rulings), "?")
    snapshot = Snapshot(trust, law, request, at, seen, path, fresh, sub, prior)
    return snapshot, reports, ledger(tokens, seen, path, at)


def observe(trust: str, delivery: str, fuel: int, output: int) -> str:
    """Return private observation fields followed by a separate restricted payload and timing."""
    start = perf_counter_ns()
    try:
        s, reports, log = read(trust, delivery)
    except Rejected as exc:
        observed = perf_counter_ns()
        fields = ["-", "-", "-", str(exc), "rejected", "X", "-", "-", "-", "-"]
    else:
        observed = perf_counter_ns()
        disputed = s.path == "!"
        fields = [
            s.seen,
            s.flags(),
            reports,
            "conflict" if disputed else "evaluate",
            log,
        ]
        fields.extend(evaluate(s, fuel, output))
    return "\t".join(
        [
            *fields,
            b"WITHHELD".hex(),
            str(observed - start),
            str(perf_counter_ns() - start),
        ]
    )


if __name__ == "__main__":
    for row in sys.stdin:
        owner, raw, cap, size = row.removesuffix("\n").split("\t")
        print(observe(owner, raw, int(cap), int(size)))
