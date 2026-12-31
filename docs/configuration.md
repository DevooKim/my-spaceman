# Configuration

Spaceman loads configuration when `spaceman-agent` starts and reloads it automatically whenever the
file changes on disk:

```text
~/Library/Application Support/Spaceman/config.toml
```

Set `SPACEMAN_CONFIG` in the agent's environment to override that path. A missing file uses
defaults. Invalid configuration at startup is logged to stderr (terminal launches) or
`~/Library/Application Support/Spaceman/agent.log` (app-bundle launches); Spaceman falls back to
defaults and ignores workspace state so parked windows restore first. If an edit saved while running
fails validation, the agent logs the error and keeps the last valid configuration.

The complete annotated template is [config.example.toml](../config.example.toml). Validate or edit
`config.toml` from Terminal or Settings:

```sh
spaceman config-check "$HOME/Library/Application Support/Spaceman/config.toml"
spaceman config <path|show|get|set|reset|check> [--json]
spaceman rules <list|add|remove> ... [--json]
spaceman workspaces <list|assign|launch|clear> ... [--json]
```

Settings and the `spaceman config`, `rules`, and `workspaces` subcommands edit `config.toml`
atomically in place: returning a key to its default removes that key (and any table it empties),
keeping other comments, key order, and formatting. A comment directly above a removed key or entry
is removed with it, while a comment separated by a blank line stays. No-op commands leave the file
untouched.

## Current Schema

The parser rejects unknown fields. The root must set `version = 1` and may include `[settings]`,
`[settings.gaps]`, `[shortcuts]` (see [Shortcuts](#shortcuts)), `[labs]` (see [Labs](#labs)), and
repeated `[[rules]]` and `[[workspaces]]` tables.

```toml
version = 1

[settings]
hud = true                            # default: true; non-activating Workspace HUD
hud_style = "icons"                   # default: "icons"; or "layouts"
hud_position = "bottom"               # default: "bottom"; or "top"
layout = "dwindle"                    # default: "dwindle"; or "columns", "scroll"
# scroll_visible_columns = 2          # default: unset (columns keep their own widths); 1 through 5 equal columns
scroll_column_width = 0.5             # default: 0.5; a new "scroll" column's width, 0.05 through 1.0 of the display
language = "system"                   # default: "system"; Settings window language: "system", "ko", or "en" (My Spaceman)
scroll_center_focused_column = "never" # default: "never"; or "always", "on_overflow"
scroll_animation = true               # default: true; the "scroll" strip slides to its new places
update_channel = "stable"             # default: "stable"; or "dev" (every merge to dev)
mouse_follows_focus = "off"           # default: "off"; or "display", "window"
trackpad_swipe = true                 # default: true; horizontal swipe switches workspaces
trackpad_swipe_fingers = 3            # default: 3; 3 or 4 fingers
trackpad_swipe_threshold = 15         # default: 15; 3 through 40 (% of trackpad width)
trackpad_swipe_suppress_scroll = true # default: true; suppress app scroll during swipes
menu_bar_icon = "full"                # default: "full"; or "compact", "off"
pause_on_builtin_display = false      # default: false; auto-pause on laptop screen alone
per_display_workspaces = false        # default: false; independent 1-10 per display
float_new_windows = false             # default: false; open unrecognized new windows floating
float_size_percent = [72, 78]         # default: [72, 78]; first float, % of the work area (10-100)
float_max_size = [1600, 1000]         # default: [1600, 1000]; largest first float, 120-16384 pt
float_clamp_to_tile = false           # default: false; never larger than the tile it leaves
single_window_max_width = 0           # default: 0 (off); or 320 through 16384 points
single_window_max_height = 0          # default: 0 (off); or 320 through 16384 points
workspace_order = []                  # default: []; workspaces listed first, in order

[settings.gaps]                       # every key defaults to 0
inner = 0                             # points between tiled windows, 0 through 48
outer = 0                             # fallback screen-edge padding, 0 through 128
top = 0                               # per-edge override in place of outer, 0 through 128
bottom = 0
left = 0
right = 0

[[rules]]
bundle_id = "com.example.Application" # optional ASCII case-insensitive match
title = "Preferences"                 # optional exact match
action = "float"                      # required: "float", "pin", "tile", "route", or "ignore"

[[rules]]
bundle_id = "com.apple.Safari"
title_contains = "Work —"             # optional non-empty case-insensitive substring
action = "route"
workspace = 2                         # required for route; forbidden on other actions
windows = "first"                     # optional, route only: "first" (default) or "all"

[[rules]]
bundle_id = "com.apple.Stickies"
action = "tile"                       # tiles an app Spaceman floats by default

[[float_sizes]]
bundle_id = "com.mitchellh.ghostty"   # required; first match wins
title_contains = "Downloads"          # optional, as in rules (title also works)
size = [1400, "70%"]                  # required: points (120-16384) or "N%" of the work area

[[workspace_settings]]
workspace = 3                         # 1 through 10 or "A" through "Z"; unique
layout = "columns"                    # optional; else settings.layout
single_window_max_width = 1600        # optional; else settings value; 0 (off) or 320-16384
single_window_max_height = 0          # optional; at least one of the three keys

[[workspaces]]
workspace = 9                         # 1 through 10 or "A" through "Z"; unique
monitor = "main"                      # optional when launch is set
launch = "com.tinyspeck.slackmacgap"  # optional when monitor is set; bundle ID or ["a.b", "c.d"]
```

Each rule requires at least one of `bundle_id`, `title`, or `title_contains`, and every matcher
present must match. Rules run in file order and the first match wins. Unmatched windows use
Spaceman's built-in defaults: a static list of utilities (`FLOATING_BUNDLES` in `src/defaults.blood`:
Stickies, Calculator, Dictionary, Clock, Weather, System Settings, Passwords, Photo Booth, Voice
Memos, Digital Color Meter, Archive Utility, Keychain Access, 1Password 7 and 8, Bitwarden, Raycast,
Alfred, CleanShot X, and Hex) floats at native size, as do dialogs, settings windows, secondary
pop-up windows (such as Little Ardia or Arc's Little Arc), Chromium popup and extension pop-out
windows, and movable non-resizable windows (see [Compatibility](compatibility.md)); all other
eligible windows tile.

- `float`: keeps the window's native size on its workspace (parking and restoring with switches)
  without tiling or resizing it.
- `pin`: floats the window and keeps it visible across every workspace on its display. Switching
  workspaces never parks it and focusing it never switches workspaces, while pause, quit, and
  restart still restore it. `spaceman ctl pin` toggles a manual pin that survives restarts.
- `tile`: tiles the window even if Spaceman would otherwise float it as a dialog, settings window,
  secondary pop-up window (such as Little Ardia or Arc's Little Arc), Chromium popup or extension
  pop-out window, non-resizable window, or built-in floating utility (see
  [Compatibility](compatibility.md)). A window that refuses or resets its tile size moves to its
  tile's origin and keeps its own size there; `Option+Shift+Space` still floats it temporarily.
- `route`: assigns a newly opened window to workspace `1`–`10` or named workspace `A`–`Z`. By
  default (`windows = "first"`), a bundle-only `route` rule routes the app's first tiled window (a
  startup splash that floats from the start does not consume it, while manually or rule-floating an
  already-routed tile still counts) and leaves secondary windows on the active workspace. Title
  matchers (`title` / `title_contains`) and `windows = "all"` (`spaceman rules add --app <id>
  --workspace <ws> --windows all`) route every matching new window. Dialogs, popups, and
  non-resizable windows stay floating on the routed workspace (parked if hidden). Existing slots are
  never re-routed on native-tab replacement; a tab candidate appearing at an app's existing tile
  waits up to 1 second for a tab switch to settle before `route` treats a detached tab (`Move Tab to
  New Window`) as a new window.
- `ignore`: opts matching windows out of management completely (never tiled, owned, moved, or
  parked). Previously managed windows are released when next observed on screen, including after
  `Pause` restores them.

In Settings › Rules, drag app icons between workspace cards and `Floating`, click `+` / `Add app`
(adding a second rule for an app opens its title filter sheet and inserts the rule ahead of the
app-wide rule), or right-click a rule to edit `Title filter…`, switch to `Float` or `Pin on all
workspaces`, or remove it. My Spaceman: the sheet's field starts empty or with the rule's filter;
`Match` chooses `Contains` (writes `title_contains`) or `Exact` (writes `title`, removing the other
key), and an empty field means every window. `Open windows` lists the titles of that app's open
windows (up to 12, read when the sheet opens); picking one fills the field. `Floating by default`
lists running built-in utility floats so you can override them with `Tile` or `Pin on all
workspaces`. My Spaceman: the menus that add a running app, here and under Layout and Workspaces,
list menu-bar apps too, whether or not one of their windows is open; macOS's own agents and helpers
inside other apps stay out.

Title matching runs live in memory; only your filter string is saved in `config.toml` (see
[Security and Privacy](security-and-privacy.md)). Windows not matched by `route` or `ignore` may
recall a remembered workspace on startup or relaunch; see
[Remembered Placements](#remembered-placements).

## Workspace HUD

`settings.hud` enables (default `true`) or hides the non-activating Workspace HUD capsule.
`settings.hud_style` selects `"icons"` (workspace labels and app icons, default) or `"layouts"`
(miniature tile geometry with app icons), and `settings.hud_position` places the capsule at the
`"bottom"` (above the Dock, default) or `"top"` (below the menu bar) of each display. Settings ›
General › Workspace HUD switches `Off`, `Icons`, and `Layouts`, with `Customize…` for `Position`.

## Mouse Follows Focus

`settings.mouse_follows_focus` controls pointer warping on explicit keyboard or `spaceman ctl`
commands (`switch`, `back-and-forth`, `move-workspace`, `focus`, `move` onto a visible workspace,
`move-tab --follow`, and cross-display `move-direction`):

- `"off"` (default): never moves the pointer.
- `"display"`: warps to the center of the newly focused window (or empty target display) only when
  the pointer is on another display.
- `"window"`: warps whenever the pointer is outside the newly focused window's accepted frame (or
  empty target display).

Spaceman never warps the pointer on passive observation cycles, external app activations, `⌘Tab`,
clicks, swipes, drags, or while a mouse button is held. My Spaceman: whatever this setting,
focusing Gemini borrows the pointer for a moment when it is on another display (see
[Compatibility › Self-Moving Windows and Parking](compatibility.md#self-moving-windows-and-parking)).

## Trackpad Swipe

- `settings.trackpad_swipe` (default `true`): enables horizontal trackpad workspace swipes; `false`
  leaves the gesture to macOS.
- `settings.trackpad_swipe_fingers` (default `3`, or `4`): chooses the finger count, leaving the
  other count to macOS (`4` leaves three-finger gestures such as Accessibility's "Three Finger Drag"
  to macOS). Legacy `[labs] four_finger_swipe = true` resolves to `4` when
  `trackpad_swipe_fingers` is unset.
- `settings.trackpad_swipe_threshold` (`3`–`40`, default `15`): horizontal travel across the
  trackpad width required to switch. Settings › Shortcuts › Switch & move offers `Short` (`6%`),
  `Normal` (`15%`), and `Long` (`25%`), showing custom TOML values until a preset is picked.
- `settings.trackpad_swipe_suppress_scroll` (default `true`): drops app `ScrollWheel` and post-swipe
  momentum events during recognized workspace swipes while tiling; two-finger scrolling, mouse
  wheels, vertical swipes, and drags pass through untouched.

All four swipe settings reload live. Because macOS Spaces gestures sit above session event taps, set
"Swipe between full-screen applications" to the other finger count or off in System Settings ›
Trackpad when you want only Spaceman to switch.

## Built-in Display Auto-Pause

`settings.pause_on_builtin_display` (default `false`, Settings › General › `Pause on built-in
display`) automatically pauses tiling and restores windows when only a built-in laptop display is
connected, and resumes tiling when an external display reconnects (if Accessibility is trusted).
Transitions show a brief HUD toast (`Tiling paused — built-in display` / `Tiling resumed — external
display`) even when `hud = false`. Manual pause while an external display is connected is never
overridden on reconnect, manual resume on the built-in display holds until connected displays change
again, and desktop Macs without a built-in display never auto-pause.

## New-Window Layout

`settings.layout` (Settings › Layout › `New windows`) chooses how newly opened windows split the
workspace and applies immediately to future windows without rearranging existing layouts:

- `"dwindle"` (default): binary space partition. The first window fills the display, and each new
  window splits the focused (or most recently added) tile along its longer side. When a tile closes,
  moves, or floats, auto-chosen splits inside the expanded area re-orient outermost first to match
  their new longer side while preserving order and weights; splits set manually (`Option+/`, pointer
  drops, or perpendicular moves) keep their axis across closes and restarts.
- `"columns"`: each new window joins the focused tile's split as an equal sibling.
- `"scroll"` (My Spaceman): a strip of side-by-side columns that may be wider than the display, in
  the manner of niri. Each new window opens a column to the right of the focused tile's column.
  Each column keeps its own width, a fraction of the display: a new column takes
  `settings.scroll_column_width` (default `0.5`, `0.05` through `1.0`; Settings › Layout ›
  `Column width`), and `column-width next|prev` (`Option+.` / `Option+,`) cycle the focused column
  through 1/3, 1/2 and 2/3, `column-width full` (`Option+Shift+F`) toggles it between the whole
  display and its earlier width, and `resize grow|shrink` on a window alone in its column change
  the column's width by 5% (`resize width POINTS` sets it; on a stacked window they still size it
  within its column). `balance` gives every column the same width, the widest with which all of
  them fit on the display: 1/2 for two, 1/3 for three. From four on they keep 1/3 each and the
  strip scrolls, and a window whose minimum width is larger gets that while the others share the
  rest. In a stack it evens the windows' heights first, and the columns once those are even. A
  column's width lasts through a restart, and through its app quitting and
  opening again where that returns the window to its place beside other tiles (see [Remembered
  Placements](#remembered-placements)). A column keeps its width when windows are stacked into or
  out of it and when columns move; a window taken out of a stack opens at `scroll_column_width`.
  From two columns on, the display is a window onto the strip: a strip narrower than the display
  stays at its left edge, and the strip scrolls just far enough to show the whole focused column,
  whether focus moves by shortcut, click, or `Command+Tab`, never past either end. A column with
  any part on the display stays at its place on the strip, past the display's edge however little
  of it shows, as long as no other display shares that edge; past a shared edge it counts as out
  of view, since its window would show on the neighbor. Clicking such a column focuses it and
  scrolls it whole into view. A column is at least as wide as the widest minimum width its windows
  are known to have (learned the first time a window refuses a narrower frame, and fitted at once):
  the columns after it start where that window really ends, and the focused column whole in view
  means the whole window. The column's own width is kept, and it returns to it once the window
  accepts it. With
  `settings.scroll_visible_columns` set (1 through 5; Settings › Layout › `Columns in view`), columns
  share the display equally instead: while the strip has more columns than that, that many share
  the display at equal widths, and the width commands do nothing. Columns wholly out of view are
  never moved off screen: their windows wait behind the focused window, at its frame. A window
  past a free edge stays a tile of its workspace; leaving the workspace parks it with a recovery
  frame wholly on its display, and pause, quit and restart move it wholly onto its display first,
  so the next launch finds it there. After a crash it stays where the strip put it, partly on
  screen, and is tiled again only once its center is back on a display.

  Every change of the strip's places slides: a focus shortcut, a click or `Command+Tab` that
  scrolls, a window opening or closing, `column-width`, `resize` on a column, the `column`
  commands, moving a window, and stacking up or down. The windows travel by position in about a
  fifth of a second (faster while slides follow each other, as while a key repeats); a window
  that grows takes its new size before it moves and one that shrinks after, so no desktop shows
  between columns. A window in transit keeps a sliver on its own display and never crosses onto
  a neighboring one, nor over a pinned column: a column a shortcut brings into view from that side
  is uncovered in its place as the ones over it slide away, in half the time between windows of
  one app, where the keyboard has to wait for it (a click or `Command+Tab` raises it at once). A
  pause or quit waits for one slide at most. `settings.scroll_animation = false` (My Spaceman;
  Settings › Layout › `Animate scrolling`) writes every change at once. Directional focus and moves
  walk the whole strip, columns out of view
  included. Moving a window up or down past the end of its column stacks it into the column to its
  left (to its right from the first column), and moving a stacked window past the end of its stack
  opens its own column to the right; the split axis never flips. `column consume-or-expel
  left|right` does the same sideways: a window alone in its column joins the neighboring column on
  that side at the bottom of its stack (nothing at the strip's end), and a stacked window leaves
  its column for one of its own on that side at `scroll_column_width`. A single column, and with
  `scroll_visible_columns` set no more columns than that, tiles like any split and resizing works as
  usual; while equal columns scroll, width resizing waits until the columns fit again. A window
  larger than the focused one's frame (a minimum size) can show past its edges while it waits, and
  a see-through focused window shows the ones behind it.

  `settings.scroll_center_focused_column` (My Spaceman; Settings › Layout › `Center focused
  column`) sets where the strip puts a newly focused column: `"never"` (default) scrolls the least
  that shows it whole; `"always"` centers it on the display whenever focus moves, so the strip may
  show empty space past its first or last column (a single column, or `scroll_visible_columns`
  set with no more columns than that, is not a strip and stays as it is); `"on_overflow"` centers
  it only when it was not whole in view and otherwise leaves the strip where it is, short of
  empty space past either end. A column partly in view follows the rule above wherever it falls.
  `column center` puts the focused column in the middle of the display in any mode, the first and
  the last one too, with empty space past the strip's end where there is no column. It stays there
  until another column comes into view, or until the command is given again, which puts the strip
  back where it stood. The `column` commands work in a Scroll workspace, in both width modes, and
  say so in the status line elsewhere:

  | Command | Does |
  | --- | --- |
  | `column center` | Put the focused column in the middle of the display, or the strip back; see above |
  | `column focus first\|last` | Focus the first or last column: the tile focused last in it, else its topmost |
  | `column move left\|right` | Swap the focused column, every window stacked in it and its width, with its neighbor; nothing at the strip's end |
  | `column move first\|last` | Move the focused column to the start or end of the strip |
  | `column move-to WORKSPACE` | Send the whole column to workspace `1`–`10` or `A`–`Z`. Into a Scroll workspace its windows arrive as one stacked column of the same width (where columns keep their own widths); into any other layout they arrive as that layout's ordinary new tiles. A window of the column moves as `move` does, so a workspace on screen on another display takes focus there |
  | `column consume-or-expel left\|right` | See above |
  | `column pin` | Pin the focused column to the side of the display it is on, or unpin it; see below |

  After each of these the strip scrolls to keep the focused column in view and slides to its new
  places. Default shortcuts, with the base modifier `[shortcuts] modifier` (`Option`) held
  by each: `Home` and `End` focus the first and last column, `Control+Home` and `Control+End` move
  the column to the start and end, `Control+Shift+Left` and `Control+Shift+Right` move it one
  place, and `Shift+.` pins or unpins it; with `Control` already in the base modifier, moving to an
  end has no default (it would be the chord of focusing it). `column center`, `column move-to` and
  `column consume-or-expel` have no default shortcut.

  A **pinned column** (`column pin`, My Spaceman) stays at the side of the display it is on while
  the other columns scroll in what it leaves; one in the middle, or filling the display, goes to
  the left. A workspace has at most one: pinning another replaces it, and the pin lasts as long as
  a column's width does, through restarts and relaunches. The strip's columns never cross or cover
  it, and no move takes a column past it. Directional focus reaches it past the strip's end on its
  side, and leads from it to the column in view beside it; focusing it leaves the strip where it
  is. `column focus first|last` pass over it, and a window opened while it has focus opens beside
  the strip's column in view. It is up to 2/3 of the display wide, so `column-width full` does
  nothing on it, and on a column beside it fills the rest. When a window beside it has a minimum
  width that needs more, the pinned column gives way; when it cannot, the focused window covers
  part of it. A strip's column always meets the pinned one, so `scroll_center_focused_column` does
  not apply beside it and desktop can show past the strip's last column; `column center` puts a
  column in the middle of what the pinned one leaves, and never moves the pinned one itself. A
  column alone on its workspace fills the display, pinned or not. It is not the same as `pin`,
  which floats a window over the tiles of every workspace.

`[[workspace_settings]]` `tile_only` (My Spaceman) lists the bundle IDs of the only apps whose new
windows tile on that workspace; every other app's open floating there at their native size, as
`settings.float_new_windows` does everywhere, and an empty list floats every app's:

```toml
[[workspace_settings]]
workspace = 3
tile_only = ["com.mitchellh.ghostty", "dev.zed.Zed"]
```

The workspace is the one a `[[rules]]` route sends the window to, else the one showing on the
display it opens on. Precedence matches `float_new_windows`: an explicit `[[rules]]` `tile`,
`float`, `pin`, or `ignore` wins either way, then saved workspace and relaunch placement, then
`tile_only`. It decides only how a window opens: windows already tiled stay tiled, a window moved
there later keeps its state, and Toggle Float (`Option+Shift+Space`) still tiles or floats any
window by hand. Settings › Layout › `Per workspace` edits it with `Tile only chosen apps` and
`Tiled apps` › `Add app`.

`[[workspace_settings]]` (My Spaceman) gives one workspace its own `layout`, falling back to
`settings.layout` where it sets none. A window joins a workspace in that workspace's layout, whether
it opens there, is routed or launched there, or moves there from another workspace or display, and
the workspace it leaves re-fills in its own. Like `settings.layout`, a change applies to future
windows without rearranging existing layouts. Settings › Layout and `spaceman config` edit only the
global value; `[[workspace_settings]]` is edited under Settings › Layout › `Per workspace` (`Add
workspace`, then `Default`, `Dwindle`, `Columns`, or `Scroll` and each lone-window cap) or in `config.toml`, which
the CLI keeps as written.

`settings.language` (My Spaceman, default `"system"`; `"system"`, `"ko"`, or `"en"`; Settings ›
General › `Language`) sets the Settings window's language. `"system"` shows Korean when macOS's
first preferred language is Korean and English otherwise. Changes take effect immediately without
restarting.

`settings.float_new_windows` (default `false`, TOML/CLI: `spaceman config set float_new_windows true`) opens unrecognized new windows floating at their native size without resizing existing tiles. Precedence is explicit `[[rules]]` first, then saved workspace/relaunch placement, then `float_new_windows`. Already-tiled windows, native-tab switches, and windows returning from native fullscreen stay tiled; press `Option+Shift+Space` to tile any floating window into the chosen `layout` (`dwindle` or `columns`).

## Float Sizes

`Option+Shift+Space` lifts a window into a centered card the first time it floats; later toggles
restore where it last floated. The card is `settings.float_size_percent` of the display's work area
(default `[72, 78]`, 10 through 100 percent), capped at `settings.float_max_size` (default
`[1600, 1000]`, 120 through 16384 points). `settings.float_clamp_to_tile = true` also keeps it no
larger than the tile it leaves, so a narrow column stays narrow. Each key is also a CLI setting, with
pairs written `WIDTH,HEIGHT`: `spaceman config set float_size_percent 80,85`.

`[[float_sizes]]` gives an app its own first-float size: `bundle_id` (required), optional `title` or
`title_contains` matched as in `[[rules]]`, and `size = [width, height]`, each points or a `"N%"`
string of the work area. Entries run in file order and the first match wins; the same matcher twice
is an error. An entry ignores `float_max_size` and `float_clamp_to_tile` and is bounded only by the
display. It only sizes the float: whether a window floats stays with `[[rules]]`,
`Option+Shift+Space`, and `float_new_windows`. An entry sizes a window's first `Option+Shift+Space`
float, and also a new resizable window that a `float` or `pin` rule or `float_new_windows` floats
where it opens, centered on its display (the `[settings]` default only applies to
`Option+Shift+Space`). Dialogs, fixed-size windows, built-in floating utilities, and windows with a
remembered floating placement keep their own size. Entries take effect for the next new or first
float, never resizing windows already floating. The CLI keeps them as
written. Settings › Layout › `Floating windows` (My Spaceman) sets the first float's size (`Small`,
`Medium`, `Large`), `Largest first float`, and `Stay within the tile`, and lists app-wide entries: `Add
app` picks a running app, and each app's menu offers preset sizes and `Remove`. Other sizes and title
matchers are edited in `config.toml`.

## Gaps, Screen Edges, and Single-Window Width

`[settings.gaps]` sets `inner` (`0`–`48` pt between neighboring tiles at every split depth) and
screen-edge padding (`0`–`128` pt, yielding before the tiled area shrinks below `320 × 240` pt).
`outer` pads every edge without its own key; `top`, `bottom`, `left`, and `right` override `outer`
for their edge, including an explicit `0`:

```toml
[settings.gaps]
inner = 6
outer = 8
top = 0
```

`single_window_max_width` and `single_window_max_height` (`0` for off, or `320`–`16384` pt) center a
lone tiled window or any Fullscreen Layout stack inside the padded work area on wide displays. Each
axis cap works independently (`Settings › Layout › Wide displays`). `[[workspace_settings]]` (My
Spaceman) sets either cap for one workspace (`0` turns it off there), falling back to `[settings]`
for the axis it leaves out; the cap follows the workspace to whichever display shows it.

Settings › Layout edits gaps with one `Window gaps` slider, or per-channel under `Customize
separately` (`Between windows`, `Screen edges`, and each edge). Via CLI (`spaceman config
set|get|reset`), `gaps.outer` reads or writes `outer` itself while `gaps.<edge>` and `config show`
report resolved edge padding; setting an edge to `0` while `outer` is non-zero keeps an explicit `0`
until `spaceman config reset gaps.<edge>` restores inheritance from `outer`.

## Shortcuts

`[shortcuts]` configures Spaceman's global hotkeys and reloads live without a restart:

```toml
[shortcuts]
defaults = true                       # default: true; false registers only [shortcuts.bindings]
modifier = "alt"                      # default: "alt"; base modifier for built-in shortcuts
option_click_keep_visible = true      # default: true; Option-click won't hide the previous app

[shortcuts.bindings]
"alt+shift+ctrl+left" = "focus left"
"alt+v" = "float"
"alt+j" = "layout"                    # replaces built-in Option+J (focus down)
"alt+shift+b" = "balance"
"ctrl+alt+w" = "resize width 1200"
"alt+h" = "none"                      # unbinds built-in Option+H
```

- **Chords:** one or more modifiers (`alt`/`opt`/`option`, `cmd`/`command`, `ctrl`/`control`,
  `shift`; at least one of `alt`, `cmd`, or `ctrl` is required) plus one key, joined by `+` (`alt++`
  binds `+`). Single characters follow the active keyboard layout; `1`–`9` and `0` (workspace 10)
  use the physical ANSI number row; named keys are `left`, `right`, `up`, `down`, `return`
  (`enter`), `tab`, `space`, `escape` (`esc`), `backspace` (`delete`), `forwarddelete`, `home`,
  `end`, `pageup`, `pagedown`, and `f1`–`f12`. Global chords intercept keys in every app (`alt+left`
  replaces Option+arrow word jump in text fields).
- **Commands:** `"none"` (unbinds a built-in chord) or `switch WORKSPACE`, `switch next|prev`,
  `move WORKSPACE [--follow]`, `move next|prev [--follow]`, `move-tab WORKSPACE [--follow]`,
  `back-and-forth`, `move-workspace [next|prev|DISPLAY]`, `focus left|down|up|right|next|prev|recent`,
  `move-direction left|down|up|right`, `layout`, `fullscreen`, `float`, `pin`, `resize shrink|grow`,
  `resize width|height POINTS`, `balance`, `column-width next|prev|full` and `column center|focus first|last|move
  left|right|first|last|move-to WORKSPACE|consume-or-expel left|right|pin` (My Spaceman), and `retile`
  (see [Controls › CLI](controls.md#cli)).
  Bindings claim chords ahead of built-ins; with `defaults = false`, at least one command must be
  bound. Duplicate chords or unknown keys/commands are config errors; bindings for disabled
  workspaces or untypeable keys are skipped and logged in `agent.log`.
- **Base modifier and non-US layouts:** `modifier` moves every built-in shortcut at once (`Shift` is
  reserved for built-in Move chords; explicit `bindings` keep their exact chords). Built-in plain
  `alt`/`alt+shift` shortcuts never claim a key that is the active layout's only way to type
  `@ [ ] { } | \ ~` (such as German QWERTZ `Option+L` and `Option+5`–`9`), logging skipped chords to
  `agent.log`. Brand-new installs with no existing config or state on such layouts seed `modifier =
  "ctrl+alt"` automatically; existing installs keep `"alt"`.
- **Secure Input:** While any app holds macOS Secure Input (password fields, Secure Keyboard Entry),
  macOS withholds shortcuts without `ctrl` or `cmd`. Pressing `Option` shows a HUD toast naming the
  holding app, and holds past 1.5 seconds surface `Shortcuts paused by <App> (Secure Input)` and
  `Change Shortcut Modifier…` in the menu bar. Modifiers containing `ctrl` or `cmd` (`"ctrl+alt"`,
  `"cmd+alt"`, `"ctrl+alt+cmd"`) continue working through Secure Input.
- **`option_click_keep_visible`:** When `true` (default), strips `Option` from cross-app normal and
  floating window clicks while tiling so macOS does not hide the current app on `Option`-click (or
  all other apps on `Option+Command`-click), leaving in-app clicks, menus, the Dock, Control Center,
  and desktop clicks untouched.
- **Settings › Shortcuts:** Click any shortcut tray to record a new chord (`esc` cancels, `⌫`/`Delete`
  clears to `none`, keypad keys and chords without `⌥`/`⌃`/`⌘` or already in use are refused, and
  shifted equivalents like `alt+shift+=` / `alt++` match). `Base modifier` picks `⌥`, `⌃⌥`, or
  `⌃⌥⌘`, and `Reset to defaults` clears `defaults`, `modifier`, and `bindings`. If a new table fails
  registration, the previous shortcuts keep running and differing rows note `Previous shortcuts
  still run`.

## Menu Bar Icon

`settings.menu_bar_icon` (reloads live; Settings › General › `Menu bar icon`) selects `"full"`
(default: a layout glyph and workspace label per display), `"compact"` (the last-focused display's
glyph and label; the menu still lists every display), or `"off"` (no menu-bar item; reopen
`Spaceman.app` or run `spaceman ctl open-settings` to open Settings).

## Labs

`[labs]` gates experimental features, all `false` by default. With all switches off, no extra
shortcuts register and behavior is unchanged. Unknown keys are config errors, though retired Lab
booleans from earlier releases remain accepted on read so upgrades never break existing files.
Settings › Labs groups the eight switches under `Focus`, `Window tools`, `Switching`, and `Diagnostics`, and
`spaceman config set|get|reset labs.<key>` edits them from Terminal:

```toml
[labs]
scratchpad = false          # i3/sway-style Scratchpad (⌥\ and ⌥⇧\)
activity = false            # Settings › Activity live arrangement log and diagnostics
focus_follows_mouse = false # focus the tile the pointer comes to rest on
window_overlay = false      # hold modifier+Shift for an action card on the pointed window
command_tab = false         # cross-workspace ⌘Tab Desk Switcher with crash watchdog
swipe_scrub = false         # finger-tracked Workspace HUD swipe picker
focus_border = false        # highlight ring around the focused window
dim_inactive_displays = false # subtle dark wash over inactive displays
```

- `scratchpad`: enables `Option+\` / `Option+Shift+\` and `spaceman ctl scratchpad` live (see
  [Controls › Scratchpad](controls.md#scratchpad-lab)). Turning it off restores hidden scratchpad
  windows onto the tiles.
- `activity`: shows Settings › Activity (24-hour journal health, arrangement log, process vitals,
  and `Save snapshot`; see [Recovery › Diagnosing Odd Arrangements](recovery.md#diagnosing-odd-arrangements)).
  `spaceman doctor` and `journal.jsonl` stay active even when `activity = false`.
- `focus_follows_mouse`: focuses a visible tile after the pointer moves onto it and rests for ~150
  ms without a click, so passing across tiles toward the menu bar or leaving a stationary pointer
  after a keyboard switch never steals focus. Floats, the Scratchpad, unmanaged windows, open menus,
  held mouse buttons, Space slides, Mission Control / App Exposé / Show Desktop, the menu bar, the
  Dock, the Workspace HUD, Settings, and warps performed by `settings.mouse_follows_focus` do not
  trigger hover focus (until the pointer moves again).
- `window_overlay`: holding `[shortcuts] modifier` + `Shift` (`Option+Shift` by default) dims the
  window under the pointer and opens a non-activating action card on it (see
  [Controls › Window Overlay](controls.md#window-overlay-lab)).
- `command_tab`: hands `⌘Tab` and `⌘⇧Tab` to Spaceman's cross-workspace Desk Switcher while tiling
  runs, guarded by a pipe-EOF watchdog and `spaceman ctl restore-command-tab` so native Dock `⌘Tab`
  returns immediately on pause, quit, or crash (see [Controls › ⌘Tab Switcher](controls.md#tab-switcher-lab)).
- `focus_border`: draws a subtle click-through highlight ring around the focused window.
- `dim_inactive_displays`: dims inactive displays when multiple displays are connected.
- `swipe_scrub`: turns horizontal trackpad workspace swipes into a finger-tracked Workspace HUD
  picker that previews across workspaces and commits one switch on release (see
  [Controls](controls.md)).

## Remembered Placements

Process-scoped `workspace-state.json` slots cannot outlive a reboot or app relaunch, so Spaceman
also records per-bundle placements in mode-`0600` `window-memory.json` (up to 32 windows across 128
apps, updated after an arrangement holds steady for 10 seconds so quitting windows one by one never
erases saved layouts). Multi-window apps store bounded window titles and `AXDocument` paths locally
solely for recall matching; titles never enter other state files, logs, `doctor`, `ctl debug`, or UI.

A new process with no managed windows claims remembered placements during a 60-second recall window
in four cases:

- **Startup recovery:** within 60 seconds of Spaceman starting, the first time a bundle is seen.
- **Mid-session relaunch:** within 30 seconds of another process of the same bundle quitting (or
  while the old process still owns windows during an in-app restart).
- **Restored arrangements:** whenever an app's saved memory spans two or more workspaces and the new
  process opens two or more windows together (a single-window fresh launch still opens on the active
  workspace).
- **Returning applications:** apps you manually moved to another workspace within 120 seconds of
  opening on the active workspace.

`ignore` rules skip recall, and `route` rules always pick the workspace (while still restoring saved
split neighbors/weights or floating frames on that workspace). My Spaceman: a tile returning to a
Scroll workspace brings its column's width too. Eligible windows match remembered
entries by exact `AXDocument` path, exact or fuzzy normalized title, frame within 8 px, size within
8 px, and finally creation order. Apps that reopen windows at Spaceman's 1-pixel corner parking spot
have those windows cascaded back onto the display first so recall and tiling can adopt them.

## Display Assignments and Launch on Switch

By default, workspaces `1`–`5` use `main` and `6`–`10` use `secondary`. Setting
`settings.per_display_workspaces = true` (Settings › Workspaces › `Separate workspaces per display`)
gives each connected display its own independent workspaces `1`–`10`: shortcuts, `route` rules, and
`ctl switch`/`switch-target` target `1`–`10` on the focused display (ignoring any
`[[workspaces]] monitor` setting on `1`–`10`, while named workspaces `A`–`Z` keep their `monitor`
assignments), `Option+Shift+Tab` moves a workspace's windows to the matching number on the next
display, and unplugging an external display rehomes its windows onto the main display's `1`–`10`.
`ctl switch-target N --window ID` (or `--slot ID`) shows workspace `N` of whichever display holds
that window.

When `per_display_workspaces = false` (and for named workspaces `A`–`Z`), `[[workspaces]] monitor`
accepts `"main"`, `"secondary"` (first non-main display), or an exact display UUID or name from
`spaceman displays` (prefer UUIDs when two displays share a name). Missing displays fall back to
`main` and reclaim their workspace lane on reconnect; Settings › Workspaces preserves unplugged UUID
assignments under `Disconnected displays`.

`[[workspaces]] launch` takes either a single macOS bundle ID (`launch = "com.tinyspeck.slackmacgap"`)
or an ordered, duplicate-free array of bundle IDs
(`launch = ["com.mitchellh.ghostty", "com.apple.Notes", "com.brave.Browser"]`; `monitor` is optional):

```sh
spaceman workspaces launch 2 com.tinyspeck.slackmacgap
spaceman workspaces launch 3 com.mitchellh.ghostty com.apple.Notes com.brave.Browser
spaceman workspaces launch 2 --clear
```

Switching to that workspace focuses any configured app already live there (repeating cycles tiles),
and for each configured app with no live windows on any workspace or in the Scratchpad launches it
via `open -b` (debounced per app for 1.5 s) and routes its initial window onto that workspace (ahead
of any bundle-level `route` rule, for up to 15 s). While tiled launch apps are starting up, Spaceman
reserves their exact target slots in memory and draws non-activating, click-through **Ghost Slots**
(showing only the app icon, display name, and `Launching…` — never window titles or paths) on the
visible workspace: fast apps land straight into their final frames without reflowing when slower
siblings arrive (even out of order), floating apps leave no empty tile holes, and unlaunched slots
expire cleanly after 15 s without ever writing placeholders to `workspace-state.json` or
`parked-windows.json`.

Named workspaces `A`–`Z` are opt-in (enabled when referenced by a `route` rule or `[[workspaces]]`
entry, defaulting to `main`, and retained while persisted state still references them). Enabled
letters register `Option+<letter>` and `Option+Shift+<letter>`, taking precedence over overlapping
built-in letter chords.

`settings.workspace_order` (edited directly in `config.toml`) sets the listing order for the
Workspace HUD, menu-bar menu, and trackpad swipes; unlisted workspaces follow in `1`–`10`, `A`–`Z`
order, and listing a letter never enables it:

```toml
[settings]
workspace_order = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"]
```

## Process Scope

`SPACEMAN_APPLICATION_SUPPORT` overrides the Application Support directory for config, state, logs,
and `control.sock` in isolated tests, and `SPACEMAN_MANAGED_DISPLAY` (`main`, `secondary`, or
`both`) scopes test processes to a subset of displays. Leave both unset in normal use.

## Applying Changes

Rule, workspace, shortcut, gap, swipe, HUD, menu-bar, layout, and Lab edits reload automatically
(Settings › Layout retiles immediately; external file edits apply on the next retile; `update_channel`
applies on the next update check). Newly enabled named workspace letters (`A`–`Z`) register their
built-in shortcuts on the next app start (`spaceman ctl pause`, confirm `paused`, `spaceman ctl
quit`, then `open /Applications/Spaceman.app`; `spaceman ctl restart` restores windows and exits
without relaunching by itself).