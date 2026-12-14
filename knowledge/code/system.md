---
type: reference
status: current
updated: 2026-12-14
related: [../decisions/core/0052-source-layers-english-no-comments.md]
---
# Module notes: system, base types, settings, platform

The layers without a screen of their own: `os`, the base types, the settings file, the window layers, the X11 fallback and the command line. What each module's `//!` comment said until the comments left the code (ADR 0052, 2026-12-14). Every comment
as it was, the `///` and `//` ones too: `git show 3fff6ab:src/<file>`. Paths are the ones of that commit.

## `os/tz.rs`
The local time's offset from UTC, read from the time zone database the way the C library reads it: `TZ`, else `/etc/localtime`; a zone file is TZif (RFC 8536), a rule is POSIX (`CET-1CEST,M3.5.0,M10.5.0/3`). Our own, so the clock chip needs no call into C (`localtime_r`) and no `unsafe`.
Nothing is kept: the file is read again each time the clock is asked, on the context thread, so a zone changed while axon runs is seen at the next minute.

## `cell.rs`
The cell format every renderer reads, and the tile contract between the grid and the glyphs.

## `agent.rs`
The AI agents that run in a terminal (Claude Code, Codex, Antigravity): a window that runs one is not busy the way a build is. `claude` starts and does not end until the user quits it, so for the shell's hook it is a command that runs for hours, and a spinner that turns that long says nothing (and keeps a timer going). The window says which agent it is instead, with its mark, and nothing turns. Whether the agent works or waits for the user is in its title: Claude Code puts a mark before it (`State::of_title`), and the mark of the window says it (ADR 0046).
Pure: the name of the command in, the agent out; a title in, its state out. The marks are drawn by `icons::agent`; the state that holds the name is `history::History::command`, the one that holds the title the pane's.

## `i18n.rs`
The interface in English and Spanish: every string the screens draw lives here, once per language, in one list, so a string cannot exist in one language and be missing in the other (the macro builds both tables from the same lines, and a test checks them).
The language in use is one process-wide byte, set from the settings (`set`); `tr` is a table lookup with no allocation. `[ui] language` is `auto` (from `LC_ALL`, `LC_MESSAGES` or `LANG`), `en` or `es`. The config file, the command line and the shell hooks stay in English: they are for tools and for people who read documentation; this is what the window says.

## `palette.rs`
Palette of the `terminal.html` reference (ADR 0021) and ANSI -> RGB colour resolution.

## `panes.rs`
Split panes of a window: pure layout, after the reference's `Tab` (`terminal (2).html`, CSS `.panes`).
A window with one pane has no frame at all: the pane is the whole workspace, as before panes existed. With more, they sit in a grid with a 6 px gap and 6 px of padding around: `Cols` is one row of `n` columns, `Rows` one column of `n` rows, `Grid` has rows of `ceil(sqrt(n))` columns and the last row's panes share its whole width. Once the user splits or resizes, `Tracks` holds a tree of containers whose leaves are the panes (nodes in preorder, 4 bytes each, at most 32 panes; ADR 0050): each gap moves only its own container's children, and `rect` lays the tree out on every call, nothing cached. A tree holds only for the count it was made for; another count is the default layout again (`Tracks::EVEN`), so nothing that adds or removes a window has to know about it. The session keeps it as `tree=` (`Tracks::write`/`read`); the `cols=`/`rows=` of ADR 0045 read as the default.
Coordinates are window pixels. No dependencies.

## `config.rs`
The user's settings: `$XDG_CONFIG_HOME/axon/config.toml` (or `~/.config/axon/config.toml`), a small subset of TOML read by our own parser: `[section]` headers, `key = value` lines, `#` comments, strings in double quotes, numbers and `true` / `false`. Nothing in it is required; a mistake is reported with its line number and skipped, never fatal. The environment variables (`AXON_FONT`, `AXON_FONT_SIZE`, `AXON_OPACITY`) still win over the file.

## `plat.rs`
What the window layer under the app says and is told, the same on every platform. On Linux that layer is the own Wayland client (`wl.rs`, keys by `xkb.rs`); on Windows the own Win32 window (`win.rs`, ADR 0039). `wlapp.rs` is written against these types and the few methods both layers have in common.
The shapes of the pointer are `wp_cursor_shape_device_v1`'s numbers: Wayland takes them as they are, Windows maps them to its own cursors.

## `wl.rs`
Own Wayland client ([0011](../knowledge/decisions/core/0011-software-render-wl-shm.md)): the wire protocol over the compositor's unix socket, and one window, an `xdg_toplevel` whose pixels are a `wl_shm` buffer.
Objects are indices into a flat table (`kinds`), not boxed trait objects or a hash map; an event is a `match` on `(kind, opcode)`. Messages are built straight into one reused byte buffer. Only the interfaces the window needs exist; the opcodes below come from the protocol XML. Input is here too: pointer (buttons, motion, wheel), keyboard (raw keys, the keymap text goes to `xkb.rs`) and the text clipboard through `wl_data_device`.

## `win.rs`
Own Win32 window (ADR 0039): the Windows counterpart of `wl.rs`. One top-level window without a frame whose pixels are a CPU-drawn ARGB buffer (`UpdateLayeredWindow`, per-pixel alpha, so the glass, the rounded corners and the shadow the renderer paints are the window), and the same few methods `wlapp.rs` calls on the Wayland client.
The window is the whole buffer, shadow margin included, as on Wayland. Moving, resizing and maximizing are done here, not by the system's frame (there is none): a drag is a few `SetWindowPos` calls driven by the mouse messages, so the app is redrawn at every size on the way, in its own loop. Keys are translated here with the system's layout (`ToUnicodeEx`: dead keys, AltGr) into the `Key` the app already understands; nothing is linked beyond `windows-sys`' declarations.
Messages are pumped by `read_events` and the window procedure turns them into `Event`s in a queue; no reference to the state lives across a call into the system, because the window procedure runs inside many of them.
Every call into Win32 is `unsafe`: this module is allowed it (ADR 0049), the rest of the crate is not.

## `xkb.rs`
Keyboard layouts: `libxkbcommon`, loaded at run time with `dlopen`.
The compositor sends the layout as xkb keymap text; turning (key, modifiers) into a keysym and text, with dead keys and compose sequences, is what this library does. Nothing is linked: if `libxkbcommon.so.0` is missing the window still opens, it just cannot type. The plan is an own parser of the keymap text (`knowledge/plan/software-renderer.md`, stage C); until then this is the one place that knows the C API, behind a handful of plain functions.
Every call into the library is `unsafe`: this module is allowed it (ADR 0049), and the own parser takes it away.

## `fallback.rs`
The `winit` + `wgpu` path: one window, one shell, no windows or groups. The X11 fallback (the own Wayland client, `wlapp.rs`, has the whole interface), kept until X11 has an own client (ADR 0011).

## `gpu.rs`
wgpu renderer: glyph atlas + one instance per cell + procedural background.

## `cli.rs`
The command line: `axon --help`, `--version`, `config`, `shell-init` and `upgrade`. Anything else opens the window.

## `update.rs`, `cli/upgrade.rs`
`axon upgrade` (ADR 0047): puts the latest release where this axon is installed. It asks GitHub which release is the latest and, when that is newer than this one, runs the installer the website serves (`install.sh` on Linux, `install.ps1` on Windows: `scripts/get.sh`, `scripts/get.ps1`) for the prefix this binary sits in. Downloading, checking and installing are that installer's, so the command is the README's one-liner without the typing; nothing of it is in the binary but this.
`AXON_SITE` replaces the website (where the installer comes from) and `AXON_RELEASES`, which the installer reads, replaces the releases: a mirror, or `file://` folders for a test.
The release machinery is `update.rs`, a feature below `app`, so the window can use it: `spawn_checker` (ADR 0051, `[update] auto`) is a thread that waits 30 s after start, then every 6 h asks for the latest tag and, where a file can be made beside the binary, runs the same installer with no output; a release it cannot install (a system prefix) is only told. It tells each release once, through a `Found` the loop turns into a toast. `AXON_RELEASES` or a debugging aid keeps it off. `cli/upgrade.rs` is the command and its messages.

## `main.rs`
axon — minimalist terminal.
