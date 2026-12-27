"""Stage the pinned public entry points in disposable space without writing upstream."""

import os
import subprocess
import sys
from pathlib import Path
from shutil import copyfile

REVISION = "2035b262da7880d3b7ebf0d85a453daa30d7ccfa"


def prepare(source: Path, lab: Path) -> None:
    lab.mkdir(mode=0o700)
    files = ["package.json", "index.ts", "advanced.ts", "src", "tsconfig.base.json"]
    archive = lab / "provider.tar"
    subprocess.run(
        [
            "git",
            "-C",
            str(source),
            "archive",
            "--output",
            str(archive),
            REVISION,
            "--",
            *files,
        ],
        check=True,
        timeout=30,
    )
    subprocess.run(["tar", "-xf", str(archive), "-C", str(lab)], check=True, timeout=30)
    os.symlink(
        (source / "node_modules").resolve(strict=True),
        lab / "node_modules",
        target_is_directory=True,
    )
    dest = lab / "history"
    dest.mkdir()
    for name in ("tsconfig.json", "warp.ts"):
        copyfile(Path(__file__).with_name(name), dest / name)
    compiler = str(lab / "node_modules/.bin/tsc")
    config = lab / "tsconfig.provider.json"
    config.write_text(
        '{"extends":"./tsconfig.base.json","compilerOptions":{"noEmit":false,"declaration":true,"outDir":"dist","rootDir":".","rewriteRelativeImportExtensions":true},"include":["index.ts","advanced.ts","src/globals.d.ts"]}\n',
        encoding="ascii",
    )
    for job in (config, dest / "tsconfig.json"):
        subprocess.run([compiler, "-p", str(job)], cwd=lab, check=True, timeout=180)


if __name__ == "__main__":
    prepare(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
