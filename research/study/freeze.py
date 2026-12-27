"""[AI] This module binds every planned observation and expected outcome before adaptation."""

from collections.abc import Iterable
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path

from controls import Case, controls
from domain import History, Packet
from expectations import Prediction, expectations
from oracle import predict, refinements, rows, witness


@dataclass(frozen=True, slots=True)
class Trial:
    key: str
    case: Case
    variant: str
    packet: Packet

    def prediction(self) -> Prediction:
        return expectations(self.case, self.packet)


def base_cases() -> Iterable[tuple[str, Case]]:
    for i, row in enumerate(rows()):
        yield (
            f"F{i:02}",
            Case(History(row.world), row.packet, predict(row.view), row.view),
        )
    for i, c in controls().items():
        yield f"C{i:02}", c


def variants(key: str, c: Case) -> Iterable[Trial]:
    p = c.packet
    yield Trial(key, c, "base", p)
    yield Trial(key, c, "reverse", p.with_delivery(p.delivery[::-1]))
    yield Trial(key, c, "duplicate", p.with_delivery((*p.delivery, p.delivery[0])))
    for i, item in enumerate(p.delivery):
        label = item.split("/")[0] if "/" in item else str(i)
        yield Trial(key, c, "omit-" + label, p.without(i))


def trials() -> list[Trial]:
    return [t for key, c in base_cases() for t in variants(key, c)]


def negative() -> list[tuple[int, str, str]]:
    # Deliberately wrong rule: the producer defines the entire set.
    result: list[tuple[int, str, str]] = []
    for i in (4, 8):
        case = controls()[i]
        delivered = set(case.packet.delivery)
        valid = "copy.a1,a2,a3" in delivered and "copy.x7" not in delivered
        result.append((i, "A" if valid else "D", case.expected))
    return result


def digest(value: str) -> str:
    return sha256(value.encode("ascii")).hexdigest()


def manifest() -> bytes:
    """Bind all original and visible bytes, including every generated variant."""
    result = [
        "# [AI] D1/E1 comparator only. U=underdetermined X=rejected I=inconsistent."
    ]
    for k, c in base_cases():
        full = c.original.view("wvb", delivery=()).line()
        result.append(f"original\t{k}\t{c.change}\t{full}")
        for t in variants(k, c):
            packet = t.packet.line()
            result.append("\t".join((k, t.variant, *t.prediction(), digest(packet))))
    for key in sorted({r.view for r in rows() if predict(r.view) == "U"}):
        yes, no = witness(key)
        result.append(f"witness\t{key}\t{yes:03b}\t{no:03b}")
    for before, after in refinements():
        result.append(f"reveal\t{before}\t{after}")
    return ("\n".join(result) + "\n").encode("ascii")


def frozen() -> bytes:
    return Path(__file__).with_name("frozen.tsv").read_bytes()
