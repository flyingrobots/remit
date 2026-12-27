"""[AI] Launch two offline readers with only unlabelled observation rows."""

import json
import subprocess
import sys
from pathlib import Path
from shutil import copyfile, which
from tempfile import TemporaryDirectory

from compare import Observation, check

HERE = Path(__file__).resolve().parent


def executable() -> Path:
    cargo = which("cargo")
    if not cargo:
        raise FileNotFoundError("cargo")
    built = subprocess.run(
        [
            cargo,
            "test",
            "--offline",
            "--locked",
            "--no-run",
            "--test",
            "coverage",
            "--message-format=json",
        ],
        cwd=HERE.parent,
        check=True,
        capture_output=True,
        timeout=300,
    )
    for line in built.stdout.splitlines():
        info = json.loads(line)
        if info.get("executable") and info["target"]["name"] == "coverage":
            return Path(info["executable"]).resolve(strict=True)
    raise ValueError("missing coverage test")


def decode(raw: bytes) -> list[Observation]:
    return [Observation(*x.split("\t")) for x in raw.decode("ascii").splitlines()]


def paired(
    binary: Path, folder: Path, lines: list[str]
) -> tuple[list[Observation], list[Observation]]:
    folder.mkdir(mode=0o700)
    data = ("\n".join(lines) + "\n").encode("ascii")
    (folder / "inputs.tsv").write_bytes(data)
    with TemporaryDirectory() as pwd:
        subprocess.run(
            [str(binary), "--exact", "driver::offline_observations"],
            input=data,
            cwd=pwd,
            env={"REMIT_STUDY_BATCH": "1"},
            capture_output=True,
            check=True,
            timeout=90,
        )
        rust = (Path(pwd) / "rust.tsv").read_bytes()
    (folder / "rust.tsv").write_bytes(rust)
    with TemporaryDirectory() as pwd:
        for module in ("reader.py", "receipt.py"):
            copyfile(HERE / module, Path(pwd) / module)
        py = subprocess.run(
            [sys.executable, "-BS", "reader.py"],
            input=data,
            cwd=pwd,
            env={},
            capture_output=True,
            check=True,
            timeout=90,
        ).stdout
    (folder / "python.tsv").write_bytes(py)
    left, right = decode(rust), decode(py)
    check(len(left) == len(right) == len(lines), "missing results")
    return left, right
