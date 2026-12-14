---
type: reference
status: current
updated: 2026-12-14
related: [../decisions/core/0052-source-layers-english-no-comments.md, ../plan/source-layout.md]
---
# Where the old files went

ADRs, plans and logs written before 2026-12-14 name the flat `src/` of then; they stay as written (decisions are not
rewritten). The same file now, by layer (ADR 0052). Unlisted: `main.rs`, `config.rs`, `settings.rs` and `cli.rs`
did not move. Module paths follow the files: `wlapp::` is `app::`, `side::` is `window_list::`, `plat::` is
`platform::`, `commands::` is `commands::catalog::`, `hosts::` is `hosts::panel::`. Pieces that moved between
files in the first step (2026-12-14): the command line from `config.rs` to `cli.rs`; the shell hooks from
`context.rs` to `term/shell.rs`; paths, process queries, locale, local time and the scope probe to `os/`; `Rect`,
`inside`, `ease`, `mix`, the resize edges and the margins to `base/geom.rs`; `Backend` and `Fold` from `view.rs` to
`base/cell.rs`; the chip icons from `bar.rs` to `render/icons.rs`; `group_color` to `base/palette.rs`; `GroupItem`
to `workspace/groups.rs`; the dock width to `render/soft.rs` (`Dock::PANEL_W`). In the last step: `session::shell_path` to
`os::shell::path`, the `winit` key encoder to `x11/input.rs`, the settings panel's `Ink` (a note word's kind) is `Mark`.

| Layer | Before | Now |
|---|---|---|
| os | `tz.rs` | `os/tz.rs` |
| base | `geom.rs` | `base/geom.rs` |
| base | `cell.rs` | `base/cell.rs` |
| base | `rgb.rs` | `base/rgb.rs` |
| base | `palette.rs` | `base/palette.rs` |
| base | `panes.rs` | `base/panes.rs` |
| base | `i18n.rs` | `base/i18n.rs` |
| base | `agent.rs` | `base/agent.rs` |
| platform | `plat.rs` | `platform.rs` |
| platform | `wl.rs` | `platform/wayland.rs` |
| platform | `win.rs` | `platform/win32.rs` |
| platform | `xkb.rs` | `platform/xkb.rs` |
| term | `session.rs` | `term/session.rs` |
| term | `shell.rs` | `term/shell.rs` |
| term | `view.rs` | `term/view.rs` |
| term | `color.rs` | `term/color.rs` |
| term | `input.rs` | `term/input.rs` |
| term | `mouse.rs` | `term/mouse.rs` |
| term | `caret.rs` | `term/caret.rs` |
| render | `soft.rs` | `render/soft.rs` |
| render | `chrome.rs` | `render/chrome.rs` |
| render | `font.rs` | `render/font.rs` |
| render | `cmap.rs` | `render/cmap.rs` |
| render | `paint.rs` | `render/paint.rs` |
| render | `icons.rs` | `render/icons.rs` |
| ui | `overlay.rs` | `ui/overlay.rs` |
| ui | `field.rs` | `ui/field.rs` |
| ui | `list.rs` | `ui/list.rs` |
| ui | `menu.rs` | `ui/menu.rs` |
| ui | `toast.rs` | `ui/toast.rs` |
| chips | `bar.rs` | `chips/bar.rs` |
| chips | `context.rs` | `chips/context.rs` |
| chips | `history.rs` | `chips/history.rs` |
| workspace | `side.rs` | `workspace/window_list.rs` |
| workspace | `groups.rs` | `workspace/groups.rs` |
| workspace | `group_dialog.rs` | `workspace/group_dialog.rs` |
| workspace | `dnd.rs` | `workspace/dnd.rs` |
| workspace | `ctxmenu.rs` | `workspace/ctxmenu.rs` |
| workspace | `overview.rs` | `workspace/overview.rs` |
| workspace | `restore.rs` | `workspace/restore.rs` |
| commands | `commands.rs` | `commands/catalog.rs` |
| commands | `picker.rs` | `commands/picker.rs` |
| hosts | `hosts.rs` | `hosts/panel.rs` |
| hosts | `ssh.rs` | `hosts/ssh.rs` |
| app | `wlapp.rs` | `app.rs` |
| app | `wlapp/*.rs` | `app/*.rs` |
| x11 | `fallback.rs` | `x11/app.rs` |
| x11 | `gpu.rs` | `x11/gpu.rs` |
| x11 | `shader.wgsl` | `x11/shader.wgsl` |
| cli | `upgrade.rs` | `cli/upgrade.rs` (the command) |
| update | `upgrade.rs` | `update.rs` (the releases, the background check of v0.5.0) |
| debug | `design.rs` | `debug/design.rs` |
| debug | `design/*.rs` | `debug/design/*.rs` |
| debug | `overlay_demo.rs` | `debug/overlay_demo.rs` |
