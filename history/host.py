"""Optional offline D1 host for individually saved Git Warp histories."""

import re
from dataclasses import dataclass

ORDER = "urwvb"


def require(ok: bool, why: str) -> None:
    if not ok:
        raise ValueError(why)


@dataclass(frozen=True, slots=True)
class Writer:
    name: str
    chain: tuple[str, ...]


@dataclass(frozen=True, slots=True)
class Target:
    header: str
    marker: str
    writers: tuple[Writer, ...]

    @property
    def cut(self) -> int:
        return int(self.header.split(".")[4])

    def __post_init__(self) -> None:
        require(
            bool(re.fullmatch(r"d1\.e1\.registered\.base\.[12]\.1", self.header)),
            "target",
        )
        require("".join(w.name for w in self.writers) == ORDER, "roster")
        for w in self.writers:
            require(len(w.chain) == (1 if w.name == "r" else self.cut), "writer extent")
            require(
                all(
                    re.fullmatch("[a-f0-9]{40}", oid) for oid in (*w.chain, self.marker)
                ),
                "invalid end",
            )


@dataclass(frozen=True, slots=True, order=True)
class Entry:
    occurrence: str
    source: str
    slot: str
    events: str


@dataclass(frozen=True, slots=True)
class Inventory:
    entries: tuple[Entry, ...]
    basis: str
    digest: str


def decode(lines: list[str]) -> Inventory:
    """Decode the private output of the installed observer, never a producer claim."""
    require(
        1 <= len(lines) <= 10 and all(0 < len(x) < 2048 for x in lines),
        "delivery limit",
    )
    match lines[-1].split("\t"):
        case ["end", count, basis, digest] if (
            count == str(len(lines) - 1)
            and basis.startswith("tick:")
            and digest.startswith("admission:")
        ):
            pass
        case _:
            raise ValueError("terminal certificate")
    result: list[Entry] = []
    for line in lines[:-1]:
        match line.split("\t"):
            case ["row", uid, name, slot, body] if uid and slot in ("1", "2"):
                result.append(Entry(uid, name, slot, body))
            case _:
                raise ValueError("malformed admission")
    require(len({e.occurrence for e in result}) == len(result), "duplicate identity")
    return Inventory(tuple(sorted(result)), basis, digest)


def recover(target: Target, delivered: dict[str, Inventory]) -> dict[str, str]:
    """Each inventory comes from the isolated, tip-checked writer bundle."""
    require(set(delivered) <= set(ORDER), "unrecognized source")
    ranges: dict[str, str] = {}
    for writer in target.writers:
        name = writer.name
        if name not in delivered:
            continue
        entries = sorted(delivered[name].entries, key=lambda e: e.slot)
        require(len(entries) == len(writer.chain), "missing or extra position")
        pieces = [name]
        for position, e in enumerate(entries, 1):
            require(e.source == name and e.slot == str(position), "source or slot")
            allowed = {
                ("u", 1): {"a1,a2,a3"},
                ("w", 2): {"x7", "-"},
                ("v", 2): {"a4,a5", "-"},
                ("b", 2): {"k8", "p9", "-"},
            }
            require(
                e.events in allowed.get((name, position), {"-"}),
                "unrecognized authority event",
            )
            pieces.extend((e.slot, e.events))
        if name == "r" and target.cut == 2:
            # The exclusive end of writer 9's office is 2 (D1/E1 law).
            pieces.extend(("2", "-"))
        ranges[name] = "/".join([*pieces, "end"])
    return ranges
