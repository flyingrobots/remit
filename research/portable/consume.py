"""Closed historical fixture profile. Standard library only, offline."""

from dataclasses import dataclass
from hashlib import sha256
from itertools import pairwise, product
from pathlib import Path
from statistics import median
from sys import argv
from time import perf_counter_ns

YES, NO, OPEN, BOTH = range(1, 5)
LABELS = ("Invalid", "Authorized", "Denied", "Underdetermined", "Inconsistent")
CUT = tuple[int, int]
Row = tuple[str, str, frozenset[str]]


def read(path: Path) -> bytes:
    with path.open("rb") as stream:
        data = stream.read(131073)
    if len(data) > 131072:
        raise ValueError("oversize")
    return data


def digest(data: bytes) -> bytes:
    return sha256(data).digest()


def load(folder: Path) -> list[Row]:
    pins = [
        s.split()[0] for s in read(folder / "anchors.txt").decode("ascii").splitlines()
    ]
    packet = read(folder / "historical.mktctx")
    roster = read(folder / "registry.txt")
    if [digest(x).hex() for x in (packet, roster)] != pins[:2]:
        raise ValueError("unrecognized packet or attestations")
    if not packet.startswith(b"MKTCTX/5\n"):
        raise ValueError("wrong transport")
    data = bytearray()
    for chunk in packet.split(b"\n@chunk ")[1:]:
        header, _, tail = chunk.partition(b"\n")
        count = int(header.split()[1].removeprefix(b"bytes="))
        if not 0 < count <= len(tail):
            raise ValueError("chunk size")
        data.extend(tail[:count])
    if sha256(data).hexdigest() != pins[2]:
        raise ValueError("payload")
    authorized = frozenset(roster.decode("ascii").splitlines())
    rows: list[Row] = []
    names: set[str] = set()
    for line in data.decode("ascii").splitlines():
        name, q, artifacts = line.split("\t")
        records = artifacts.split(" ")
        if (
            name in names
            or len(line) > 4096
            or len(records) > 64
            or not authorized.issuperset(records)
        ):
            raise ValueError("bad row")
        names.add(name)
        rows.append((name, q, frozenset(records)))
    return rows


def words(*numbers: int) -> bytes:
    return b"".join(n.to_bytes(8, "big") for n in numbers)


def frame(kind: bytes, body: bytes) -> bytes:
    label = b"authority/v1/" + kind
    return words(len(label)) + label + words(len(body)) + body


def support(positive: bool, negative: bool) -> int:
    return {
        (True, False): YES,
        (False, True): NO,
        (False, False): OPEN,
        (True, True): BOTH,
    }[positive, negative]


@dataclass(frozen=True, order=True)
class Grant:
    key: int
    parent: int
    writer: int
    principal: int
    status: int

    def limits(self) -> tuple[int, int, int]:
        return {
            1: (10, 10, 4),
            2: (10, 10, 3),
            4: (10, 10, 3),
            3: (2, 0, 2),
            5: (2, 0, 2),
            6: (4, 0, 4),
        }[self.key]


@dataclass(frozen=True)
class Withdrawal:
    author: int
    link: int
    at: int
    office: int


@dataclass(frozen=True)
class Snapshot:
    question: str
    template: str
    frontier: int
    fuel: int
    cap: int
    profile: int
    grants: tuple[Grant, ...]
    closed: bool
    clearance: int
    current: int
    submission: int
    admitted: bool
    withdrawal: Withdrawal | None
    other: bool
    report: tuple[int, int] | None

    def summary(self) -> str:
        prefix = f"{self.question}/{self.profile}/{int(self.closed)}{self.clearance}{self.current}{self.submission}{int(self.admitted)}"
        facts = ",".join(f"{g.key}{g.status}" for g in self.grants)
        w = self.withdrawal
        event = f"{w.author}{w.link}{w.at}{w.office}" if w else "-"
        return f"{prefix}/{facts}/{event}/{int(self.other)}"


def normalize(question: str, records: frozenset[str], profile: int) -> Snapshot | None:
    template, t, fuel, cap = question.split()
    if template not in {"base", "root", "jim", "retain", "recheck"} or t not in {
        "1",
        "2",
    }:
        raise ValueError("unsupported")
    groups: dict[str, list[list[str]]] = {}
    for entry in records:
        kind, *args = entry.split(".")
        groups.setdefault(kind, []).append(args)
    grants: list[Grant] = []
    for key, parent, writer, subject in groups.get("right", []):
        status = (
            support(f"live.{key}.{t}" in records, f"dead.{key}.{t}" in records)
            if key in {"3", "5"}
            else YES
        )
        grants.append(Grant(int(key), int(parent), int(writer), int(subject), status))
    grants.sort()
    ids = "".join(str(g.key) for g in grants)
    if len(ids) != len(set(ids)) or len(groups.get("withdraw", [])) > 1:
        raise ValueError("identity collision")
    inventories = [seq for lane, seq in groups.get("inventory", []) if lane == t]
    if len(inventories) > 1:
        return None
    w = None
    events = {"0"}
    for event, author, link, issued in groups.get("withdraw", []):
        office = (
            YES if author == "1" or f"office.{author}.{issued}" in records else OPEN
        )
        w = Withdrawal(int(author), int(link), int(issued), office)
        events.add(event)
    positive = any(
        lane == t and event in events for lane, event in groups.get("clear", [])
    )
    clearance = support(positive, f"ban.{t}" in records) if profile == 2 else OPEN
    fresh = support(f"fresh.{t}" in records, f"expired.{t}" in records)
    submitted = (
        support(f"accepted.{t}.base" in records, f"rejected.{t}.base" in records)
        if template == "jim"
        else YES
    )
    report = None
    for actor, _, verdict in groups.get("report", []):
        report = (int(actor), int(verdict))
    return Snapshot(
        question,
        template,
        int(t),
        int(fuel),
        int(cap),
        profile,
        tuple(grants),
        inventories == [ids],
        clearance,
        fresh,
        submitted,
        "admitted.1.base" in records,
        w,
        "other.7.1" in records,
        report,
    )


def possible(atoms: list[int], required: bool) -> int:
    """Enumerate the relevant Boolean assignments within the bounded profile."""
    if required and NO in atoms:
        return NO
    if not required and YES in atoms:
        return YES
    choices = {YES: (True,), NO: (False,), OPEN: (False, True), BOTH: ()}
    test = all if required else any
    results = {test(values) for values in product(*(choices[x] for x in atoms))}
    outcomes: dict[tuple[bool, ...], int] = {
        (True,): YES,
        (False,): NO,
        (): BOTH,
        (False, True): OPEN,
    }
    return outcomes[tuple(sorted(results))]


def principals(template: str) -> tuple[int, int, int]:
    return {"root": (1, 1, 2), "jim": (4, 4, 4)}.get(template, (3, 1, 2))


def route(s: Snapshot, path: tuple[Grant, ...]) -> int:
    actor, root, permission = principals(s.template)
    holders = [g.principal for g in path]
    if (
        holders[0] != root
        or holders[-1] != actor
        or len(set(holders)) != len(path)
        or not path[-1].limits()[0] & permission
    ):
        return NO
    for parent, child in pairwise(path):
        exercise, transfer, depth = parent.limits()
        rights, sub, remaining = child.limits()
        if (
            child.writer != parent.principal
            or not exercise & 8
            or (rights | sub) & ~transfer
            or remaining >= depth
        ):
            return NO
    obligations = [g.status for g in path]
    w = s.withdrawal
    if (
        w
        and w.at <= s.frontier
        and any(g.key == w.link and w.author in {1, g.writer} for g in path)
    ):
        obligations.append(NO if w.office == YES else OPEN)
    return possible(obligations, True)


@dataclass(frozen=True)
class Result:
    answer: int
    spent: int
    proof: bool
    support: tuple[int, ...]
    visits: tuple[tuple[int, int], ...]
    pending: tuple[int, ...]
    global_status: int | None
    depth: int
    indexed: int


def decide(s: Snapshot) -> Result:
    count = len(s.grants) + int(s.withdrawal is not None) + int(s.other)
    if s.fuel < count:
        return Result(OPEN, s.fuel, False, (), (), (1, s.fuel), None, 0, s.fuel)
    retained = s.template == "retain"
    gate = (
        (YES if s.admitted else OPEN)
        if retained
        else possible([s.current, s.clearance, s.submission], True)
    )
    lineage: dict[int, tuple[Grant, ...]] = {}
    for grant in s.grants:
        if grant.parent == 0 or grant.parent in lineage:
            lineage[grant.key] = (*lineage.get(grant.parent, ()), grant)
    # In this vocabulary parents have smaller IDs. Lexical paths give preorder.
    paths = sorted(lineage.values(), key=lambda chain: tuple(g.key for g in chain))
    seen: list[tuple[int, int]] = []
    first: tuple[int, ...] = ()
    depth = 0
    for path in paths[: s.fuel - count]:
        local = route(s, path)
        seen.append((path[-1].key, local))
        depth = max(depth, len(path) - 1)
        if not first and not retained and gate == YES and local == YES:
            first = tuple(g.key for g in path)
    spent = count + len(seen)
    if len(seen) < len(paths):
        proof = bool(first) or gate == NO or (retained and gate != OPEN)
        return Result(
            OPEN,
            spent,
            proof,
            first,
            tuple(seen),
            (2, paths[len(seen)][-1].key),
            gate,
            depth,
            count,
        )
    candidates = [local for _, local in seen]
    if not s.closed:
        candidates.append(OPEN)
    verdict = gate if retained else possible([gate, possible(candidates, False)], True)
    if spent == s.fuel:
        return Result(
            OPEN, spent, verdict != OPEN, first, tuple(seen), (3,), gate, depth, count
        )
    return Result(
        verdict, spent + 1, verdict != OPEN, first, tuple(seen), (), gate, depth, count
    )


def encode(s: Snapshot, r: Result) -> tuple[bytes, bytes, int]:
    scope = words(1, 4, 1, 1, 1, 0, 7, 10)
    request = words(*principals(s.template)) + scope + words(0) + bytes(32)
    rid = digest(frame(b"R", request))
    rules = bytes([1]) * 32 + words(1, 1, 0, int(s.template == "retain"), 4096)
    mode, boundary = (2, 3) if s.template in {"retain", "recheck"} else (1, 1)
    header = (
        request + rules + words(s.frontier, 1, mode, boundary) + bytes([s.profile]) * 32
    )
    header += words(s.closed, s.clearance, s.current, s.submission, 0, s.admitted)
    if s.admitted:
        header += rid + rules + words(1, 1) + bytes([3]) * 32 + words(1, 3)
    header += words(min(4096, s.fuel), min(131072, s.cap), 1)
    facts: list[bytes] = []
    for g in s.grants:
        parent = words(1, g.parent) if g.parent else words(0)
        facts.append(
            words(1, g.key)
            + parent
            + words(g.writer, g.principal, *g.limits(), 99, 99)
            + scope
            + words(g.status)
        )
    w = s.withdrawal
    if w:
        facts.append(
            words(2, 8, w.author, 1, w.link, 1, w.at, 1, w.at, 1, 0, w.office, 1)
        )
    if s.other:
        facts.append(words(2, 9, 1, 3, 7, 1, 1, 1, 1, 1, 0, 1, 1))
    trace = words(
        r.answer, r.indexed, r.spent, r.depth, r.proof, bool(r.pending), *r.pending
    )
    trace += words(0) if r.global_status is None else words(1, r.global_status)
    trace += (
        words(len(r.visits))
        + b"".join(words(*v) for v in r.visits)
        + words(len(r.support), *r.support)
    )
    full = frame(b"D", rid + header + words(len(facts)) + b"".join(facts) + trace)
    if len(full) <= s.cap:
        return rid, full, r.answer
    compact = frame(
        b"D/exhausted", rid + digest(full) + words(OPEN, r.spent, r.proof, 1, 4)
    )
    if len(compact) > s.cap:
        raise ValueError("insufficient output")
    return rid, compact, OPEN


def testimony(s: Snapshot, answer: int) -> str:
    if not s.report:
        return "-"
    who, value = s.report
    return f"1{int(value == answer)}{int(who in (6, 8))}{int(who == 6)}"


def run(row: Row, profile: int) -> str:
    name, q, records = row
    s = normalize(q, records, profile)
    if not s:
        return name + "\tInvalid"
    r = decide(s)
    rid, body, answer = encode(s, r)
    visits = ",".join(f"{k}{v}" for k, v in r.visits)
    path = "".join(map(str, r.support))
    diagnostic = f"{r.spent}/{int(r.proof)}/{path}/{visits}"
    return "\t".join(
        (
            name,
            s.summary(),
            LABELS[answer],
            diagnostic,
            rid.hex(),
            digest(body).hex(),
            body.hex(),
            "WITHHELD",
            LABELS[answer],
            testimony(s, answer),
        )
    )


def measure(rows: list[Row]) -> None:
    samples = [(q, records) for name, q, records in rows if name.startswith("world-")]
    if len(samples) != 512:
        raise SystemExit("measure requires 512 benchmark worlds")
    timings: list[tuple[int, int, int, int]] = []
    for _ in range(11):
        start = perf_counter_ns()
        worlds = [normalize(q, records, 2) for q, records in samples]
        normalized = [s for s in worlds if s is not None]
        middle = perf_counter_ns()
        decisions = [decide(s) for s in normalized]
        end = perf_counter_ns()
        records_out = [encode(s, r) for s, r in zip(normalized, decisions, strict=True)]
        hashes = [digest(body) for _, body, _ in records_out]
        encoded = perf_counter_ns()
        for s, (_, original, _), prior in zip(
            normalized, records_out, hashes, strict=True
        ):
            _, body, _ = encode(s, decide(s))
            if body != original or digest(body) != prior:
                raise ValueError("verification mismatch")
        done = perf_counter_ns()
        timings.append((middle - start, end - middle, encoded - end, done - encoded))
    print("Median ns per world, normalize, decide, encode with digest, verify")
    print(
        *(int(median(column) / len(samples)) for column in zip(*timings, strict=True))
    )


if __name__ == "__main__":
    cases = load(Path(argv[1]))
    if argv[2] == "measure":
        measure(cases)
    elif argv[2] in ("2", "9"):
        for case in cases:
            print(run(case, int(argv[2])))
    else:
        raise ValueError("unknown trust profile")
