# My Spaceman changelog

## 0.16.0 (upstream 0.3.11)

- My Spaceman is written in Blood instead of Rust (MY-153): the engine, the macOS layer, the CLI and
  every window. Shortcuts, `config.toml`, the saved workspaces and the other state files are
  unchanged and read as they are. `git merge upstream/dev` no longer applies to code; see
  [README.md](README.md).
- Needs macOS 14.4 (was 14.0), the oldest version Blood's runtime starts on.
- The Settings window, setup tour, HUD, `⌘Tab` switcher and window overlay are redrawn with Blood's
  `ui`. The HUD, switcher and overlay card have nearly solid plates instead of Liquid Glass, and
  panels fade in without growing.
- `ctl status` prints its JSON keys in a fixed order instead of alphabetically.

## 0.15.1 (upstream 0.3.11)

- Fixed: `column center` did nothing on the first and the last Scroll column, or while the whole
  strip fit on the display (MY-151). It now puts any column in the middle, beside a pinned one in the
  middle of what that leaves, and holds it there until another comes into view. The same command
  again puts the strip back.
- Fixed: `balance` did nothing to Scroll columns, which have widths and no shares of a split (MY-152).
  It now gives them one width, all of them on the display up to three and 1/3 each from four on. In a
  stack it evens the heights first.

## 0.15.0 (upstream 0.3.11)

- Scroll layout: `column pin` (`⌥⇧.`) replaces `column pin left|right` and `⌥⇧,` (MY-148). It pins the
  focused column to the side of the display it is on, the left one from the middle, or unpins it.
- Scroll layout: a focus shortcut toward a pinned column slides like one away from it (MY-149). A
  column coming from that side, or from the edge of a neighboring display, was raised in its place
  at once and hid the slide. Now it is raised once the others have slid off it. The keyboard goes
  ahead of the slide; between windows of one app it cannot, so that slide takes half the time.

## 0.14.1 (upstream 0.3.11)

- Settings: the menus that add a running app (Rules, Layout, Workspaces) list menu-bar apps too
  (MY-150). An app without a Dock icon was missing, though its windows tile like any other's.

## 0.14.0 (upstream 0.3.11)

- Scroll layout: `column pin left|right` (`⌥⇧,` / `⌥⇧.`) pins the focused column to that side of the
  display, where it stays while the other columns scroll in what it leaves; the same command again
  unpins it (MY-147). One column per workspace, up to 2/3 of the display wide. The others never
  cross or cover it, a neighbor's minimum width narrows it, and directional focus reaches it past
  the strip's end. The pin is saved with the column's width. A toast says what the command did.
- Scroll layout: flipping the strip to rows and back (`⌥/`) no longer resets every column's width.
- Fixed: focusing a column already in view could scroll the strip when a window in another column
  had a known minimum width. The distance was measured on an empty display.
- Fixed: a focus shortcut between columns that each fill the display left the window that scrolled
  out at the display's edge until the next cycle (`recover stranded tiled` in the log).

## 0.13.0 (upstream 0.3.11)

- Scroll layout: a column keeps its width through a restart, which used to put every column back
  at `scroll_column_width` (MY-146). It also keeps it when its app quits and opens again, or its
  window returns from native fullscreen, to its place beside other tiles, and when a macOS Space
  comes back on screen. `workspace-state.json` gains `scroll_columns` and a remembered tile in
  `window-memory.json` gains `column_width`; files without them load as before.

## 0.12.1 (upstream 0.3.11)

- Focusing Gemini no longer throws its window to another display and back (MY-144). Gemini centers
  its window on the display the pointer is on each time it becomes active. When Spaceman focuses it
  from another display, the pointer now waits at the edge of Gemini's display while it activates,
  then goes back to where it was.

## 0.12.0 (upstream 0.3.11)

- Settings: a `Release notes` link in the sidebar's foot opens a sheet of every version's notes,
  newest first and scrolling, with the running version marked `Installed` (MY-142). English
  Settings shows this file; Korean Settings shows `fork/RELEASE_NOTES.ko.md`, written from 0.12.0
  on. Both are embedded at build time, so nothing is read or fetched at run time.

## 0.11.3 (upstream 0.3.11)

- 0.11.2 was merged without the line that puts the apps with a window on screen in launch order, so
  windows found together could be tiled in a different order each time (MY-143). They are in launch
  order again. 0.11.2 was never installed.

## 0.11.2 (upstream 0.3.11)

- 0.11.1 found the apps with a window on screen by process ID alone, a lookup that can miss a
  running app for a moment; the app would then count as exited and its windows could lose their
  places in the layout (MY-143). A missed app is looked for in macOS's list of running apps, as
  before 0.11.1.

## 0.11.1 (upstream 0.3.11)

- Less CPU while nothing changes (MY-143). The Focus border's panel gained a display-check timer
  with every update and kept them all, so it soon drew at the display's rate at rest. The Focus
  border, focus dimming, split and drag previews, workspace HUD, `Command+Tab` switcher and Window
  Overlay now keep one timer each, checking four times a second.
- A cycle no longer describes thousands of hidden windows a background process keeps, such as the
  4,005 of macOS's input source indicator on one Mac (22 ms to 2.5 ms a listing, twice a cycle),
  and looks up only the apps with a window on screen, not every running one (15 ms to 1.6 ms).

## 0.11.0 (upstream 0.3.11)

- Settings › Rules: the title filter sheet chooses `Contains` (writes `title_contains`) or `Exact`
  (writes `title`; saving removes the other key), and a rule with an exact `title` now opens in it
  from its menu, renamed `Title filter…` (MY-141). The sheet also lists the titles of the app's open
  windows (up to 12), read through Accessibility each time it opens; picking one fills the field.
  Those titles stay in memory while the sheet is open and are never logged or saved; only the
  text left in the field is saved, as the rule.

## 0.10.0 (upstream 0.3.11)

- Scroll layout: every column that reaches the display stays at its place on the strip, past a free
  display edge however little of it shows, as in niri; the right edge no longer shows bare desktop
  (MY-139). Past an edge another display shares it still waits behind the focused window. Such a
  window stays a tile of its workspace, parks with a recovery frame wholly on its display, and is
  moved wholly on screen before a pause, quit or restart. Clicking it scrolls it into view.
- A Scroll column is at least as wide as its window's known minimum width, so a window that
  refuses to be as narrow as its column no longer hangs past the display's edge with desktop
  showing on the other side; the columns after it start where it ends. The minimum is learned and
  the strip laid out again in the same command.
- Every change of a Scroll strip slides: width changes, `resize` on a column, the `column`
  commands, moves, stacking, and scrolls from a click, `Command+Tab` or a window opening or
  closing. A growing window takes its size before the slide, a shrinking one after.
  `scroll_animation = false` (Settings › Layout › `Animate scrolling`) writes changes at once.

## 0.9.1 (upstream 0.3.11)

- Settings window: Korean localization for every Settings pane (General, Layout, Rules,
  Workspaces, Shortcuts, Labs, Activity), plus their menus, modals, tooltips, and update notices.
  New `settings.language` key (`"system"` default, `"ko"`, or `"en"`) and Settings › General ›
  `Language` picker; `"system"` follows macOS's first preferred language and changes take effect
  immediately without a restart (MY-140).

## 0.9.0 (upstream 0.3.11)

- Scroll layout: `column` commands (MY-137). `column focus first|last` (`⌥Home` / `⌥End`),
  `column move left|right` (`⌃⌥⇧←` / `⌃⌥⇧→`) and `column move first|last` (`⌃⌥Home` / `⌃⌥End`)
  move the focused column with every window stacked in it and its width. `column move-to
  WORKSPACE` sends it to another workspace, as one stacked column of the same width into a Scroll
  workspace. `column consume-or-expel left|right` takes a window alone in its column into the
  neighbor, or a stacked window out into its own column. `column center` centers the focused
  column once. Settings › Shortcuts lists them; with `Control` already in the base modifier, moving
  to an end has no default.
- `scroll_center_focused_column` (`"never"` default, `"always"`, `"on_overflow"`; Settings ›
  Layout › `Center focused column`) centers the focused column on focus changes.

## 0.8.1 (upstream 0.3.11)

- Scroll layout: columns are no longer stacked on their own when their windows' minimum widths
  add up to more than the display. That fit is for splits; a strip scrolls instead (MY-138).

## 0.8.0 (upstream 0.3.11)

- Scroll layout: each column keeps its own width, and the display is a window that moves over the
  strip as in niri. A new column takes `scroll_column_width` (default 0.5 of the display);
  `column-width next|prev` (`⌥.` / `⌥,`) cycle the focused column through 1/3, 1/2 and 2/3,
  `column-width full` (`⌥⇧F`) toggles it full width, and `resize grow|shrink|width` on a lone
  window change its column's width. The strip scrolls the least that shows the whole focused
  column; a column partly in view stays past a free display edge while its window's center is
  on the display. Widths live in memory only (MY-136).
- `scroll_visible_columns` is now unset by default (Settings › Layout › `Columns in view` › `Off`);
  set it to 1 through 5 for the old equal columns. Settings › Layout gains `Column width`.
- `⌥⇧F` no longer toggles Fullscreen Layout by default: bind `fullscreen` in Settings › Shortcuts
  or `[shortcuts.bindings]` to keep it. The Setup Tour skips its Fullscreen lessons while
  `fullscreen` is unbound.

## 0.7.1 (upstream 0.3.11)

- Scroll layout: a focus shortcut that scrolls the strip now slides it to its new place, where
  the columns used to jump there. Builds turn on upstream's `motion` feature for this (MY-135).

## 0.7.0 (upstream 0.3.11)

- `[[workspace_settings]] tile_only = ["bundle.id", ...]`: on that workspace only the listed apps'
  new windows tile and every other app's open floating. Settings › Layout › `Per workspace` gains
  `Tile only chosen apps` and `Tiled apps` (MY-134).

## 0.6.2 (upstream 0.3.11)

- Scroll layout: a scroll no longer flickers. Windows coming into view are placed before the
  column leaving view moves away, and a focus shortcut scrolls at once, not a cycle later
  (MY-133).

## 0.6.1 (upstream 0.3.11)

- Scroll layout: moving a window up or down past its column's end stacks it into the neighboring
  column or takes it out of a stack, where it used to turn the whole strip into rows (MY-132).
- Scroll layout: `spaceman ctl debug`, the Window Overlay and the arrangement journal read each
  window's real frame again, not its place on the strip (MY-132).

## 0.6.0 (upstream 0.3.11)

- `layout = "scroll"`: a niri-style strip of side-by-side columns. Each new window opens a column
  beside the focused one, `scroll_visible_columns` (default 2) share the display, and the strip
  scrolls to the focused column. Columns out of view wait behind the focused window, never off
  screen. Settings › Layout offers `Scroll` and `Columns in view`; `[[workspace_settings]]` takes
  it per workspace (MY-132).

## 0.5.0 (upstream 0.3.11)

- Settings › Layout gains `Floating windows`: first float size, largest first float, stay within the
  tile, and per-app sizes (add a running app, pick a preset, remove) (MY-131).
- Settings › Layout gains `Per workspace`: add a workspace, then its own new-window layout and
  single-window width and height, each with `Default` to follow the global value (MY-131).

## 0.4.0 (upstream 0.3.11)

- `[[float_sizes]]` also sizes new resizable windows that a `float`/`pin` rule or
  `float_new_windows` floats, centered on their display. Dialogs, fixed-size windows and
  built-in utilities keep their own size.

## 0.3.0 (upstream 0.3.11)

- `[[workspace_settings]]`: a workspace's own `layout` (`dwindle` / `columns`) and
  `single_window_max_width` / `single_window_max_height`, over `[settings]`.

## 0.2.1 (upstream 0.3.11)

- Builds sign with the self-signed `my-spaceman Dev` identity by default, so Accessibility stays
  granted across reinstalls.

## 0.2.0 (upstream 0.3.11)

- Float sizes: `float_size_percent`, `float_max_size` and `float_clamp_to_tile` set the card
  `Option+Shift+Space` lifts a window into, and `[[float_sizes]]` gives an app its own size.
- A first float no longer shrinks to the tile it leaves, and the card cap rises to 1600 × 1000.

## 0.1.0 (upstream 0.3.11)

- Own identity: `My Spaceman.app`, bundle ID `io.devookim.MySpaceman`, orange `MY` icon.
- Own version alongside upstream's: `spaceman --version` and Settings show both.
- Quits with an alert at launch while upstream Spaceman is running.
- Source builds sign ad hoc or with a local identity (`SPACEMAN_CODESIGN_IDENTITY=-`).
