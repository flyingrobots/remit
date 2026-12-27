"""Build the private input directory for the local and Docker regression tests."""

import os
import shutil
import signal
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
PARLEY = "e540b3217ae5bfba3bd0b7ad5826879e1b471ee4"
CLAIMS = "c2c74a374f01e3135b54adca28b25cbb6377c6f5"
WARP = "2035b262da7880d3b7ebf0d85a453daa30d7ccfa"


def run(folder: Path, *args: str) -> None:
    checked(args, folder, 240)


def checked(args: tuple[str, ...] | list[str], folder: Path, deadline: int) -> None:
    with subprocess.Popen(args, cwd=folder, start_new_session=True) as child:
        try:
            result = child.wait(timeout=deadline)
        finally:
            # Each fixture command owns a private session. Descendants can
            # outlive its leader even on successful exit.
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait()
        if result:
            raise subprocess.CalledProcessError(result, args)


def export(repo: Path, commit: str, target: Path, *paths: str) -> None:
    target.mkdir(exist_ok=True)
    with TemporaryDirectory() as tmp:
        archive = str(Path(tmp) / "files.tar")
        run(repo, "git", "archive", "--output", archive, commit, "--", *paths)
        run(target, "tar", "-xf", archive)


def stage_remit(source: Path, remit: Path) -> None:
    """Use the supplied source tree, including in an unpacked source archive."""
    remit.mkdir()
    for file in (
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
    ):
        dest = remit / file
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / file, dest)
    for folder, pattern in (
        ("src", "**/*.rs"),
        ("examples", "**/*.rs"),
        ("tests", "**/*.rs"),
        ("portable", "*.py"),
        ("study", "*.py"),
        ("study/rulings", "*.py"),
        ("history", "*.py"),
        ("history", "*.ts"),
        ("history", "tsconfig.json"),
    ):
        base = source if folder in {"src", "examples", "tests"} else source / "research"
        for path in (base / folder).glob(pattern):
            dest = remit / path.relative_to(base)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest)

    # Keep generated runs and timings out of the comparison.
    for name in ("inputs.sha256", "rulings.sha256"):
        copy_pinned(source, remit, source / "research/fixtures" / name)


def copy_pinned(source: Path, remit: Path, manifest: Path) -> None:
    for line in manifest.read_text(encoding="ascii").splitlines():
        expected, name = line.split("  ", 1)
        relative = Path(name)
        if name == "answers.tsv" or relative.is_relative_to("tests"):
            location = relative
        else:
            location = Path("research") / relative
        path = (source / location).resolve(strict=True)
        if (
            not path.is_relative_to(source)
            or path.relative_to(source) != location
            or relative.as_posix() != name
        ):
            raise ValueError("Invalid input path")
        data = path.read_bytes()
        if sha256(data).hexdigest() != expected:
            raise ValueError(f"Frozen input changed: {name}")
        dest = remit / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)


def stage(out: Path, suite: str) -> None:
    out.mkdir(mode=0o700)
    remit = out / "remit"
    stage_remit(ROOT, remit)
    run(remit, "cargo", "vendor", "--offline", "--locked", "vendor")
    (remit / ".cargo").mkdir()
    (remit / ".cargo/config.toml").write_text(
        '[source.crates-io]\nreplace-with="frozen"\n[source.frozen]\ndirectory="vendor"\n',
        encoding="ascii",
    )
    if suite in ("all", "invocation"):
        stage_invocation(out)
    if suite in ("all", "history"):
        stage_history(out, remit)
    for link in out.rglob("*"):
        if link.is_symlink() and not link.resolve().is_relative_to(out):
            raise ValueError("External link in staged inputs")
    shutil.copyfile(ROOT / "research/fixtures/run.py", out / "run.py")


def stage_invocation(out: Path) -> None:
    claims = Path(os.environ["CLAIMS"]).resolve(strict=True)
    parley = Path(os.environ["PARLEY"]).resolve(strict=True)
    export(claims, CLAIMS, out / "claims", "src")
    recorder = out / "parley"
    export(
        parley,
        PARLEY,
        recorder,
        "packages/parley-vous",
        "packages/parley-emit-py",
        "shared/secret-shapes",
        "package.json",
        "bun.lock",
    )
    run(
        recorder,
        "bun",
        "install",
        "--frozen-lockfile",
        "--ignore-scripts",
        "--production",
    )
    probe = recorder / "probe"
    probe.mkdir()
    for file in (ROOT / "research/invocation").iterdir():
        if file.suffix == ".ts":
            shutil.copyfile(file, probe / file.name)
    shutil.copyfile(out / "remit/invocation/predictions.tsv", probe / "predictions.tsv")


def stage_history(out: Path, remit: Path) -> None:
    warp = Path(os.environ["WARP"]).resolve(strict=True)
    # Compile using the existing study, never mount the live checkout or its dependencies.
    provider = out / "warp"
    export(warp, WARP, provider, "package.json", "package-lock.json", "packages")
    run(
        provider,
        "npm",
        "ci",
        "--omit=dev",
        "--omit=optional",
        "--ignore-scripts",
        "--no-audit",
        "--no-fund",
        "--prefer-offline",
    )
    with TemporaryDirectory() as tmp:
        build = Path(tmp) / "build"
        run(remit, sys.executable, "-BS", "history/prepare.py", str(warp), str(build))
        for name in ("dist", "history"):
            shutil.copytree(build / name, provider / name)


def check(suite: str, mode: str) -> None:
    if suite not in ("all", "portable", "oracle", "history", "invocation"):
        raise ValueError("Unknown fixture")
    with TemporaryDirectory(prefix="remit-stage-") as scratch:
        out = Path(scratch).resolve() / "inputs"
        stage(out, suite)
        if mode == "native":
            # The parent removes the work tree even if the child is interrupted.
            os.environ["TMPDIR"] = scratch
            command = [sys.executable, "-IB", str(out / "run.py"), suite]
        else:
            os.environ["REMIT_FIXTURE_DIR"] = str(out)
            command = [
                "docker",
                "compose",
                "-f",
                "research/fixtures/compose.yaml",
                "run",
                "--pull",
                "never",
                "--rm",
                "--no-deps",
                "--name",
                Path(scratch).name,
                "check",
                suite,
            ]
        try:
            checked(command, ROOT, 900)
        except (KeyboardInterrupt, subprocess.TimeoutExpired) as failure:
            if mode == "docker":
                try:
                    subprocess.run(
                        ["docker", "rm", "-f", Path(scratch).name],
                        cwd=ROOT,
                        timeout=30,
                        check=True,
                    )
                except (OSError, subprocess.SubprocessError) as cleanup:
                    failure.add_note(f"Container cleanup failed: {cleanup}")
            raise


class Termination(KeyboardInterrupt):
    """Unwind stage and process cleanup before restoring SIGTERM status."""


def terminate(_number: int, _frame: object) -> None:
    raise Termination


def main() -> None:
    os.umask(0o077)
    mode = sys.argv[1]
    if mode == "stage":
        stage(Path(sys.argv[2]).resolve(), "all")
    elif mode in ("native", "docker"):
        check(sys.argv[2], mode)
    else:
        raise ValueError("Unknown fixture mode")


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, terminate)
    try:
        main()
    except Termination as failure:
        for note in getattr(failure, "__notes__", ()):
            print(note, file=sys.stderr)
        signal.signal(signal.SIGTERM, signal.SIG_DFL)
        signal.raise_signal(signal.SIGTERM)
