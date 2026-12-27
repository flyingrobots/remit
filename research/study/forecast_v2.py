"""Second D1 forecast. Retain the frozen premises and scope each contradiction."""

from itertools import product

from expectations import Prediction, alternatives
from freeze import Trial, frozen, trials


def scoped_outcome(p: Prediction, alternative: str, law: str) -> str:
    """Hold each ordinary observation fixed while resolving the disputed atoms."""
    initial, retired, withdrawn, _, bar = p.sources
    _, _, _, fresh, submission, admission = p.flags
    if law == "retain":
        return "A" if admission == "1" else "U"

    # V needs the common root. If the initial history is unavailable the
    # missing parent itself prevents establishment of a valid V.
    if initial == "1":
        first = {"0": "1", "1": "0", "?": "?"}[withdrawn]
        second = alternative
    else:
        first = {"J": "1", "0": "0"}.get(initial, "?")
        second = "0" if initial in "0J" and alternative == "0" else "?"
    other = "0" if retired == "0" else "?"
    atoms = (first, second, other, bar, fresh, submission)

    # Partition all resolutions by the *same* assignment to the open facts.
    # More than one outcome within a partition makes a conflict decisive.
    domains = {
        "0": (False,),
        "1": (True,),
        "p": (True,),
        "?": (False, True),
        "!": (False, True),
    }
    worlds: dict[tuple[bool, ...], bool] = {}
    for values in product(*(domains[a] for a in atoms)):
        u, v, extra, veto, current, accepted = values
        allowed = (u or v or extra) and not veto and current and accepted
        fixed = tuple(b for a, b in zip(atoms, values, strict=True) if a == "?")
        if worlds.setdefault(fixed, allowed) != allowed:
            return "I"
    if not worlds:
        raise ValueError("no possible resolution")
    if len(set(worlds.values())) > 1:
        return "U"
    return "A" if all(worlds.values()) else "D"


class Revised(Trial):
    def prediction(self) -> Prediction:
        p = super().prediction()
        if p.disposition not in {"evaluate", "conflict"}:
            return p
        law = self.case.original.law
        v = alternatives(p.sources, law, set(self.packet.delivery))
        return p._replace(verdict=scoped_outcome(p, v, law))


def revised() -> list[Trial]:
    return [Revised(t.key, t.case, t.variant, t.packet) for t in trials()]


def ledger() -> bytes:
    """Keep every ancillary row, source, disposition and delivery commitment."""
    by_name = {(t.key, t.variant): t for t in revised()}
    lines: list[str] = []
    for line in frozen().decode("ascii").splitlines():
        fields = line.split("\t")
        if len(fields) > 1:
            row = by_name.pop((fields[0], fields[1]), None)
            if row is not None:
                fields[2:7] = row.prediction()
        lines.append("\t".join(fields))
    if by_name:
        raise ValueError("incomplete forecast")
    return ("\n".join(lines) + "\n").encode("ascii")
