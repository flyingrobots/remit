"""Compare physically saved Git Warp projections with the frozen D1 observations."""

import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from tempfile import TemporaryDirectory

from bridge import observe
from host import ORDER, Inventory, recover, require
from saved import batch, create, read_target, stage

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "study"))
from compare import answer, occurrence, premises
from domain import History
from freeze import Trial, trials
from isolate import HERE, executable, paired
from replay import match
from run import verify_inputs


@dataclass(frozen=True, slots=True)
class Result:
    packet: str
    gaps: str
    count: int
    basis: str
    digest: str


def selection(row: Trial) -> str:
    return "".join(
        k for k in ORDER if any(s.startswith(k + "/") for s in row.packet.delivery)
    )


def cases() -> list[Trial]:
    names = {
        f"C{i:02}"
        for i in [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 18, 20, 21, 27, 28, 35, 36]
    }
    return [
        t
        for t in trials()
        if (t.variant == "base" and (t.key.startswith("F") or t.key in names))
        or (t.key in {"C03", "C04"} and t.variant == "omit-v")
    ]


def snapshots(lab: Path, saved: Path, keys: list[str]) -> dict[str, Inventory]:
    """Only explicitly selected bundles are copied into each fresh observer repository."""
    target = read_target(saved)
    with TemporaryDirectory() as root:
        paths: list[Path] = []
        for i, key in enumerate(keys):
            output = Path(root) / str(i)
            stage(output, target, {k: saved / (k + ".bundle") for k in key})
            paths.append(output)
        return dict(zip(keys, batch(lab, paths), strict=True))


def replay_cut(
    lab: Path, saved: Path, rows: list[Trial], out: Path
) -> dict[tuple[str, str], Result]:
    target = read_target(saved)
    reference = rows[0].case.original.originals()
    require(all(t.case.original.originals() == reference for t in rows), "mixed target")
    # Prove the complete reconstruction before looking at any partial delivery.
    by_writer = snapshots(lab, saved, list(ORDER))
    originals = recover(target, by_writer)
    require(originals == reference, "unsupported register reproduction")
    full = snapshots(lab, saved, [ORDER])[ORDER]
    require(
        full.entries == tuple(sorted(e for w in by_writer.values() for e in w.entries)),
        "incomplete lane",
    )
    missing = sorted({selection(row) for row in rows} - {ORDER})
    inventories = {ORDER: full, **(snapshots(lab, saved, missing) if missing else {})}
    trace: list[str] = []
    for mask, stream in {**by_writer, **inventories}.items():
        trace.append(
            f"terminal\t{mask}\t{stream.basis}\t{stream.digest}\t{len(stream.entries)}"
        )
        trace.extend(
            f"admission\t{mask}\t{e.source}\t{e.slot}\t{e.events}\t{e.occurrence}"
            for e in stream.entries
        )
    out.write_text("\n".join(trace) + "\n", encoding="ascii")
    result: dict[tuple[str, str], Result] = {}
    for t in rows:
        mask = selection(t)
        lane = inventories[mask]
        if mask != ORDER:
            require(lane.basis != full.basis, "missing writer did not change basis")
        # The bridge sees the independent target, statements, visible digest pins
        # and only the histories whose bundles this observer actually received.
        statements = tuple(s for s in t.packet.delivery if "/" not in s)
        data, gaps = observe(
            target, t.packet.trust, statements, lane, {k: by_writer[k] for k in mask}
        )
        require(data == t.packet.line(), f"{t.key} observer input")
        require(gaps == "".join(k for k in ORDER if k not in mask), f"{t.key} gap")
        result[t.key, t.variant] = Result(
            data, gaps, len(lane.entries), lane.basis, lane.digest
        )
    return result


def compare(lab: Path, out: Path) -> None:
    require(verify_inputs() == 1110, "original inputs")
    rows = cases()
    require(len(rows) == 84, "planned views")
    observed: dict[tuple[str, str], Result] = {}
    for number in range(9):
        principal = number == 8
        world = 3 if principal else number
        label = "p9" if principal else str(world)
        early, late = create(
            lab,
            out / ("seed-" + label),
            out / ("bundle-" + label),
            world,
            principal=principal,
        )
        # Compare each history from saved bundles. No reader gets a path to the seed.
        for at, folder in ((2, late), (1, early)):
            original = History(world, cut=at, bar="p9" if principal else "k8")
            group = [t for t in rows if t.case.original == original]
            if group:
                observed.update(
                    replay_cut(lab, folder, group, out / f"history-{label}-{at}.tsv")
                )
        print(
            f"Replayed history {label}, {len(observed)} observations so far", flush=True
        )
    evidence = [observed[t.key, t.variant] for t in rows]
    left, right = paired(
        executable(), out / "readers", [r.packet + "\t4096\t131072" for r in evidence]
    )
    for t, a, b in zip(rows, left, right, strict=True):
        premises(t, a, b)
        occurrence(t, a)
    known = {
        tuple(fields[:2]): fields
        for fields in (
            line.split("\t")
            for line in (HERE / "results.tsv").read_text().splitlines()[1:]
        )
    }
    table = ["case\tvariant\tmissing\tadmissions\tregisters\tanswer\tunits\tR\tD"]
    histogram: Counter[str] = Counter()
    classes: set[str] = set()
    for t, view, a, b in zip(rows, evidence, left, right, strict=True):
        require(answer(t, a, b), "unsupported result")
        match(a, b)
        require(
            [a.answer, a.units, a.request, a.digest] == known[t.key, t.variant][4:8],
            "changed historical decision",
        )
        if t.key.startswith("F"):
            classes.add(view.packet)
            histogram[a.answer] += 1
        table.append(
            "\t".join(
                (
                    t.key,
                    t.variant,
                    view.gaps or "-",
                    str(view.count),
                    a.sources,
                    a.answer,
                    a.units,
                    a.request,
                    a.digest,
                )
            )
        )
    require(len(classes) == 27 and histogram == {"A": 7, "D": 19, "U": 38}, "partition")
    (out / "comparison.tsv").write_text("\n".join(table) + "\n", encoding="ascii")
    print(
        f"{len(rows)} matches. Finite observations {dict(histogram)} in {len(classes)} classes."
    )


if __name__ == "__main__":
    store = Path(sys.argv[2]).resolve()
    store.mkdir(mode=0o700)
    compare(Path(sys.argv[1]).resolve(strict=True), store)
