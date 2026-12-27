"""[AI] Offline v1 encoding and exhaustive evaluation for the D1/E1 vocabulary only."""

from dataclasses import dataclass
from hashlib import sha256
from struct import pack


def words(*values: int) -> bytes:
    return pack(f">{len(values)}Q", *values)


def frame(kind: bytes, body: bytes) -> bytes:
    label = b"authority/v1/" + kind
    return words(len(label)) + label + words(len(body)) + body


def hash_bytes(data: bytes) -> bytes:
    return sha256(data).digest()


TAGS = {"1": 1, "0": 2, "?": 3, "!": 4}
SCOPE = words(1, 4, 1, 1, 1, 0, 7, 10)
# Parent, issuer, recipient, exercisable mask, transferable mask, remaining depth.
RIGHTS = {
    1: (0, 1, 1, 10, 10, 4),
    2: (1, 1, 2, 10, 10, 3),
    3: (2, 2, 3, 2, 0, 2),
    4: (1, 1, 5, 10, 10, 3),
    5: (4, 5, 3, 2, 0, 2),
    6: (0, 1, 4, 4, 0, 4),
}
NEGATIVES = {7: (2, 1, 3), 8: (1, 2, 2), 9: (1, 3, 3)}


@dataclass(frozen=True, slots=True)
class Snapshot:
    trust: str
    law: str
    request: str
    at: int
    seen: str
    path: str
    fresh: str
    sub: str
    prior: bool

    def flags(self) -> str:
        initial, old, withdrawal, _, global_range = self.seen
        closed = initial in "01J" and old == "0" and self.path in "01"
        closure = "!" if self.path == "!" else str(int(closed))
        standing = "?" if initial == "1" and withdrawal == "?" else "1"
        complete = "?" if global_range == "?" else "1"
        return (
            closure + standing + complete + self.fresh + self.sub + str(int(self.prior))
        )

    def materials(self) -> tuple[list[int], list[int]]:
        ids: list[int] = []
        if self.seen[0] == "J":
            ids.append(6)
        if self.seen[0] == "1":
            ids.extend((1, 2, 3))
            if self.path == "1":
                ids.extend((4, 5))
        bars: list[int] = []
        if self.seen[2] == "1":
            bars.append(7)
        if self.seen[4] in "1p":
            bars.append(9 if self.seen[4] == "p" else 8)
        return ids, bars

    def encode(self, fuel: int, output: int) -> tuple[bytes, bytes]:
        """Construct the request commitment and ordered fields of the snapshot."""
        actor = words(4, 4, 4) if self.request == "apply" else words(3, 1, 2)
        req = actor + SCOPE + words(0) + bytes(32)
        identity = hash_bytes(frame(b"R", req))
        law = hash_bytes(f"d1.e1.{self.law}".encode()) + words(
            1, 1, 0, self.law == "retain", 4096
        )
        step = words(2, 3) if self.law in {"retain", "recheck"} else words(1, 1)
        body = req + law + words(self.at, 1) + step + hash_bytes(self.trust.encode())
        closed, residual, clear, now, sub, _ = self.flags()
        body += words(int(closed), TAGS[clear], TAGS[now], TAGS[sub], 0, self.prior)
        if self.prior:
            body += identity + law + words(1, 1) + bytes([3]) * 32 + words(1, 3)
        ids, bars = self.materials()
        body += words(fuel, output, 1, len(ids) + len(bars))
        for i in ids:
            parent, *attrs = RIGHTS[i]
            body += words(1, i, int(bool(parent))) + (words(parent) if parent else b"")
            body += (
                words(*attrs, 99, 99) + SCOPE + words(TAGS[residual] if i == 3 else 1)
            )
        for i in bars:
            body += words(2, i, *NEGATIVES[i], 1, 2, 1, 2, 1, 0, 1, 1)
        return identity, body


def conflict(s: Snapshot) -> str:
    """A disagreement about V matters only when V can change permission."""
    if s.seen[4] in "1p" or s.fresh == "0":
        return "D"
    if s.seen[0] != "1":
        return "U"
    # A known standing U makes both resolutions agree for each fixed
    # combination of the remaining prerequisites.
    if s.seen[2] == "0":
        return "A" if s.seen[4] == "0" and s.fresh == "1" else "U"
    return "I"


def visit(
    s: Snapshot, ids: list[int], bars: list[int]
) -> tuple[str, str, list[tuple[int, str]], list[int]]:
    # The only admissible chains are the two fixed Submit paths and the Apply root.
    guards = s.flags()[2:5]
    if 8 in bars or 9 in bars:
        guards += "0"
    common = next(x for x in "0!?1" if x in guards)
    visits: list[tuple[int, str]] = []
    support: list[int] = []
    possible = s.flags()[0] == "0"
    for i in ids:
        value = "0"
        if i == 3:
            value = "0" if 7 in bars else s.flags()[1]
        elif i in (5, 6):
            value = "1"
        visits.append((i, value))
        possible |= value == "?"
        if value == "1" and not support:
            support = {3: [1, 2, 3], 5: [1, 4, 5], 6: [6]}[i]
    if s.law == "retain":
        prior = "1" if s.prior else "?"
        return prior, prior, visits, []
    route = "1" if support else "?" if possible else "0"
    result = next(x for x in "0!?1" if x in (route, common))
    return result, common, visits, support if common == "1" else []


def evaluate(s: Snapshot, fuel: int, output: int) -> list[str]:
    """Encode only the predeclared fuel cases. No disputed route set gets a receipt."""
    if s.path == "!":
        return [conflict(s), "-", "-", "-", "-"]
    req, snapshot = s.encode(fuel, output)
    ids, bars = s.materials()
    decision, common, visits, path = visit(s, ids, bars)
    indexed = len(ids) + len(bars)
    required = indexed + len(visits) + 1
    if fuel < required - 1:
        raise ValueError("outside the final resolution fuel probes")
    blocked = fuel < required
    tag = 3 if blocked else TAGS[decision]
    spent = min(fuel, required)
    enough = decision != "?"
    trace = words(tag, indexed, spent, 2 if 3 in ids else 0, enough)
    trace += words(1, 3) if blocked else words(0)
    trace += words(1, TAGS[common], len(visits))
    trace += b"".join(words(i, TAGS[v]) for i, v in visits) + words(len(path), *path)
    receipt = frame(b"D", req + snapshot + trace)
    if len(receipt) > output:
        tag = 3
        receipt = frame(
            b"D/exhausted", req + hash_bytes(receipt) + words(tag, spent, enough, 1, 4)
        )
        if len(receipt) > output:
            return ["E", "-", "-", "-", "-"]
    return [
        "-ADUI"[tag],
        str(spent),
        req.hex(),
        hash_bytes(receipt).hex(),
        receipt.hex(),
    ]
