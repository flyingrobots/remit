"""Git transport for the local, synthetic D1 fixture and the installed observer."""

import os
import subprocess
from pathlib import Path

from host import ORDER, Inventory, Target, Writer, decode, require

MARKER = "refs/warp/d1/substrate-version"
WRITERS = "refs/warp/d1/writers/register-"


def invoke(cwd: Path, *args: str) -> str:
    # Fixed fixture identities keep contact and wall-clock data out of the saved commits.
    env = os.environ.copy()
    for role in ("AUTHOR", "COMMITTER"):
        env[f"GIT_{role}_NAME"] = "Remit Fixture"
        env[f"GIT_{role}_EMAIL"] = "offline@example.invalid"
        env[f"GIT_{role}_DATE"] = "2026-01-01T00:00:00Z"
    return subprocess.run(
        args,
        cwd=cwd,
        env=env,
        check=True,
        timeout=180,
        stdout=subprocess.PIPE,
        text=True,
    ).stdout


def git(cwd: Path, *args: str) -> str:
    return invoke(cwd, "git", *args).strip()


def initialize(at: Path) -> None:
    at.mkdir(mode=0o700)
    git(at, "init", "--quiet", "-b", "main", "--object-format=sha1")


def batch(lab: Path, paths: list[Path]) -> list[Inventory]:
    data = invoke(
        lab, "node", "history/warp.ts", "observe", *(str(p.resolve()) for p in paths)
    )
    require(data.endswith("\n\n"), "incomplete output")
    sections = data[:-2].split("\n\n")
    require(len(sections) == len(paths), "missing inventory")
    return [decode(block.splitlines()) for block in sections]


def chain(at: Path, name: str) -> tuple[str, ...]:
    ids: list[str] = []
    for line in git(
        at, "rev-list", "--reverse", "--parents", WRITERS + name
    ).splitlines():
        oid, *parents = line.split()
        require(parents == ids[-1:], "nonlinear or interrupted history")
        ids.append(oid)
    return tuple(ids)


def read_target(path: Path) -> Target:
    """Only the independent owner's record enters here, never the delivery."""
    header, marker, *tips = (
        (path / "owner.tsv").read_text(encoding="ascii").splitlines()
    )
    writers: list[Writer] = []
    for line in tips:
        name, *ends = line.split("\t")
        writers.append(Writer(name, tuple(ends)))
    return Target(header, marker, tuple(writers))


def inspect_bundle(bundle: Path, target: Target, name: str) -> None:
    writer = next(w for w in target.writers if w.name == name)
    heads = git(
        bundle.parent, "bundle", "list-heads", str(bundle.resolve())
    ).splitlines()
    require(
        sorted(heads)
        == sorted([f"{writer.chain[-1]} {WRITERS}{name}", f"{target.marker} {MARKER}"]),
        "writer binding",
    )


def stage(path: Path, target: Target, delivery: dict[str, Path]) -> None:
    """Recreate only the selected writer chains in a new, disconnected Git repository."""
    require(bool(delivery) and set(delivery) <= set(ORDER), "source selection")
    initialize(path)
    for name, bundle in delivery.items():
        inspect_bundle(bundle, target, name)
        ref = WRITERS + name
        git(
            path,
            "fetch",
            "--quiet",
            "--no-write-fetch-head",
            "--no-tags",
            str(bundle.resolve()),
            f"{MARKER}:{MARKER}",
            f"{ref}:{ref}",
        )
        expected = next(w.chain for w in target.writers if w.name == name)
        require(chain(path, name) == expected, "wrong prefix")
    require(git(path, "rev-parse", MARKER) == target.marker, "marker")


def create(
    lab: Path, repo: Path, store: Path, world: int, *, principal: bool = False
) -> tuple[Path, Path]:
    """Register original positions. Only the fixture writer sees the world."""
    require(world in range(8), "unknown world")
    initialize(repo)
    store.mkdir(mode=0o700)
    bar = "p9" if principal else "k8"
    initial = ["a1,a2,a3", "-", "-", "-", "-"]
    later = [
        "-",
        "-",
        "x7" if world & 4 else "-",
        "a4,a5" if world & 2 else "-",
        bar if world & 1 else "-",
    ]
    for at, body in enumerate((initial, later), 1):
        invoke(
            lab, "node", "history/warp.ts", "write", str(repo.resolve()), str(at), *body
        )
        cut = store / str(at)
        cut.mkdir(mode=0o700)
        lines = [f"d1.e1.registered.base.{at}.1", git(repo, "rev-parse", MARKER)]
        for name in ORDER:
            lines.append("\t".join([name, *chain(repo, name)]))
            git(
                repo,
                "bundle",
                "create",
                str((cut / (name + ".bundle")).resolve()),
                WRITERS + name,
                MARKER,
            )
        (cut / "owner.tsv").write_text("\n".join(lines) + "\n", encoding="ascii")
    return store / "1", store / "2"
