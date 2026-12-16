"""[AI] Reconcile private observations. Run in the checkout with a fresh output path."""

import sys
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path

from bounds import probes
from compare import Observation, check, observations
from freeze import Trial, frozen, manifest, trials
from isolate import HERE, decode, executable, paired
from oracle import witness
from replay import replay


def verify_inputs() -> int:
    pins = {
        "law.tsv": "7687f6e0421883643cbe63e345a941d644d979bc13b71c138dfd4b7bb9bbe906",
        "frozen.tsv": "88eca8dce18ce3de67a0efb477eeb7cfb0d01c2c118f0754f1c6e1947a53dce2",
    }
    for name, digest in pins.items():
        check(
            sha256((HERE / name).read_bytes()).hexdigest() == digest, f"changed {name}"
        )
    check(manifest() == frozen(), "changed predictions or inputs")
    return len(trials())


def conclusion(differences: list[str]) -> str:
    return "mismatch" if differences else "match"


def disposition(x: Observation) -> str:
    if x.answer == "X":
        return "rejected"
    if x.disposition == "conflict":
        return "diagnostic"
    if x.answer == "E":
        return "failure"
    return x.answer


def source_log(t: Trial, obs: Observation) -> str:
    """Compare producer bodies to verified originals without inferring hidden events."""
    if obs.answer == "X":
        return "rejected"
    tokens = t.packet.delivery
    copies = {word[5:] for word in tokens if word.startswith("copy.")}
    findings: list[str] = []
    for k, position in zip("urwvb", obs.sources, strict=True):
        if position in "?~":
            findings.append(k + (".missing" if position == "?" else ".partial"))
        elif position == "0":
            findings.append(k + ".empty")
        else:
            original = next(word for word in tokens if word.startswith(k + "/"))
            body = next(field for field in original.split("/")[2::2] if field != "-")
            findings.append(k + (".supplied" if body in copies else ".original"))
    return ",".join(findings)


def record(rows: list[Trial], observed: list[Observation], out: Path) -> None:
    header = "# [AI] case variant class forecast observed units R D view witness registers ledger"
    ledger = [header]
    for t, x in zip(rows, observed, strict=True):
        view = t.case.change if t.key.startswith("F") and t.variant == "base" else "-"
        pair = "-"
        if view != "-" and x.answer == "U":
            yes, no = witness(view)
            pair = f"{yes:03b}/{no:03b}"
        ledger.append(
            "\t".join(
                (
                    t.key,
                    t.variant,
                    disposition(x),
                    t.prediction().verdict,
                    x.answer,
                    x.units,
                    x.request,
                    x.digest,
                    view,
                    pair,
                    source_log(t, x),
                    x.ledger,
                )
            )
        )
    (out / "results.tsv").write_text("\n".join(ledger) + "\n", encoding="ascii")


def costs(folder: Path, categories: list[str]) -> str:
    totals: dict[tuple[str, str, str], Counter[str]] = defaultdict(Counter)
    inputs = (folder / "inputs.tsv").read_bytes().splitlines(keepends=True)
    for reader in ("rust", "python"):
        raw = (folder / f"{reader}.tsv").read_bytes()
        for kind, packet, line, obs in zip(
            categories, inputs, raw.splitlines(keepends=True), decode(raw), strict=True
        ):
            key = kind, disposition(obs), reader
            totals[key].update(
                rows=1,
                retained=len(packet) + len(line),
                delivery=len(packet.split(b"\t")[1]),
                occurrences=len(packet.split(b"\t")[1].split()),
                receipt=0 if obs.receipt == "-" else len(obs.receipt) // 2,
                host_ns=int(obs.host_ns),
                total_ns=int(obs.total_ns),
                units=0 if obs.units == "-" else int(obs.units),
            )
    return "".join(
        "\t".join((*key, *map(str, total.values()))) + "\n"
        for key, total in sorted(totals.items())
    )


def run(out: Path) -> int:
    check(verify_inputs() == 1110, "incorrect row count")
    binary = executable()
    out.mkdir(mode=0o700)
    rows = trials()
    left, right = paired(
        binary, out / "ordinary", [t.packet.line() + "\t4096\t131072" for t in rows]
    )
    differences = observations(rows, left, right)
    replay(rows, left, right)
    record(rows, left, out)
    (out / "differences.tsv").write_text(
        "# [AI] case variant forecast Rust Python\n"
        + "".join(line + "\n" for line in differences),
        encoding="ascii",
    )
    count = probes(binary, out / "limits", rows, left)
    variants = [
        ("finite" if t.key.startswith("F") else "named")
        if t.variant == "base"
        else t.variant.split("-")[0]
        for t in rows
    ]
    limits = ["exact", "short", "compact", "tiny"] * sum(
        x.disposition == "evaluate" for x in left
    ) + ["ingress"] * 4
    tally = (
        "# [AI] group outcome reader rows retained delivery occurrences receipt host_ns total_ns units\n"
        + costs(out / "ordinary", variants)
        + costs(out / "limits", limits)
    )
    (out / "costs.tsv").write_text(tally, encoding="ascii")
    files = sorted(out.rglob("*.tsv"))
    hashes = [
        f"{sha256(p.read_bytes()).hexdigest()}  {p.relative_to(out)}\n" for p in files
    ]
    (out / "SHA256SUMS").write_text("".join(hashes), encoding="ascii")
    print(
        f"[AI] {len(left)} observations, {count} limit probes, {len(differences)} forecast differences"
    )
    print(f"[AI] Frozen comparison {conclusion(differences)}")
    return 2 if differences else 0


if __name__ == "__main__":
    raise SystemExit(run(Path(sys.argv[1])))
