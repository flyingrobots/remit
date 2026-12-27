"""Check cleanup even when the session leader has already exited."""

import os
import select
import signal
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from stage import ROOT, checked

# Hold the pipe open until the group dies. A separate handshake proves the
# descendant started before its parent exits, without relying on a sleep.
DESCENDANT = """
import time
with open("alive", "wb"):
    print("ready", flush=True)
    time.sleep(10)
"""
LEADER = """
import subprocess, sys, time
with_pipe = subprocess.Popen([sys.executable, "-BS", "-c", sys.argv[1]], stdout=subprocess.PIPE)
if with_pipe.stdout.readline() != b"ready\\n":
    sys.exit(21)
if sys.argv[2] == "timeout":
    time.sleep(10)
sys.exit(0 if sys.argv[2] == "success" else 19)
"""


class Cleanup(unittest.TestCase):
    def test_descendant_stops(self) -> None:
        for mode in ("failure", "timeout", "success"):
            with self.subTest(mode=mode), TemporaryDirectory() as tmp:
                root = Path(tmp)
                fifo = root / "alive"
                os.mkfifo(fifo)
                with os.fdopen(
                    os.open(fifo, os.O_RDONLY | os.O_NONBLOCK), "rb"
                ) as reader:
                    args = [sys.executable, "-BS", "-c", LEADER, DESCENDANT, mode]
                    if mode == "timeout":
                        with self.assertRaises(subprocess.TimeoutExpired):
                            checked(args, root, 2)
                    elif mode == "success":
                        checked(args, root, 5)
                    else:
                        with self.assertRaises(
                            subprocess.CalledProcessError
                        ) as failure:
                            checked(args, root, 5)
                        self.assertEqual(failure.exception.returncode, 19)
                    self.assertTrue(
                        select.select([reader], [], [], 2)[0], "child still running"
                    )
                    self.assertEqual(reader.read(), b"")

    def test_interrupt_during_container_launch(self) -> None:
        # Exercise the CLI boundary without starting a container. The stand-in
        # interrupts its own staging parent, then reports a missing container.
        for stop in (signal.SIGINT, signal.SIGTERM):
            with self.subTest(signal=stop), TemporaryDirectory() as tmp:
                docker = Path(tmp) / "docker"
                docker.write_text(
                    "#!/usr/bin/env python3\n"
                    "import os, signal, sys\n"
                    "if sys.argv[1] == 'rm': sys.exit(7)\n"
                    "os.kill(os.getppid(), int(os.environ['STOP_SIGNAL']))\n",
                    encoding="ascii",
                )
                docker.chmod(0o700)
                result = subprocess.run(
                    [
                        sys.executable,
                        "-IB",
                        "research/fixtures/stage.py",
                        "docker",
                        "oracle",
                    ],
                    env={
                        **os.environ,
                        "STOP_SIGNAL": str(int(stop)),
                        "TMPDIR": tmp,
                        "PATH": tmp + os.pathsep + os.environ["PATH"],
                    },
                    cwd=ROOT,
                    start_new_session=True,
                    capture_output=True,
                    check=False,
                    timeout=60,
                )
                self.assertEqual(result.returncode, -stop)
                self.assertEqual(list(Path(tmp).glob("remit-stage-*")), [])
                self.assertIn(b"Container cleanup failed", result.stderr)
                if stop == signal.SIGINT:
                    self.assertIn(b"KeyboardInterrupt", result.stderr)

    def test_exited_group_preserves_status(self) -> None:
        with TemporaryDirectory() as tmp:
            with self.assertRaises(subprocess.CalledProcessError) as failure:
                checked(
                    [sys.executable, "-BS", "-c", "raise SystemExit(7)"], Path(tmp), 5
                )
            self.assertEqual(failure.exception.returncode, 7)


class FixtureEntryPoint(unittest.TestCase):
    def test_relative_overrides_start_in_fixtures(self) -> None:
        with TemporaryDirectory() as tmp:
            probe = Path(tmp) / "probe"
            probe.write_text(
                "#!/usr/bin/env python3\n"
                "import os, sys\n"
                "from pathlib import Path\n"
                "print(Path(sys.argv[2]).resolve(strict=True))\n"
                "for name in ('WARP', 'CLAIMS', 'PARLEY'):\n"
                "    print(Path(os.environ[name]).resolve())\n",
                encoding="ascii",
            )
            probe.chmod(0o700)
            result = subprocess.run(
                [
                    "make",
                    "-s",
                    "-C",
                    "fixtures",
                    "native",
                    f"PYTHON={os.path.relpath(probe, ROOT / 'fixtures')}",
                    "WARP=../warp",
                    "CLAIMS=../claims",
                    "PARLEY=../parley",
                ],
                cwd=ROOT,
                check=True,
                timeout=10,
                capture_output=True,
                text=True,
            )
            self.assertEqual(
                result.stdout.splitlines()[-4:],
                [
                    str(ROOT / name)
                    for name in (
                        "research/fixtures/stage.py",
                        "warp",
                        "claims",
                        "parley",
                    )
                ],
            )
