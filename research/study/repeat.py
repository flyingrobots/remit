"""Reproduce the original mismatch, then require full agreement on forecast v2."""

import sys
from hashlib import sha256
from pathlib import Path

from bounds import probes
from compare import check, observations
from forecast_v2 import ledger, revised
from isolate import HERE, executable, paired
from replay import replay
from run import costs, record, run, verify_inputs


def verify_freeze() -> int:
    entries = (HERE / "forecast-v2.sha256").read_text().splitlines()
    for entry in entries:
        digest, name = entry.split("  ", 1)
        check(
            sha256((HERE.parent / name).read_bytes()).hexdigest() == digest,
            f"drift in {name}",
        )
    check(verify_inputs() == 1110, "original observations")
    check(ledger() == (HERE / "frozen-v2.tsv").read_bytes(), "forecast changed")
    return len(entries)


def unchanged(a: Path, b: Path) -> None:
    for i, (x, y) in enumerate(
        zip(a.read_bytes().splitlines(), b.read_bytes().splitlines(), strict=True), 1
    ):
        fields = x.split(b"\t")
        other = y.split(b"\t")
        check(
            len(fields) == len(other) == 13 and fields[:11] == other[:11],
            f"reader changed at {a.name} line {i}",
        )


def repeat(out: Path) -> None:
    check(verify_freeze() == 24, "incomplete manifest")
    out.mkdir(mode=0o700)
    original = out / "first"
    check(run(original) == 2, "expected original forecast disagreement")
    for name in ("results.tsv", "differences.tsv"):
        check(
            (original / name).read_bytes() == (HERE / name).read_bytes(),
            f"original {name}",
        )
    second = out / "second"
    second.mkdir(mode=0o700)
    rows = revised()
    binary = executable()
    left, right = paired(
        binary, second / "ordinary", [t.packet.line() + "\t4096\t131072" for t in rows]
    )
    differences = observations(rows, left, right)
    check(not differences, f"unexpected differences {differences[:1]}")
    replay(rows, left, right)
    record(rows, left, second)
    n = probes(binary, second / "limits", rows, left)
    check(n == 4064, "missing limit probes")
    for phase in ("ordinary", "limits"):
        before = original / phase
        after = second / phase
        check(
            (before / "inputs.tsv").read_bytes() == (after / "inputs.tsv").read_bytes(),
            f"changed {phase} inputs",
        )
        for reader in ("python.tsv", "rust.tsv"):
            unchanged(before / reader, after / reader)
    variants = [
        ("finite" if t.key.startswith("F") else "named")
        if t.variant == "base"
        else t.variant.split("-")[0]
        for t in rows
    ]
    probes_by_type = ["exact", "short", "compact", "tiny"] * sum(
        x.disposition == "evaluate" for x in left
    ) + ["ingress"] * 4
    (second / "costs.tsv").write_text(
        "group outcome reader rows retained delivery occurrences receipt host_ns total_ns units\n"
        + costs(second / "ordinary", variants)
        + costs(second / "limits", probes_by_type),
        encoding="ascii",
    )
    entries = [
        f"{sha256(p.read_bytes()).hexdigest()}  {p.relative_to(out)}\n"
        for p in sorted(out.rglob("*.tsv"))
    ]
    (out / "SHA256SUMS").write_text("".join(entries), encoding="ascii")
    print(
        f"Second forecast matched {len(rows)} observations and {n} limit probes. All non-timing fields reproduced."
    )


if __name__ == "__main__":
    repeat(Path(sys.argv[1]))
