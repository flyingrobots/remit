"""Exercise the real message generator without touching the checkout."""

import shutil
import subprocess
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from fixtures.stage import ROOT, checked

BINDING = "remit/cli/messages.rs"
DECLARATION = "remit/cli/messages.graphql"
SCHEMA = "schemas/explanation.json"
REGENERATE = "cargo run --locked --manifest-path tools/messages/Cargo.toml -- generate"


class Diagnostics(unittest.TestCase):
    root: Path

    @classmethod
    def setUpClass(cls) -> None:
        # The executable locates the repository using its build-time manifest.
        cls.root = Path(cls.enterClassContext(TemporaryDirectory())).resolve()
        pin = "rust-toolchain.toml"
        shutil.copyfile(ROOT / pin, cls.root / pin)
        tool = cls.root / "tools/messages"
        shutil.copytree(ROOT / "tools/messages/src", tool / "src")
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(ROOT / "tools/messages" / name, tool / name)
        # Build once in an owned process group. A shared executable can
        # retain another checkout's manifest path.
        checked(
            [
                "env",
                f"CARGO_TARGET_DIR={cls.root / 'target'}",
                f"CARGO_BUILD_TARGET_DIR={cls.root / 'target'}",
                f"CARGO_BUILD_BUILD_DIR={cls.root / 'build'}",
                "cargo",
                "build",
                "--quiet",
                "--offline",
                "--locked",
            ],
            tool,
            deadline=180,
        )

    def setUp(self) -> None:
        shutil.copytree(ROOT / "schemas", self.root / "schemas")
        self.addCleanup(self.clean_schemas)
        (self.root / "remit/cli").mkdir(parents=True)
        self.addCleanup(shutil.rmtree, self.root / "remit")
        for name in (BINDING, DECLARATION):
            shutil.copyfile(ROOT / name, self.root / name)

    def clean_schemas(self) -> None:
        directory = self.root / "schemas"
        if directory.exists():
            shutil.rmtree(directory)

    def files(self) -> dict[str, bytes]:
        return {
            str(path.relative_to(self.root)): path.read_bytes()
            for folder in ("schemas", "remit/cli")
            if (self.root / folder).is_dir()
            for path in (self.root / folder).iterdir()
            if path.is_file()
        }

    def invoke(self, mode: str, *, error: str | None = None) -> str:
        before = self.files() if mode == "check" else None
        result = subprocess.run(
            [self.root / "target/debug/remit-messages", mode],
            cwd=self.root / "tools/messages",
            capture_output=True,
            encoding="utf-8",
            timeout=30,
            check=False,
        )
        if before is not None:
            self.assertEqual(self.files(), before)
        self.assertEqual(result.returncode, 1 if error else 0, result.stderr)
        if error:
            self.assertIn(error, result.stderr)
            self.assertNotIn(str(self.root), result.stderr)
        return result.stderr

    def test_fixture_preserves_rust_toolchain(self) -> None:
        pin = Path("rust-toolchain.toml")
        self.assertEqual((self.root / pin).read_bytes(), (ROOT / pin).read_bytes())

    def test_missing_schema(self) -> None:
        (self.root / SCHEMA).unlink()
        message = self.invoke("check", error=f"Missing generated file: {SCHEMA}")
        self.assertIn(REGENERATE, message)

    def test_missing_schema_directory(self) -> None:
        original = self.files()
        self.clean_schemas()
        message = self.invoke("check", error="Missing generated file: schemas/")
        self.assertIn(REGENERATE, message)
        self.assertFalse((self.root / "schemas").exists())
        self.invoke("generate")
        self.assertEqual(self.files(), original)
        self.invoke("check")

    def test_stale_binding(self) -> None:
        (self.root / BINDING).write_bytes(b"stale")
        message = self.invoke("check", error=f"Stale generated file: {BINDING}")
        self.assertIn(REGENERATE, message)

    def test_unexpected_schema(self) -> None:
        (self.root / "schemas/obsolete.json").write_bytes(b"{}")
        self.invoke("check", error="Unexpected schema: schemas/obsolete.json")

    def test_unreadable_schema(self) -> None:
        # Invalid UTF-8 fails even when the test process can read every file.
        (self.root / SCHEMA).write_bytes(b"\xff")
        message = self.invoke("check", error=f"Cannot read {SCHEMA}: ")
        self.assertNotIn(REGENERATE, message)

    def test_missing_declaration(self) -> None:
        (self.root / DECLARATION).unlink()
        message = self.invoke("check", error=f"Cannot read {DECLARATION}: ")
        self.assertNotIn(REGENERATE, message)

    def test_failed_write(self) -> None:
        (self.root / BINDING).unlink()
        (self.root / BINDING).mkdir()
        self.invoke("generate", error=f"Cannot write {BINDING}: ")

    def test_clean_and_regenerated_files_match(self) -> None:
        self.invoke("check")
        original = self.files()
        (self.root / SCHEMA).unlink()
        (self.root / BINDING).write_bytes(b"stale")
        self.invoke("generate")
        self.assertEqual(self.files(), original)
        self.invoke("check")
