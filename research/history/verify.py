"""Actual Git bundle tests. No test double for Git Warp."""

import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from host import recover, require
from saved import batch, create, inspect_bundle, read_target, stage


def verify(lab: Path) -> None:
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        repo = root / "original"
        before, after = create(lab, repo, root / "saved", 6)
        target = read_target(after)
        require(target.cut == 2, "late authority cut")
        snapshots: dict[str, Path] = {}
        for w in target.writers:
            path = root / w.name
            stage(path, target, {w.name: after / (w.name + ".bundle")})
            snapshots[w.name] = path
        views = batch(lab, list(snapshots.values()))
        deliveries = dict(zip(snapshots, views, strict=True))
        require(
            recover(target, deliveries)
            == {
                "u": "u/1/a1,a2,a3/2/-/end",
                "r": "r/1/-/2/-/end",
                "w": "w/1/-/2/x7/end",
                "v": "v/1/-/2/a4,a5/end",
                "b": "b/1/-/2/-/end",
            },
            "complete world",
        )
        # Same independent target throughout. A previous version is a bad binding.
        for source, wrong in [("w", before / "w.bundle"), ("b", after / "v.bundle")]:
            try:
                inspect_bundle(wrong, target, source)
            except ValueError as error:
                require(str(error) == "writer binding", "unexpected refusal")
            else:
                raise AssertionError("wrong source or stale history admitted")
        w = "refs/warp/d1/writers/register-w"
        unmarked = root / "unmarked.bundle"
        subprocess.run(
            ["git", "-C", str(repo), "bundle", "create", str(unmarked), w],
            check=True,
            timeout=20,
        )
        try:
            inspect_bundle(unmarked, target, "w")
        except ValueError as error:
            require(str(error) == "writer binding", "missing marker")
        else:
            raise AssertionError("unmarked history admitted")
        early = read_target(before)
        selected = {w.name: before / (w.name + ".bundle") for w in early.writers}
        stage(root / "early", early, selected)
        stage(
            root / "complete",
            target,
            {w.name: after / (w.name + ".bundle") for w in target.writers},
        )
        stage(
            root / "partial",
            target,
            {
                w.name: after / (w.name + ".bundle")
                for w in target.writers
                if w.name != "v"
            },
        )
        old, complete, partial = batch(
            lab, [root / "early", root / "complete", root / "partial"]
        )
        require(
            len(old.entries) == 5
            and len(complete.entries) == 9
            and len(partial.entries) == 7,
            "terminal extents",
        )
        require(
            complete.basis != partial.basis and complete.digest != partial.digest,
            "unchanged inventory",
        )
        require(
            set(complete.entries) - set(partial.entries)
            == set(deliveries["v"].entries),
            "wrong missing source",
        )
        print(
            "Saved cuts, source binding, stale head, missing marker and selective omission verified."
        )


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
