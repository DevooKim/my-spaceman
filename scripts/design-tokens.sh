#!/usr/bin/env bash
# The design-token ratchet: counts hand-typed measurements and colours in the Settings UI
# (agent/src/**/*.blood) and fails when a file has more than its ceiling in
# scripts/design-token-exceptions.txt ("<path> <count>"). Ceilings only go down:
#   SPACEMAN_UPDATE_TOKEN_CEILINGS=1 scripts/design-tokens.sh   lower them to today's counts
# What counts is listed in docs/design-system.md, "Enforcement"; the tests are
# scripts/tests/design_tokens.py.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 - <<'PY'
import os, re, sys

EXC = "scripts/design-token-exceptions.txt"
UPDATE = "SPACEMAN_UPDATE_TOKEN_CEILINGS"
# The spacing scale. A literal outside it is a one-off.
SCALE = {0, 1, 2, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48}
# Tests, the controls that define the tokens, and the surfaces that draw objects, not settings rows.
EXEMPT = re.compile(
    r"_tests\.blood$|/tests/"
    r"|^agent/src/(controls|playground|overlay|hud|window_overlay|drag_overlay|focus_overlay"
    r"|ghost_overlay|switcher|onboarding)(\.blood$|/)"
    r"|^agent/src/panes/layout/preview\.blood$")
QUOTED = re.compile(r"""\br(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|//[^\n]*""", re.S)
NUMBER = r"(-?\d[\d_]*(?:\.\d+)?)(?:f32|f64)?"
END = r"\s*(?=[,;)}\n]|$)"

ONE_OFFS = [re.compile(p) for p in (
    r"\bui\.Font\.(?:sized|aligned)\(", r"\bsize_pt:",
    r"\bui\.Color\.(?:from_rgb|srgb)\(", r"\bcontrols\.rgb\(",
    r"\bui\.kit\.(?:dialog|kbd|button|switch|segments)\(")]
SPACING = [re.compile(p) for p in (
    rf"\b(?:gap|pad):\s*{NUMBER}{END}", rf"\bInsets\.all\(\s*{NUMBER}{END}")]
PAIR = re.compile(r"\bInsets\.xy\(([^(),]*),([^(),]*)\)")
SIDES = re.compile(r"\bInsets\s*\{([^{}]*)\}")
SIDE = re.compile(rf"\b(?:left|top|right|bottom):\s*{NUMBER}{END}")
RADIUS = re.compile(rf"\bradius:\s*{NUMBER}{END}")
MIN_H = re.compile(rf"\bmin_h:\s*{NUMBER}{END}")
FIXED = re.compile(rf"\bui\.Box\.fixed\(\s*{NUMBER}\s*,\s*{NUMBER}\s*\)")


def value(text):
    return float(text.replace("_", ""))


def violations(text):
    code = QUOTED.sub(lambda m: "" if m[0].startswith("//") else '""', text)
    spacing = [n for pattern in SPACING for n in pattern.findall(code)]
    spacing += [n for sides in SIDES.findall(code) for n in SIDE.findall(sides)]
    for pair in PAIR.findall(code):
        spacing += [m[1] for m in (re.fullmatch(rf"\s*{NUMBER}\s*", side) for side in pair) if m]
    return (sum(len(pattern.findall(code)) for pattern in ONE_OFFS)
            + sum(value(n) not in SCALE for n in spacing)
            + sum(value(n) >= 3 for n in RADIUS.findall(code))
            + sum(value(n) > 0 for n in MIN_H.findall(code))
            + sum(value(w) > 0 or value(h) > 0 for w, h in FIXED.findall(code)))


files = sorted(os.path.join(folder, name) for folder, _, names in os.walk("agent/src")
               for name in names if name.endswith(".blood"))
if not files:
    sys.exit("design tokens: no sources under agent/src")
counts = {}
for path in files:
    if not EXEMPT.search(path):
        with open(path, encoding="utf-8") as source:
            if count := violations(source.read()):
                counts[path] = count
ceilings = {}
if os.path.exists(EXC):
    for line in open(EXC, encoding="utf-8"):
        if line := line.split("#")[0].strip():
            path, count = line.rsplit(None, 1)
            ceilings[path] = int(count)

raised = [f"{path}: {count} hand-typed measurements, ceiling {ceilings.get(path, 0)}. "
          "Use a token from agent/src/controls/tokens.blood or a Paint colour or font"
          for path, count in counts.items() if count > ceilings.get(path, 0)]
if os.environ.get(UPDATE):
    if raised:
        sys.exit(f"{UPDATE} never raises a ceiling. Fix these files instead:\n  " + "\n  ".join(raised))
    with open(EXC, "w", encoding="utf-8") as out:
        out.write("# Hand-typed measurements left in the Settings UI, per file (scripts/design-tokens.sh).\n"
                  "# A ceiling only goes down: fix the file, then run\n"
                  f"#   {UPDATE}=1 scripts/design-tokens.sh\n")
        out.writelines(f"{path} {count}\n" for path, count in counts.items())
    sys.exit(0)
loose = [f"{path}: ceiling {ceiling} but only {counts.get(path, 0)} left. "
         f"Lower it: {UPDATE}=1 scripts/design-tokens.sh"
         for path, ceiling in ceilings.items() if counts.get(path, 0) < ceiling]
if raised or loose:
    sys.exit("design tokens (docs/design-system.md):\n  " + "\n  ".join(raised + loose))
print(f"design tokens: {sum(counts.values())} hand-typed measurements, none over its ceiling")
PY
