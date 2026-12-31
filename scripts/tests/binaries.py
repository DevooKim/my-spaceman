#!/usr/bin/env python3
"""Runs the built programs from outside: replayed fixtures, a reader that hangs up, and the ⌘Tab
watchdog against a `kill -9`.

    scripts/tests/binaries.py target/check/spaceman target/check/spaceman-agent

Safe on a desk Mac: nothing here moves a window or turns `⌘Tab` off. The watchdog only ever turns
it on, and its tests skip themselves when another app (AltTab, say) has it off, so they never take
it from them.
"""

import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
SKYLIGHT = "/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight"


def command_tab_enabled():
    """Whether the Dock's `⌘Tab` (1) and `⌘⇧Tab` (2) are both on."""
    try:
        is_enabled = ctypes.CDLL(SKYLIGHT).CGSIsSymbolicHotKeyEnabled
    except (OSError, AttributeError):
        return False
    is_enabled.argtypes = [ctypes.c_uint32]
    is_enabled.restype = ctypes.c_bool
    return is_enabled(1) and is_enabled(2)


class Case(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="spaceman-binaries-")
        self.addCleanup(temporary.cleanup)
        self.support = Path(temporary.name)
        self.env = {**os.environ, "SPACEMAN_APPLICATION_SUPPORT": temporary.name,
                    "SPACEMAN_CONFIG": str(self.support / "config.toml")}


class Cli(Case):
    def test_replay_reports_a_slot_preserving_ghostty_replacement(self):
        output = subprocess.run([SPACEMAN, "replay", "fixtures/ghostty-tab-replacement.json"],
                                cwd=ROOT, env=self.env, capture_output=True, text=True)
        self.assertEqual(output.returncode, 0, output.stderr)
        steps = json.loads(output.stdout)["steps"]
        self.assertEqual([len(step["model"]["workspace"]["slots"]) for step in steps], [1, 1])
        decision = steps[1]["decisions"][0]
        self.assertEqual((decision["type"], decision["slot"]), ("native_tab_replaced", 1))

    def test_output_ends_cleanly_when_its_reader_hangs_up(self):
        # Each command writes more than the 64 KB a pipe holds, so it is still writing by then.
        rule = '\n[[rules]]\nbundle_id = "com.example.Editor"\ntitle = "Project {:04} - Planning and implementation notes"\naction = "float"\n'
        (self.support / "config.toml").write_text(
            "version = 1\n" + "".join(rule.format(i) for i in range(850)))
        now = int(time.time() * 1000)
        (self.support / "journal.jsonl").write_text("".join(
            json.dumps({"t": now, "kind": "recall", "bundle": f"com.example.App{i:04}LongBundleIdentifier",
                        "workspace": 1, "placed": "tile", "reason": "remembered"}, separators=(",", ":")) + "\n"
            for i in range(2000)))
        for arguments in (["rules", "list"], ["config", "show"], ["doctor"]):
            with self.subTest(arguments=arguments):
                child = subprocess.Popen([SPACEMAN, *arguments], env=self.env, bufsize=0,
                                         stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                self.assertTrue(child.stdout.readline())
                child.stdout.close()
                errors = child.stderr.read()
                child.stderr.close()
                self.assertEqual((child.wait(timeout=10), errors), (0, b""))


@unittest.skipUnless(command_tab_enabled(), "another app has the Dock's ⌘Tab off")
class Watchdog(Case):
    def setUp(self):
        super().setUp()
        self.marker = self.support / "command-tab.json"
        reader, self.writer = os.pipe()
        self.watchdog = subprocess.Popen([AGENT, "--symbolic-hotkey-watchdog"], env=self.env, stdin=reader,
                                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        os.close(reader)
        self.addCleanup(self.watchdog.stdout.close)
        self.addCleanup(self.watchdog.wait)
        self.addCleanup(self.watchdog.kill)
        self.assertEqual(self.watchdog.stdout.readline(), "ready\n", "the watchdog says when it waits")

    def test_an_unarmed_one_leaves_command_tab_and_its_record_alone(self):
        record = json.dumps({"agent_pid": 1, "watchdog_pid": self.watchdog.pid})
        self.marker.write_text(record)
        os.close(self.writer)
        self.assertEqual(self.watchdog.wait(timeout=2), 0)
        self.assertEqual(self.marker.read_text(), record, "restoring nothing, it forgets nothing")
        self.assertTrue(command_tab_enabled())

    def test_it_restores_command_tab_the_moment_its_agent_is_killed(self):
        # Armed, as the guard arms it just before it turns ⌘Tab off; ⌘Tab itself stays on here.
        os.write(self.writer, b"1")
        # A stand-in agent holding the only write end, as the real one does.
        agent = subprocess.Popen(["/bin/sleep", "30"], stdout=self.writer)
        self.addCleanup(agent.wait)
        self.addCleanup(agent.kill)
        os.close(self.writer)
        self.marker.write_text(json.dumps({"agent_pid": agent.pid, "watchdog_pid": self.watchdog.pid}))
        time.sleep(0.05)
        self.assertIsNone(self.watchdog.poll(), "the watchdog waits while its agent lives")
        killed = time.monotonic()
        agent.kill()
        # Polled here: wait(timeout=) sleeps up to 50 ms between looks.
        while self.watchdog.poll() is None and time.monotonic() - killed < 2:
            time.sleep(0.001)
        latency = time.monotonic() - killed
        self.assertEqual(self.watchdog.returncode, 0)
        # The claim is under 20 ms; the bound leaves room for a loaded build machine.
        self.assertLess(latency, 0.1)
        self.assertFalse(self.marker.exists(), "the watchdog forgets its own record")
        self.assertTrue(command_tab_enabled())


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    SPACEMAN, AGENT = (str(Path(path).resolve()) for path in sys.argv[1:3])
    unittest.main(argv=[sys.argv[0], *sys.argv[3:]])
