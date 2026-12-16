"""[AI] This module owns the source histories and the owner's choice of originals."""

from dataclasses import dataclass, replace
from hashlib import sha256
from typing import Final

SOURCES: Final = "urwvb"
# A joint target names a position under a fixed law, never the hidden world's root.
# D1/E1 designates the exact roster and event vocabulary in law.tsv.
CLEAN: Final = ("report.6.2.u", "copy.a1,a2,a3")


@dataclass(frozen=True, slots=True)
class Packet:
    """One reader's entire input. Only the second field is producer transport."""

    trust: str
    delivery: tuple[str, ...]

    def with_delivery(self, delivery: tuple[str, ...]) -> "Packet":
        return replace(self, delivery=delivery)

    def line(self) -> str:
        return self.trust + "\t" + " ".join(self.delivery)

    def without(self, occurrence: int) -> "Packet":
        # One observation includes its own pin. Even an unrevealed empty
        # register would be identifiable by its digest alone.
        name, slash, _ = self.delivery[occurrence].partition("/")
        trust = self.trust.split()
        if slash:
            trust = [p for p in trust if not p.startswith(name + "=")]
        rest = self.delivery[:occurrence] + self.delivery[occurrence + 1 :]
        return Packet(" ".join(trust), rest)


@dataclass(frozen=True, slots=True)
class History:
    """Comparator-only choice of a registered history, independent of reporting."""

    world: int
    cut: int = 2
    law: str = "registered"
    request: str = "base"
    initial: str = "a1,a2,a3"
    bar: str = "k8"

    def __post_init__(self) -> None:
        if not 0 <= self.world < 8 or self.cut not in (1, 2):
            raise ValueError("outside the frozen history family")
        if self.law not in {"registered", "external", "final", "retain", "recheck"}:
            raise ValueError("unknown authority law")
        if self.request not in {"base", "apply"} or self.bar not in {"k8", "p9"}:
            raise ValueError("unknown request or prohibition")
        if self.initial not in {"a1,a2,a3", "-", "a6"}:
            raise ValueError("unknown original")

    def originals(self) -> dict[str, str]:
        """Return the unfiltered sequences, including retired and empty sources."""
        updates = {
            "w": "x7" if self.world & 4 else "-",
            "v": "a4,a5" if self.world & 2 else "-",
            "b": self.bar if self.world & 1 else "-",
        }
        result: dict[str, str] = {}
        for name in SOURCES:
            start = self.initial if name == "u" else "-"
            tail = f"/2/{updates.get(name, '-')}" if self.cut == 2 else ""
            result[name] = f"{name}/1/{start}{tail}/end"
        return result

    def view(self, reveal: str, *, delivery: tuple[str, ...] = CLEAN) -> Packet:
        """Select complete observations. No source-derived metadata survives hiding."""
        if set(reveal) - set("wvb"):
            raise ValueError("only W, V and B vary in the finite study")
        selected = "ur" + reveal
        originals = self.originals()
        pins = [source_law(self)]
        records = [f"fresh.{self.cut}", *delivery]
        for name, raw in originals.items():
            if name in selected:
                digest = sha256(
                    (source_law(self) + "|" + raw).encode("ascii")
                ).hexdigest()
                pins.append(f"{name}={digest}")
                records.append(raw)
        return Packet(" ".join(pins), tuple(records))


def source_law(history: History) -> str:
    """Domain, epoch, policy, request, authority end and application end."""
    return f"d1.e1.{history.law}.{history.request}.{history.cut}.1"
