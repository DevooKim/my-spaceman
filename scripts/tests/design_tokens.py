#!/usr/bin/env python3
"""Runs scripts/design-tokens.sh over small made-up trees."""

import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "design-tokens.sh"
# gap, both sides of xy, left, radius, min_h, fixed, font, colour, kit switch; scale values and
# tokens do not count.
SAMPLE = """
fn view(p: Paint, mut v: ui.View<Msg>) {
    v.col("a", ui.Box { gap: 10.0, pad: ui.Insets.xy(18.0, 7.0) }) { mut v => row(mut v) } // gap: 11.0
    v.col("b", ui.Box { gap: 8.0, pad: ui.Insets { left: 5.0, top: GUTTER, right: 0.0, bottom: 4.0 } })
    let style = ui.Style { radius: 6.0, fill: ui.Color.srgb(1, 2, 3) }
    v.row("c", ui.Box { min_h: 44.0, ..ui.Box.fixed(22.0, 22.0) }) { mut v => }
    v.text("d", "x", ui.Font.sized(12.0))
    ui.kit.switch(mut v, "s", "On", true, Msg.Flip, .Dark)
    let fine = ui.Box { gap: SECTION_GAP, min_h: 0.0, pad: ui.Insets.all(12.0), radius: 2.0 }
}
"""


class DesignTokens(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="spaceman-tokens-")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        (self.root / "scripts").mkdir()
        shutil.copy(SCRIPT, self.root / "scripts")
        self.exceptions = self.root / "scripts/design-token-exceptions.txt"

    def write(self, path, text):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text)

    def run_script(self, update=False):
        env = {**os.environ}
        env.pop("SPACEMAN_UPDATE_TOKEN_CEILINGS", None)
        if update:
            env["SPACEMAN_UPDATE_TOKEN_CEILINGS"] = "1"
        return subprocess.run([self.root / "scripts/design-tokens.sh"], env=env, capture_output=True, text=True)

    def count(self, path, text):
        shutil.rmtree(self.root / "agent", ignore_errors=True)
        self.write(path, text)
        result = self.run_script()
        found = re.search(rf"{re.escape(path)}: (\d+) hand-typed", result.stderr)
        self.assertEqual(result.returncode, 1 if found else 0, result.stderr)
        return int(found[1]) if found else 0

    def test_each_kind_of_one_off_is_counted(self):
        self.assertEqual(self.count("agent/src/panes/general.blood", SAMPLE), 10)

    def test_the_controls_the_drawn_surfaces_and_tests_are_exempt(self):
        for path in ["controls.blood", "controls/tokens.blood", "onboarding/desk.blood", "hud/pill.blood",
                     "ghost_overlay.blood", "switcher/cards.blood", "playground.blood",
                     "panes/layout/preview.blood", "panes/shortcuts/pane_tests.blood"]:
            with self.subTest(path=path):
                self.assertEqual(self.count(f"agent/src/{path}", SAMPLE), 0)

    def test_text_is_not_code(self):
        self.assertEqual(self.count("agent/src/view.blood", '''
let url = "https://example.com"; let a = ui.Box { gap: 10.0 } // gap: 11.0
let raw = r#"spaceman://"gap: 13.0""#; let b = ui.Style { radius: 6.0 }
let escaped = "a\\"//b"; let c = ui.Box { gap: 13.0 }
let quote = '"'; // gap: 15.0
'''), 3)

    def test_ceilings_only_go_down(self):
        path = "agent/src/view.blood"
        self.write(path, "ui.Box { gap: 10.0 }\nui.Box { gap: 11.0 }\n")
        for ceiling, code in [(2, 0), (3, 1), (1, 1)]:
            with self.subTest(ceiling=ceiling):
                self.exceptions.write_text(f"{path} {ceiling}\n")
                self.assertEqual(self.run_script().returncode, code)
        self.assertEqual(self.run_script(update=True).returncode, 1)
        self.assertEqual(self.exceptions.read_text(), f"{path} 1\n")
        self.exceptions.write_text(f"{path} 3\nagent/src/gone.blood 1\n")
        self.assertEqual(self.run_script(update=True).returncode, 0)
        self.assertEqual([line for line in self.exceptions.read_text().splitlines() if line[0] != "#"], [f"{path} 2"])


if __name__ == "__main__":
    unittest.main()
