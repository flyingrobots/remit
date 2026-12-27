"""Exercise the single-observer API separately from the batch comparison."""

import sys
from pathlib import Path

from adapter import project
from compare_history import cases, selection
from host import ORDER, require
from saved import read_target


def verify(lab: Path, out: Path) -> None:
    expected = (out / "readers" / "inputs.tsv").read_text(encoding="ascii").splitlines()
    checked = 0
    for row, line in zip(cases(), expected, strict=True):
        history = row.case.original
        label = "p9" if history.bar == "p9" else str(history.world)
        saved = out / f"bundle-{label}" / str(history.cut)
        visible = selection(row)
        delivery = {k: saved / (k + ".bundle") for k in visible}
        target = read_target(saved)
        statements = tuple(token for token in row.packet.delivery if "/" not in token)
        raw, gaps = project(lab, target, row.packet.trust, statements, delivery)
        require(raw + "\t4096\t131072" == line, f"{row.key} input mismatch")
        require(
            gaps == "".join(k for k in ORDER if k not in visible), f"{row.key} coverage"
        )
        checked += 1
        if checked % 16 == 0:
            print(f"Verified {checked} isolated deliveries", flush=True)
    require(checked == 84, "incomplete comparison")
    print(f"All {checked} isolated inputs matched the paired replay.")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), Path(sys.argv[2]))
