"""Run the adapter with a delivery directory containing only the selected bundles."""

import sys
from hashlib import sha256
from pathlib import Path
from shutil import copyfile
from tempfile import TemporaryDirectory

from adapter import project
from host import Target, require
from saved import read_target


def independent(target: Target, v: str) -> str:
    # Separately constructed approved bytes for two specific control histories.
    slots = [
        "u/1/a1,a2,a3/2/-/end",
        "r/1/-/2/-/end",
        "w/1/-/2/x7/end",
        f"v/1/-/2/{v}/end",
        "b/1/-/2/-/end",
    ]
    pins = [
        record[0] + "=" + sha256(f"{target.header}|{record}".encode()).hexdigest()
        for record in slots
    ]
    return " ".join([target.header, *pins])


def verify(lab: Path, originals: Path) -> None:
    answers: list[str] = []
    for world, event in [(4, "-"), (6, "a4,a5")]:
        archive = originals / f"bundle-{world}" / "2"
        target = read_target(archive)
        trust = independent(target, event)
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            delivery: dict[str, Path] = {}
            for k in "urwb":
                delivery[k] = folder / (k + ".bundle")
                copyfile(archive / (k + ".bundle"), delivery[k])
            testimony = ("fresh.2", "report.6.2.uw", "copy.a1,a2,a3", "copy.x7")
            packet, gaps = project(lab, target, trust, testimony, delivery)
            require(
                gaps == "v" and " v=" not in packet and "v/1" not in packet, "V leaked"
            )
            answers.append(packet)
            full = delivery | {"v": archive / "v.bundle"}
            complete, gaps = project(lab, target, trust, testimony, full)
            require(not gaps and f"v/1/-/2/{event}/end" in complete, "missing V result")
            fork = originals / f"bundle-{10 - world}" / "2" / "v.bundle"
            try:
                project(lab, target, trust, testimony, delivery | {"v": fork})
            except ValueError as exc:
                require(str(exc) == "writer binding", "wrong fork refusal")
            else:
                raise AssertionError("same-height fork admitted")
    require(answers[0] == answers[1], "indistinguishability")
    print(
        "Isolated adapter recovered both histories, rejected swapped tips and produced identical partial inputs."
    )


if __name__ == "__main__":
    verify(Path(sys.argv[1]), Path(sys.argv[2]))
