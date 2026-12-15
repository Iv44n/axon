---
name: axon-extend
description: Step-by-step recipes for extending axon - new keyboard shortcut, config option, chip, color theme, escape sequence/mouse support, terminal event, new platform. Use it when the user asks for a new feature.
---

# Extension recipes

Before any change: read `axon-architecture` (the layers, where a new thing goes, the checks) and, if it touches
rendering, `axon-renderer`. The code carries no comments: the why of a choice goes to `knowledge/` (an ADR, or a leaf
of `knowledge/code/`).

## New app keyboard shortcut
1. App shortcuts (not sent to the shell) are taken in `App::handle_key` in `app/keys.rs` (keysyms from
   `platform/xkb.rs`, or `platform/win32.rs` on Windows), **before** `input::encode_key`; the `winit` fallback has
   its own copy in `x11/app.rs` (`KeyboardInput`) until stage E. Use `Ctrl+Shift+…` or `Alt+…` to avoid clashing
   with terminal apps.
2. Implement the action as an `App` method in the `app/` child it belongs to (`copy`, `paste`, `zoom`, …), not inline.
3. If a redraw is needed: `self.dirty = true` (the loop draws on the next frame callback).
4. Document the shortcut in `CLAUDE.md` or the README.
5. A shortcut that does something the command palette could list also gets an entry in `commands/catalog.rs`
   (`build`, with the shortcut text, a `Cmd` variant and its arm in `App::run_cmd` in `app/overlays.rs` that calls the
   same method as step 2; [0027](../../../knowledge/decisions/workspace/0027-command-palette.md)).

## New key/sequence sent to the PTY
Add it in `term/input.rs` (`encode_key`, a pure function of a resolved xkb key). Cover modifiers with the parameter
`mods = 1+shift+2·alt+4·ctrl`. Add a unit test with the expected sequence. The fallback's encoder is `x11/input.rs`.

## Config option
1. `config.rs` is the file (`~/.config/axon/config.toml`, own parser,
   [0016](../../../knowledge/decisions/interface/0016-config-file-font-settings.md)). Add the field to `Config` /
   `FontCfg`, its range constant, a line in `apply`, a test, and a commented line in `assets/config.example` and the
   README.
2. Never read config on the hot path: it loads at startup and on `Ctrl+Shift+R` (`App::reload` in
   `app/settings_ui.rs`); a setting that changes the glyph bitmaps goes through `Fonts` (`set_px` / `raster`), so
   tiles are rebuilt and the renderers stay unchanged.
3. The environment variables win over the file (`env_overrides`). A debugging aid (`AXON_*` that opens a screen or
   a state) goes in `config/aids.rs` (`Aids`, `NAMES`) and the README's table.
4. A setting the user should change also gets a row in the settings panel
   ([0026](../../../knowledge/decisions/workspace/0026-docked-settings-panel.md)): a `Row` variant in `FONT_ROWS`,
   `INPUT_ROWS` or `WINDOWS_ROWS` (`settings/rows.rs`), its `kind()` (picker, slider, switch, radios, chips), `label`,
   and for a slider `range`, `limits`, `Draft::get` / `store` / `text`; radios also `options`, `choose`, `chosen`;
   switches `flip` and their arm in `draw_body` (`settings/draw.rs`); and a line in `changes()` (`settings.rs`) with
   its file key. The panel applies each change at once and the app writes it (`app/settings_ui.rs`: `apply`,
   `flush_save`), so the setting needs its effect in `App::apply`. `settings/tests.rs` needs the new row.
5. `axon config` writes `assets/config.example` as is (a test parses it with every line uncommented): keep it in
   step, and add the key to `describe` (`config show`).

## New chip for the prompt chips
1. `config::Chip`: add the variant to the enum, `COUNT`, `ALL` and the `name` list (the file's word for it).
   `Chip::ALL` order is the default order and the settings panel's grid order (2 per row).
2. `chips/context.rs`: fill `Context.text[Chip::X as usize]` in `gather` from a pure function (tested) that reads a
   file or `/proc` (through `os`); empty means "nothing to show". Anything slow (a process, a network) stays on the
   thread `gather` already runs on; what only the shell knows goes through the hooks in `term/shell.rs`
   (`axon shell-init`) and `parse_report`.
3. A colour in `chips/bar.rs` (`colors`) and an icon arm in `render/icons.rs` (`chip`: 14 px, outline only); the
   icons' test covers it.
4. `assets/config.example`, the README chip table, and a scene on the design board (`sample_context` in
   `src/debug/design.rs`).

## Color theme
Edit only `base/palette.rs` (`FG`, `BG`, `DIM`, `ACCENT`, the hues, `CURSOR`, `SELECTION_BG`, the `ANSI` table; the
chips' colours read them) and, for the fallback, the gradient and border in `fs_bg` (`x11/shader.wgsl`). Follow
`axon-design-language`. Check the contrast of `ANSI[0]`/`ANSI[8]` on `BG`.

## Mouse support for applications (vim, tmux)
Done for the `wl` backend: `term/mouse.rs` is the pure encoder (`encode(mode, Event, Mods, col, row)`: modes
1000/1002/1003, SGR 1006, UTF-8 1005, classic), tested without a window. `app/pointer.rs` calls it from
`report_button`, `on_pointer_move` (only when the cell changes) and `on_scroll`, and starts no selection while a
program has the mouse (Shift gives it back). To add an event, extend `mouse::Event` and its test.

## New event from the terminal (bell, notification, etc.)
`Proxy::send_event` (`app.rs`) runs on the PTY thread: it only queues the event and wakes the loop. Add the arm in
`App::term_events` (`app.rs`), on the UI thread. The fallback's arm is `Ev::Term` in `x11/app.rs`. The event's type
comes from `term` (`crate::term::Event`), never from `alacritty_terminal` directly.

## New platform
- Windows is done ([0039](../../../knowledge/decisions/core/0039-windows-port.md)): `platform/win32.rs` is the window
  layer, `platform.rs` the seam, `os/windows.rs` the system queries. macOS: the same: a window layer that gives `app`
  the `Plat` methods, a `Wake`, the keys as `platform::Key` (X11 keysyms for the special ones), and what `os` answers
  (folders in `os/paths.rs`, the shell in `os/shell.rs`, fonts in `os/fonts.rs`, locale and time); `alacritty_terminal::tty`
  already abstracts the PTY. A `#[cfg]` outside `os`, `platform` and `main.rs` fails `debug/layers.rs`.
- Check `cargo check --target <triple>` first; a platform you cannot run needs a CI job that runs `AXON_SELFTEST`
  (`.github/workflows/windows.yml`). The crate denies `unsafe`
  ([0049](../../../knowledge/decisions/core/0049-no-unsafe-code.md)): the new window layer's system calls get
  `#![allow(unsafe_code)]` in that one module, as `platform/win32.rs` has, with the case made in an ADR.
- Change `PresentMode`/alpha only with evidence.

## A new text in the interface
Add one line to `strings!` in `src/base/i18n.rs` with both languages and draw it with `tr(Str::Name)`; never a
literal in a panel, `render/soft.rs` or `chips/bar.rs`. Check the Spanish length against its box on the design board
(`*-es` scenes). Config keys, CLI output and hooks are not translated (ADR 0022).

## Definition of done for any change
- [ ] `cargo build --release` with no warnings; `cargo clippy --release --all-targets -- -D warnings` clean on Linux
      and, for anything `cfg(windows)`, `--target x86_64-pc-windows-msvc`.
- [ ] `cargo test --release` green: it includes the layer, scaffolding, `#[cfg]` and no-comment checks (`src/debug/`).
- [ ] Tested in the real window (keyboard, resize, HiDPI scaling if applicable); the design board for a visual change.
- [ ] Idle still at 0% CPU.
- [ ] Skills/`CLAUDE.md` updated if a rule or module changed; `knowledge/` updated if a task, decision or measurement
      changed.
