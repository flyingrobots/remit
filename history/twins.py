"""Controlled twin histories. Only V's last position can differ."""

import sys
from pathlib import Path
from shutil import copytree

from adapter import project
from host import ORDER, Target, require
from saved import (
    MARKER,
    WRITERS,
    batch,
    chain,
    git,
    initialize,
    invoke,
    read_target,
    stage,
)
from verify_adapter import independent

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "study"))
from isolate import executable, paired
from replay import match


def build(lab: Path, folder: Path) -> list[Path]:
    folder.mkdir(mode=0o700)
    initial = folder / "common"
    initialize(initial)
    invoke(
        lab,
        "node",
        "history/warp.ts",
        "write",
        str(initial),
        "1",
        "a1,a2,a3",
        "-",
        "-",
        "-",
        "-",
    )
    invoke(lab, "node", "history/warp.ts", "prefix", str(initial))
    targets: list[Path] = []
    for key, events in (("absent", "-"), ("present", "a4,a5")):
        # Two possible continuations of the same captured prefix. Neither
        # continuation overwrites a ref in the original or the other copy.
        repo = copytree(initial, folder / ("seed-" + key))
        invoke(lab, "node", "history/warp.ts", "finish", str(repo), events)
        authority = folder / "owner" / key
        authority.mkdir(parents=True)
        lines = ["d1.e1.registered.base.2.1", git(repo, "rev-parse", MARKER)]
        for name in ORDER:
            lines.append("\t".join([name, *chain(repo, name)]))
        (authority / "owner.tsv").write_text("\n".join(lines) + "\n", encoding="ascii")
        delivery = folder / "saved" / key
        delivery.mkdir(parents=True)
        for name in ORDER:
            git(
                repo,
                "bundle",
                "create",
                str(delivery / (name + ".bundle")),
                WRITERS + name,
                MARKER,
            )
        targets.append(delivery)
    return targets


def heads(target: Target) -> dict[str, tuple[str, ...]]:
    return {w.name: w.chain for w in target.writers}


def verify(lab: Path, folder: Path) -> None:
    a, b = build(lab, folder)
    first, second = (
        read_target(folder / "owner" / a.name),
        read_target(folder / "owner" / b.name),
    )
    require(
        first.header == second.header and first.marker == second.marker, "different law"
    )
    x, y = heads(first), heads(second)
    require(
        [k for k in ORDER if x[k] != y[k]] == ["v"] and x["v"][0] == y["v"][0],
        "variation outside V at the second position",
    )
    for k in "urwb":
        require(
            (a / f"{k}.bundle").read_bytes() == (b / f"{k}.bundle").read_bytes(),
            f"altered {k} bundle",
        )
    paths: list[Path] = []
    packets: list[str] = []
    for saved, target, event in [(a, first, "-"), (b, second, "a4,a5")]:
        full = {k: saved / f"{k}.bundle" for k in ORDER}
        visible = {k: full[k] for k in "urwb"}
        for label, items in (("full", full), ("selected", visible)):
            path = saved / label
            stage(path, target, items)
            paths.append(path)
            packet, gaps = project(
                lab,
                target,
                independent(target, event),
                ("fresh.2", "report.6.2.uw", "copy.a1,a2,a3", "copy.x7"),
                items,
            )
            require(gaps == ("" if label == "full" else "v"), "wrong gap")
            packets.append(packet)
    all_a, part_a, all_b, part_b = batch(lab, paths)
    require(part_a == part_b, "different observations of the same delivery")
    require(
        all_a.basis != all_b.basis and all_a.digest != all_b.digest,
        "different V not distinguished",
    )
    require(
        packets[1] == packets[3] and packets[0] != packets[2], "wrong Remit projection"
    )
    expected = (Path(__file__).with_name("comparison.tsv")).read_text().splitlines()
    selected = [r.split("\t") for r in expected if r.startswith(("C03\t", "C04\t"))]
    require([r[5] for r in selected] == list("DUAU"), "control answers")
    left, right = paired(
        executable(), folder / "readers", [p + "\t4096\t131072" for p in packets]
    )
    for r, rx, py in zip(selected, left, right, strict=True):
        match(rx, py)
        require(
            [rx.answer, rx.units, rx.request, rx.digest] == r[5:],
            "counterfactual receipt drift",
        )
    (folder / "packets.tsv").write_text("\n".join(packets) + "\n", encoding="ascii")
    (folder / "certificates.tsv").write_text(
        "".join(
            f"{len(s.entries)}\t{s.basis}\t{s.digest}\n"
            for s in [all_a, part_a, all_b, part_b]
        ),
        encoding="ascii",
    )
    print(
        "Only the second V position differs. Both partial inventories and both projected input packets match."
    )


if __name__ == "__main__":
    verify(Path(sys.argv[1]), Path(sys.argv[2]).resolve())
