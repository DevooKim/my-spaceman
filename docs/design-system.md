# Spaceman Design System

Spaceman's Settings window, its modals and its shortcut keys are drawn with Blood's own
[`ui`](https://github.com/anomalyco/blood/tree/main/pkg/ui) package in OpenCode's design language:

- **`ui`** provides layout, text, input, motion and VoiceOver, and nothing that looks like
  Spaceman.
- **`ui.tokens`** and [`controls/paint.blood`](../agent/src/controls/paint.blood) provide every
  colour, elevation, type style and motion token (`Paint`). Settings follows the system
  appearance, so every view works in light and dark, and it follows Reduce Motion.
- **[`agent/src/controls.blood`](../agent/src/controls.blood)** and `controls/` hold every control
  and the layout tokens ([`controls/tokens.blood`](../agent/src/controls/tokens.blood)).
- Text uses the system font. A control's text helpers translate what they are given
  (`Paint.say`); icons are SF Symbols and apps' own Finder icons.

The window follows OpenCode Desktop's layout: a deep-background sidebar and a raised, rounded
content panel. It opens at 920 × 660, resizes down to 860 × 580, and its cards stop growing at 720
and centre in a wider panel.

Custom-drawn overlay and preview surfaces draw objects, not settings rows, and keep their own
measurements: the Workspace HUD (`agent/src/hud/`), the Window overlay's cards
(`agent/src/window_overlay/`), the Drag drop-slot outline (`agent/src/drag_overlay.blood`), the
Focus border and display dim (`agent/src/focus_overlay.blood`), the Ghost Slots launch overlay
(`agent/src/ghost_overlay/`), shared overlay primitives
(`agent/src/overlay.blood`, `agent/src/overlay/`), the Desk Switcher (`agent/src/switcher/`), the setup tour
(`agent/src/onboarding/`), the Playground shell (`agent/src/playground.blood`), and the Layout
pane's desk miniature (`agent/src/panes/layout/preview.blood`).

The overlays' plates are nearly opaque: nothing blurs the desktop behind a panel. `ui` blends
translucent paint in linear light, where a tenth of white on a dark plate reads as a third, so what
sits on a plate is mixed with `ui.Color.over_srgb` and drawn solid.

## Rules

1. **Tokens only.** Views name a colour by role (`Ink`) or from `Paint.c`, type by `Role`, radii by
   the `RADIUS_*` tokens. Never write a colour literal or a `ui.Font` outside `controls/`.
2. **One text rail, one control rail.** The pane title, section labels and row text all start
   `GUTTER` (32) from the panel's edge, and every row's control ends 32 from the other
   edge. Cards hang outward by `ROW_PX` (16), so a card's edge is 16 from the panel's.
   Nothing indents past the rail: name a sub-row ("Top edge") instead of indenting it.
3. **Sizes come from `controls/tokens.blood`; a new number is a new token with a name.** Row
   heights are tokens (`row_frame`), never hand-typed vertical padding.
4. **A modal is a small page.** Every modal is `controls.modal` with a `ModalWidth`, and reuses the page's rails.
5. **One accent per screen.** `ButtonKind.Primary` marks at most one action per screen. A state
   (an update is ready) is a Secondary button with a `status_dot`.
6. **A settings row never paints a hover.** Only the controls inside it react; a row pressed as a
   whole is built on `controls.row_frame` with its own `on_click`.
7. **Every control has a name for VoiceOver.** The shared controls have one; a control of your own
   calls `describe_label` with translated text, and what only decorates is `decorative`.
8. **Nothing changes, nothing draws.** No canvas that reads the time, no message that re-arms
   itself: a window at rest costs no frame.
9. **Verify by looking.** Render every view you touched as a `--snap` scene at 860 × 580 and
   920 × 660, in dark and light (see [Verification](#verification)), and look at each image.

## Spatial scale (4 pt base)

Allowed steps: **0, 1, 2, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48**. Anything else is a derived
concentric value with a name.

| Token | Value | Use |
|---|---:|---|
| `GUTTER` | 32 | Text rail: pane title, section labels, row text, modal title and footer |
| `ROW_PX` | 16 | Row inset inside a card; `CARD_EDGE` = `GUTTER - ROW_PX` = 16 |
| `SECTION_GAP` | 24 | Between sections on a page |
| `LABEL_GAP` | 8 | Section label to its card |
| `HEADER_H` | 52 | Pane header |
| `ROW_H` | 48 | One-line setting row |
| `ROW_H_DESCRIBED` | 60 | Title + description row |
| `ROW_H_COMPACT` | 28 | Sidebar item, keycap tray, small control |
| `ICON` / `ICON_LEAD` | 16 / 28 | A row's leading glyph and the column it takes |
| `DOT` | 8 | Status dot |
| `SIDEBAR_W` | 220 | Sidebar |
| `CONTENT_MAX` | 720 | Widest a card gets |
| `WINDOW` / `WINDOW_MIN` | 920 × 660 / 860 × 580 | The window as it opens, and its smallest |
| `PANEL_INSET` | 8 | Content panel from the window's top, right and bottom |
| `ModalWidth.{Narrow, Medium}` | 460 / 560 | Medium: Workspace HUD |
| `MODAL_{TOP, BOTTOM, GAP, MARGIN}` | 20 / 16 / 16 / 24 | A modal's vertical rhythm and its clearance from the panel |

Cards are 600 wide at the smallest window, 660 as it opens and 720 from 980 up
(`card_width`, checked in `tokens_tests.blood`). The Rules map takes its width from the card, so it
never needs a number of its own.

## Concentric radius system

`R_inner = R_outer - inset` whenever the inner shape sits closer to the corner than `R_outer`.
When `inset >= R_outer` the inner shape is free and takes its component's own token.

| Shape | Radius | Token | Proof |
|---|---:|---|---|
| Sidebar item, map chip | 4 | `RADIUS_SM` | |
| Push button, quiet button, map tile's app | 6 | `RADIUS_MD` | |
| Card, content panel, map tile | 8 | `RADIUS_LG` | Sits 16 inside the panel: free |
| A card's first and last row | 8 | the card's own corners | The card clips its rows |
| Modal | 10 | `RADIUS_XL` | Cards sit 16 inside: free, stay 8 |
| Key face | 4 | `KEY_FACE_RADIUS` | |
| Key cap, rim 0.5 | 4.5 | `KEY_CAP_RADIUS` | `4 + 0.5` |
| Key tray, pad 3 | 7.5 | `TRAY_RADIUS` | `4.5 + 3` |
| Recorder's hover and listening fill, pad 2 | 9.5 | `TRAY_BUTTON_RADIUS` | `7.5 + 2` |
| HUD marker in its capsule, inset 7 | 15 | `hud.MARKER_RADIUS` | `22 - 7` |
| Drag outline, Focus border | 12 | `overlay.WINDOW_RADIUS` | macOS window corners |
| Dot, switch, HUD capsule | `h / 2` | pill | |

## Typography by role

Three sizes: 14, 13, 12 (and 11 for meta). Make hierarchy by stepping size or colour, never with
two styles of the same size side by side. Views name a `Role` and an `Ink`, never a font.

| Where | `Role` | `Ink` |
|---|---|---|
| Pane title, modal title | `Title` (14/500/21) | `Text` |
| Section label above a card | `Label` (13/530/16), drawn by `section`; a VoiceOver heading | `Muted` |
| Row title, sidebar item | `RowTitle` (13/440/20) | `Text` / `Muted` |
| Button, a value that matters | `Strong` (13/530/20) | `Text` |
| Row description, caption | `Description` (12/440/16) | `Muted`; `Warning` for a missing permission |
| Label accessory, sidebar foot, readout | `Meta` (11/440/12) | `Muted` |
| Tag, small heading | `Tag` (11/530/12) | `Faint` |

## Spaceman pieces

The Playground's `controls`, `controls-menu` and `controls-sheet` scenes show every one of them.

| Job | Piece |
|---|---|
| Settings page (the rails and the rhythm between sections) | `page` |
| Titled card; a card whose label line carries an accessory | `section`, `section_with`; a card alone: `card` |
| A line of copy under a card | `caption` |
| Settings row (title, optional description and glyph, control) | `setting_row`, `toggle_row`; anything else: `row_frame` |
| A row a deep link points at | the row's `lit` |
| A few exclusive choices, as wide as their labels need; in a set width | `choices`; `segmented` |
| A number in a range; a line of text | `slider`; `field` |
| Main and other actions | `button` with `ButtonKind.{Primary, Secondary, Quiet}`; one with nothing to do yet: `button_enabled`; a glyph alone: `icon_button` |
| A menu | `menu_button`, or `opens_menu` and `opens_context_menu` on a control of your own |
| Modal shell, scrim and transition | `modal` |
| Shortcut keys | `keycap`, `tray`, `tray_held`, `chords` |
| Status (never clickable) | `status_dot`, `pulsing_dot` |
| A permission's Allow / Allowed control | `permission_control` |
| An app's icon, or its initial | `app_icon` |
| A name on one line in a set width | `fit` |
| What a control does, while the pointer rests on it | `hint`, inside the control's own `stack` |

## The Customize pattern

A setting with one choice most people make and a few that some people tune keeps a single row:
the choice as a segmented control, and a quiet `Customize…` button beside it that exists only while
there is something to customize. The button opens a `ModalWidth.Medium` sheet:

1. a live miniature of the thing being tuned, built from the real view (the Workspace HUD's sheet
   draws the HUD's stage with the HUD's own capsule);
2. one card of rows, on the page's rails;
3. `Done` in the footer as the default button. Escape and a press outside close it too.

Every change applies as it is made; the sheet has no Cancel. The sheet closes on its own when the
pane changes or its setting is turned off. Which sheet is open is `Ui.sheet` (`Sheet` in
`state.blood`); `draw_sheet` in `panes.blood` draws it.

## Keycap grammar

| Part | Rule |
|---|---|
| Key | `KEY_H` (22) tall with a 1.5 skirt and a 0.5 rim; legend 11/400; sinks by the skirt when pressed |
| Chord | Keys `KEY_GAP` (3) apart, modifiers in macOS order (⌃ ⌥ ⇧ ⌘), then the key |
| Tray | Recessed, `TRAY_PAD` (3) round the keys, so a tray is `TRAY_H` (28) tall |
| Several chords | Trays joined by "or"; none: "Not set" |
| Range | One key with the range as its legend ("1…9, 0", "A…Z"), never ten rows |
| Recorder | The tray is the button; listening shows a red dot, the modifiers held so far, then ⌫ (clear) and esc (cancel). Its fill reaches 2 past the control rail (`Row.hang`), so the tray itself stays on it |
| Result | A check after a saved chord; a refusal names the shortcut already using it |

Shortcut rows show the chord the base modifier produces, never a hard-coded ⌥.

## Copy

- Sentence case for every label, button, title and section label: "Install & restart", "Reset to
  defaults", "Launch at login". Proper nouns keep their capitals: Spaceman, Finder, System
  Settings, Workspace HUD, Dwindle.
- Use "…" (one character) for progress ("Checking for updates…") and for a button that opens a
  further choice ("Customize…").
- A row's description is one phrase with no closing period; it says what the current choice does
  ("Each workspace's apps"), not what the control is. Two sentences keep their periods.
- One line per control. No intro paragraphs above cards, no state words beside switches, no hint
  that repeats a label.
- Say a thing once: the version, the update check and the state's one action live in the
  sidebar foot; General's Updates card repeats an action only with the explanation it needs
  (`Download update`, `Review switch`, or a failed install's reason). My Spaceman: the foot also
  holds a `Release notes` link (`Meta`, `Muted`) that opens a `ModalWidth.Medium` sheet
  of every version's notes (`fork_release_notes`).
- Exception: the native menu bar menu (`src/status_item.blood`) follows the macOS title-case
  convention ("Launch at Login", "Check for Updates...").

## Enforcement

- [`controls/tokens_tests.blood`](../agent/src/controls/tokens_tests.blood) checks the rails, the
  card widths and the concentric radii.
- `scripts/design-tokens.sh`, run by `scripts/check`, finds colour literals, fonts, radii and sizes
  written outside `controls/`. It skips tests and the custom-drawn surfaces listed above. A file may
  exceed zero only up to its ceiling in
  [`scripts/design-token-exceptions.txt`](../scripts/design-token-exceptions.txt), which is empty
  today. Ceilings only go down: `SPACEMAN_UPDATE_TOKEN_CEILINGS=1 scripts/design-tokens.sh`
  rewrites the file and refuses to raise a number.
- [`agent/src/state_tests.blood`](../agent/src/state_tests.blood) draws every Settings scene in
  Korean and fails when a sentence is still English.

## Verification

```sh
scripts/blood build spaceman.agent.main -o /tmp/spaceman-agent
# The named scenes (each area's `scenes`, gathered in agent/src/playground.blood):
/tmp/spaceman-agent --list-scenes
# One scene, with no window:
/tmp/spaceman-agent --scene hud-customize --snap /tmp/hud.png --size 920x660
/tmp/spaceman-agent --scene general --snap /tmp/general.png --theme light --language ko
# The window overlay over a mock desktop of light and dark windows (the `overlay*` scenes):
/tmp/spaceman-agent --scene overlay-send --snap /tmp/overlay.png --size 1440x900
# Several scenes, sizes and themes into one folder (<scene>-<width>[-light].png):
OUT=captures/after SIZES="860x580 920x660 1200x840" THEMES="dark light" \
  scripts/snap-set.sh general hud-customize layout rules workspaces shortcuts activity
```

Render the same scenes on `dev` first for the "before". A snap draws one frame of fixed data: it
proves layout, not the real window, input or motion, which still need a person. `⇧⌘D` in Settings,
or `--playground`, opens the same scenes in a live window beside the running agent.
