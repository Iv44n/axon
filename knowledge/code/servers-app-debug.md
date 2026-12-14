---
type: reference
status: current
updated: 2026-12-14
related: [../decisions/core/0050-source-layers-english-no-comments.md]
---
# Module notes: servers, the app, debugging

The SSH servers, the app that ties every layer together, and the design board and demos. What each module's `//!` comment said until the comments left the code (ADR 0050, 2026-12-14). Every comment
as it was, the `///` and `//` ones too: `git show 3fff6ab:src/<file>`. Paths are the ones of that commit.

## `ssh.rs`
SSH servers by alias ([0048](../knowledge/decisions/workspace/0048-ssh-servers-by-alias.md)): the model behind the panel of servers (`hosts.rs`, `Alt+H`), after the reference's `parseSshArgs`, `suggestAlias`, `validateHost`, `genConfig` and `parseConfig`.
The servers live in an OpenSSH file of axon's own, `ssh_config` beside `config.toml`, and `~/.ssh/config` includes it: axon puts one `Include` line at the top of that file the first time it saves a server, and never rewrites anything else in it. So `ssh web` works in every shell and every program, inside axon or not, and Tab completes the aliases wherever the shell's completion reads the `Include`s. When each server was last used, and how often, is state rather than settings: `ssh-used` in the state directory, beside the session.
Pure but for `Book::load`, `Book::save`, `Book::save_used` and `Book::read_ssh_config`: the parsing of a command line, of a config file and of a form are functions of their text, tested here.

## `hosts.rs`
The panel of SSH servers ([0048](../knowledge/decisions/workspace/0048-ssh-servers-by-alias.md)), after the reference's `#hosts` (`.prefs.hosts`): docked beside the grid where the settings go (the two share the place, one at a time), not modal. Four views:
- **List**: a search box and a line of keys that stay where they are while the servers scroll between them; each server with its status dot (green with a glow while a window has a session to it), its alias and `user@address:port`, and how long ago it was used, or "connected"; the selected one and the one under the pointer show two buttons instead: open in a new window, edit. A click or Enter connects (`Effect::Connect`; the app decides where), `Ctrl+Enter` always in a new window. The footer has *More* (a menu: import, export, copy the file) and *+ Server*. The first `Esc` clears the search, the second closes the panel.
- **Edit** (*New server* or the server's alias): a field to paste a long ssh command into, which fills the others and proposes a name (new servers only), alias, address, user and port, key, what to run on arrival, the command it amounts to, and what is wrong (errors once the form was touched, advice always). *Delete* at the left in red, *Duplicate*, *Cancel*, *Save* (off while something is wrong). Enter in any field saves; `Esc` goes back.
- **Import**: what `~/.ssh/config` has (axon reads it; the reference has the user paste it), what it defines and its mistakes by line, and *Import n* for the servers axon has not got.
- **Export**: axon's own file, which `~/.ssh/config` includes, and *Copy*.
Like the settings, the panel is a pure function of its state, the servers (`&[Host]`, the app's `ssh::Book`) and its box, painted into its cleared box when something in it changed; the geometry is computed when asked. It never writes a file: what it asks for comes back to the app as an `Effect`. Coordinates are panel-local unless a function says window pixels.

## `wlapp.rs`
The application on the own window layer: the terminal session, the CPU renderer and `plat.rs`'s `Plat` (the own Wayland client `wl.rs` on Linux, the own Win32 window `win.rs` on Windows), in one blocking wait loop with no windowing or GPU library. It handles the keyboard (layouts by `xkb.rs` and client-side repeat on Linux, the system's on Windows), the pointer (window chrome, selection, wheel) and the clipboard.

## `wlapp/groups_ui.rs`
The app's side of groups, context menus, inline rename and toasts ([0029](../../knowledge/decisions/workspace/0029-group-dialog-menus-rename-toasts.md)): what the screens in `group_dialog.rs` and `ctxmenu.rs` and the rename field in `side.rs` do to the windows. The rules (names, colours, what a close takes out and puts back) are `groups.rs`, pure and tested; this is the part that owns the shells.
A close keeps the closed windows (shells running, hidden) until the toast that offers to undo it is gone: undo puts them back where they were with their groups, and when the time is up the stash is dropped, which ends the shells (`Pane::drop`). Nothing runs on a timer for it but the one wake at the stash's end.

## `wlapp/hosts_ui.rs`
The app's side of the panel of SSH servers ([0048](../../knowledge/decisions/workspace/0048-ssh-servers-by-alias.md)), a child of `wlapp.rs`: opening and closing it (`Alt+H`, the title bar's button, the palette; it takes the settings' place), what its effects do (connect, save, delete with an *Undo*, import, export, copy, its *More* menu), and what the shell's hook says about ssh: a window whose shell runs `ssh web` is in a session to `web` (its label is the alias, its status a cyan dot, the panel says "connected"), and an ssh to an address that is not saved offers to save it.
Connecting does what makes sense (the reference's `connectHere`): a window that has a session to that server already is brought on screen; else the pane with the focus types `ssh <alias>` if it is at an empty prompt; else a new window in the group *Servers* runs it.

## `wlapp/keep.rs`
The session between runs, the app's side (`restore.rs` is the file): the snapshot of the windows and groups as they are, when it is written, and how it is put back at startup. A session of windows, each in the folder its shell was in, with its name and group; what a shell was running is not kept.
Nothing here is on the paint path: a change schedules a write (`note_session`), the loop wakes for it once (the one timer that exists only while a change is waiting, so idle stays at 0 % CPU), and the write is a few hundred bytes.

## `wlapp/selftest.rs`
`AXON_SELFTEST=<folder>` (ADR 0039): the app tests itself, for CI, where nobody is there to look. It runs the real window and shell: types a command through the same path a key takes, waits for what the shell prints, moves to another directory, puts text on the clipboard and reads it back, maximizes and restores the window, on Windows drags it by a corner and by its title bar with the system's own mouse, lets it idle and counts the CPU it uses and the memory it holds, then writes `selftest.txt` (what happened, and `RESULT: ok` or `RESULT: FAILED`) and `frame.argb` (the window's pixels: the width and the height as two little-endian `u32`, then each pixel's `u32`) into the folder and exits with 0 or 1. Nothing here runs unless the variable is set.

## `wlapp/windows_overview.rs`
The app's side of the overview of windows (`overview.rs`, [0028](../../knowledge/decisions/workspace/0028-overview.md)): open it (`Alt+O`), bring the cards up to date from the windows every frame while it is open, run what it asks for (`Cmd`), and give it the terminal's text and the grid's font at draw time (`AppGrid`, an `overlay::Grid`). A child of `wlapp.rs` so that it sees `App`, `Win` and `Pane` without making them public.

## `design.rs`
Frames for the design board (`design/board.html`, `scripts/design.sh`).
Renders the real window, through `view.rs`, `soft.rs` and `chrome.rs`, in a fixed set of scenes and writes each one as a PNG with alpha, so the board can put it over any backdrop and show exactly what the compositor would. Also writes `frames.js`: the scene list and the design tokens (sizes, palette) read from the code, so the board never restates a number by hand.
`frames` is test-only and `#[ignore]`d: it writes files into the tree. The PNG encoder is a small own one (per-row filter, then deflate with fixed Huffman codes and run matches), enough for UI pictures. The same scenes drive `incremental_repaint_matches_a_full_one`, which runs always.

## `design/group_scenes.rs`
The design board's frames of the window list's screens ([0029](../../knowledge/decisions/workspace/0029-group-dialog-menus-rename-toasts.md)): the group dialog (new, with its error lines, with the windows ticked, the development template, edit mode, in Spanish), the context menus of a window, a group and the empty list, a window's name being edited in its row or tab, and the toasts of a close and of a group made. Each is painted over the real window and panel by the same `Stack` the app uses; the menus and dialogs are the real ones with made-up windows. `design::frames` writes them next to the others.

## `design/overlay_scenes.rs`
The overlay kit's frames for the design board: each primitive in each state it has (a field empty, typed, with a selection; a list unfiltered, filtered with its matches lit, scrolled, with nothing found; a menu; a toast; a dialog), in English and Spanish, painted over the real window by the same `Stack` the app uses. `design::frames` writes them next to the window's own scenes.

## `design/overview_scenes.rs`
The overview of windows on the design board: the same window the other scenes use, its panel of windows beside the workspace, and the overview painted over the workspace by the same `Stack` the app uses, with the terminals' text made up (`Fake` is the board's `overlay::Grid`). English and Spanish, the panel hidden, the settings docked, a filter typed, the pointer over a card, the keyboard on another, the end of the list.

## `overlay_demo.rs`
The kit's own screens: a dialog with a field (`AXON_DEMO_OVERLAY=modal`), the three looks of a field (`field`), a palette-shaped picker (`list`), a context menu (`menu`) and a toast (`toast`). They exist to see and try each primitive in the real window and on the design board, and they are the usage example for new screens: the palette is the `Picker` with real entries (`commands::build`, ADR 0027), the group dialog is a `Dialog` with more rows (`group_dialog.rs`, ADR 0029), a window's menu is a `Menu` with its commands (`ctxmenu.rs`).

## Longer `//` comments
- `wlapp.rs`, a window's title: Shells set the title at their prompt, with the directory in it: a moment to look where they are. (A program may set its title many times a second: the session is noted only when the folder changed.) A program's own status mark before its title goes (`status_mark`), and what it says is kept: Claude Code's says whether it works or waits for the user. It turns about once a second while it works; only a change of the title or of the state is painted again.
