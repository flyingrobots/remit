"""[AI] Comparator-only completion oracle. No reader or legacy oracle imports."""

from itertools import product
from typing import NamedTuple

from domain import History, Packet


class Row(NamedTuple):
    world: int
    view: str
    packet: Packet


def rows() -> list[Row]:
    result: list[Row] = []
    for world, mask in product(range(8), repeat=2):
        revealed = "".join(
            k for k, flag in zip("wvb", (4, 2, 1), strict=True) if mask & flag
        )
        key = "".join(
            bit if k in revealed else "?"
            for k, bit in zip("wvb", f"{world:03b}", strict=True)
        )
        result.append(Row(world, key, History(world).view(revealed)))
    return result


def allows(world: int) -> bool:
    """In a full history first remove defeated paths, then apply the veto."""
    routes = {"U"}
    if world & 4:
        routes.remove("U")
    if world & 2:
        routes.add("V")
    return bool(routes) and not (world & 1)


def possible(view: str) -> list[int]:
    return [
        world
        for world in range(8)
        if all(v in ("?", b) for v, b in zip(view, f"{world:03b}", strict=True))
    ]


def predict(view: str) -> str:
    outcomes = set(map(allows, possible(view)))
    if not outcomes:
        raise ValueError("no compatible history")
    if len(outcomes) > 1:
        return "U"
    return "A" if True in outcomes else "D"


def witness(view: str) -> tuple[int, int]:
    for yes, no in product(possible(view), repeat=2):
        if allows(yes) and not allows(no) and (yes ^ no).bit_count() == 1:
            return yes, no
    raise ValueError("no one-fact witness")


def refinements() -> list[tuple[str, str]]:
    return [
        (view, view[:i] + b + view[i + 1 :])
        for view in sorted({r.view for r in rows()})
        for i, bit in enumerate(view)
        if bit == "?"
        for b in "01"
    ]
