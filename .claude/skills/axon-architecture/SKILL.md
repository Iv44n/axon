---
name: axon-architecture
description: axon's architecture (terminal in Rust) - the layer folders of src/, what each module does, data flow, the import rules and the checks that hold them. Use it before adding modules, moving code or deciding where a new feature lives.
---

# axon architecture

## Layers ([0052](../../../knowledge/decisions/core/0052-source-layers-english-no-comments.md))

`src/` is one crate grouped by layer. A layer imports only the layers below it; `debug/layers.rs` fails the tests
when one does not.

| Rank | Layer | What it is |
|---|---|---|
| 0 | `os/` | the system without a window: folders, files, the shell, processes, locale, time, the systemd scope, the Win32 queries |
| 1 | `base/` | pure types every layer shares: geometry, cells, colours, palette, split layouts, agents, strings |
| 2 | `config.rs` + `config/` | `config.toml` (own parser), env overrides, the debugging aids (`Aids`) |
| 3 | `platform.rs` + `platform/` | the window and the keyboard: `Event`, `Key`, `Mods`, `Plat` = `wayland::Wl` or `win32::Win`, `xkb` |
| 4 | `term/` and `render/` | the terminal (alacritty, the PTY, grid to cells, keys to bytes) and the CPU renderer; siblings that never import each other: their contract (`Cell`, `Glyphs`, `Backend`, `Fold`) is in `base::cell` |
| 5 | `ui/` | the overlay kit: overlays, fields, lists, menus, toasts |
| 6 | `chips/`, `workspace/`, `commands/`, `settings.rs` + `settings/`, `hosts/`, `update.rs` | the features |
| 7 | `app.rs` + `app/`, `x11/` | the app on `Plat`, and the `winit` + `wgpu` fallback (Linux, X11), a second app until stage E |
| 8 | `cli.rs` + `cli/` | the command line |
| 9 | `main.rs` | entry: `cli::command`, then `app::run` or `x11::app::run` |
| 10 | `debug/` | the design board, the overlay demos, the source checks; only `app` calls it, for the debugging aids |

Rules (each one a test in `debug/`):
1. Imports point down. A feature may use another feature's pure model, never its panel or overlay: today
   `chips::history` uses `hosts::ssh` and `commands::catalog` uses `workspace::groups`.
2. Each scaffolding crate is named in one layer: `alacritty_terminal` only in `term` (`term.rs` re-exports what the
   others use), `fontdue` only in `render`, `winit` and `wgpu` only in `x11`.
3. A `#[cfg]` that asks the system lives in `os`; the window and keyboard in `platform`; the choice of app in
   `main.rs`. Elsewhere only the files `SYSTEM_EXCEPTIONS` names (`app`'s xkb state on Linux, the self-test's Win32
   drags, `update`'s installers, alacritty's PTY in `term`).
4. No comments in the code but `// SAFETY:` over an `unsafe` block (`debug/no_comments.rs`); the why goes to
   `knowledge/`. No `unsafe` but in `platform/xkb.rs`, `platform/win32.rs`, `os/windows.rs` and `wayland.rs`'s `shm`
   ([0049](../../../knowledge/decisions/core/0049-no-unsafe-code.md)).
5. Clippy at zero (`-D warnings` on CI); no `unwrap` outside tests; no function over seven arguments: group them in a
   struct with what the frame needs (`window_list::Scene`, `bar::Frame`, `overlay::Ink`, `soft::Pen`).

A folder is `name.rs` + `name/`. A layer's root file holds only `mod` lines and `pub use`; a module with children of
its own (`platform`, `app`, `cli`, and the large modules below) keeps its code beside them, and each child starts with
`use super::*;`. Tests of a split module are its `tests.rs` child.

## Data flow (one direction)

```
wl_keyboard/wl_pointer ─► platform/wayland.rs ─► platform/xkb.rs ─► term/input.rs ─► bytes ─► PTY (alacritty thread)
                                                                     │ reads output
                                                     Term<Proxy> (FairMutex) ◄┘  parses VT, updates grid
                                                          │ Event::Wakeup (coalesced by AtomicBool, eventfd)
                                                          ▼
poll wakes app ─► View::build ─► render/soft.rs rows ─► wl_shm buffer ─► platform/wayland.rs present (frame callback paces)
```
(The `winit` fallback: `winit` events ─► `x11::input::encode` ─► PTY; `user_event` ─► `State::build` ─► `Gpu::render`.)

- The PTY thread belongs to `alacritty_terminal::EventLoop`; the UI thread only locks the `FairMutex`
  during `build()` (walking the visible cells) and `resize/selection`.
- Overlays ([0025](../../../knowledge/decisions/workspace/0025-overlay-kit.md)): in `app` every key, pointer move,
  button and wheel event goes to `overlay::Stack` first; only what it does not take continues to the docked panel
  (settings or servers, [0026](../../../knowledge/decisions/workspace/0026-docked-settings-panel.md); not modal, so an
  overlay opens over it), `term/input.rs` and the selection. An overlay is a pure function of its state and the
  window size, painted over a complete grid.
- One direction: UI -> session (bytes, resize); session -> UI (`Ev` events). Never cross calls from the PTY thread
  into the UI except `Proxy::send_event`.
- Renderers (`render/soft.rs`, `x11/gpu.rs`) and `platform/wayland.rs` never see `Term`: they receive rows of
  `Cell { tile|flags, fg, bg }` through `cell::Backend`; the position is the index.

## Modules

### os
| Module | Responsibility |
|---|---|
| `os/paths.rs` | home, config (`CONFIG_FALLBACK` names its variable), state and runtime folders; `same_name` (case on Windows) |
| `os/fs.rs` | files and folders only the user reads (`private`, `private_dirs`), the default text `EDITOR` |
| `os/shell.rs` | the shell a window runs (`path`: `SHELL`; on Windows `AXON_SHELL`, pwsh, PowerShell, `COMSPEC`) |
| `os/proc.rs` | a process's folder, life and terminal (`terminal_of`), user and host names, this process's CPU and memory |
| `os/locale.rs`, `os/time.rs`, `os/tz.rs` | the language; local hour and minute (`tz`, the own zone reader, Linux) |
| `os/fonts.rs` | where fonts are |
| `os/scope.rs` | the systemd scope probe and `systemd-run`'s arguments ([0038](../../../knowledge/decisions/workspace/0038-a-scope-per-window.md)) |
| `os/windows.rs` | the Win32 queries; `unsafe` allowed |

### base
| Module | Responsibility |
|---|---|
| `base/geom.rs` | `Rect` (x, y, w, h), `inside`/`point_in`, `ease` (the fades' smoothstep), `mix`/`mix3`, the `EDGE_*` resize bits, the shadow's `margins` |
| `base/cell.rs` | `Cell`, `F_*` flags, `T_*` special tiles, `pack`; the grid-to-renderer contract: `Glyphs`, `Backend`, `Fold` (a pane's lines on its rows, [0037](../../../knowledge/decisions/interface/0037-the-prompt-docked-at-the-bottom.md)) |
| `base/rgb.rs` | axon's own `Rgb`, so no renderer or panel names `vte` |
| `base/palette.rs` | the `terminal.html` tokens (text, `DIM`, amber `ACCENT`, six hues), the ANSI table, `unit()`, `group_color` |
| `base/panes.rs` | the split layouts, pure: `Kind`, `rect`, `at`, `Tracks`, a tree of containers whose leaves are the panes, each boundary resized on its own, with `edge_at`/`drag`/`grow`/`even_edge`, written as `tree=` ([0050](../../../knowledge/decisions/workspace/0050-a-split-is-a-tree.md), after [0045](../../../knowledge/decisions/workspace/0045-a-split-can-be-resized.md)), `after_split`/`after_remove`, `fit_kind`, `cycle`, `fits`; the panes are a group's windows ([0034](../../../knowledge/decisions/workspace/0034-a-group-is-the-split.md)) |
| `base/agent.rs` | the AI agents a terminal runs (`Agent::of`) and what they do by their title's mark (`State::of_title`; [0044](../../../knowledge/decisions/workspace/0044-an-agent-has-its-mark-not-a-spinner.md), [0046](../../../knowledge/decisions/workspace/0046-the-agents-own-marks.md)) |
| `base/i18n.rs` | every string the window draws in English and Spanish (`strings!`), `tr`, `Lang` |

### config, platform
| Module | Responsibility |
|---|---|
| `config.rs` | `config.toml`, own parser, `FontCfg`, `InputCfg`, `WindowsCfg`, env overrides (`AXON_FONT`, `AXON_FONT_SIZE`, `AXON_OPACITY`); read at start and on reload |
| `config/aids.rs` | the debugging aids (`AXON_WINDOWS` ... `AXON_SELFTEST`) read once into `Aids` |
| `platform.rs` | the seam ([0039](../../../knowledge/decisions/core/0039-windows-port.md)): `Event`, `Key`, `Mods`, cursor shapes, `Wake`, `Plat`; `app` sees only these |
| `platform/wayland.rs` | own Wayland client: wire protocol, `xdg_toplevel`, `wl_shm` buffers, frame callbacks, pointer and keyboard, cursor shape, clipboard |
| `platform/win32.rs` | own Win32 window: layered per-pixel alpha, own move/resize/maximize, `ToUnicodeEx` keys, clipboard, `MsgWaitForMultipleObjectsEx` loop |
| `platform/xkb.rs` | keyboard layouts: `libxkbcommon` through `dlopen`, keymap text to keysym and text, compose |

### term
| Module | Responsibility |
|---|---|
| `term.rs` | re-exports what the other layers use of `alacritty_terminal` (`Term`, `Point`, `Selection`, ...) |
| `term/session.rs` | `Term` + PTY thread (`spawn`, `resize`), `grid_size`; the shell in its own systemd scope |
| `term/shell.rs` | what axon and a shell say to each other: the hooks (bash, zsh, fish, PowerShell; `axon shell-init`), `env_vars`, the report, flag and `.tty` files (a shell on another terminal leaves the hook off) and the report's format |
| `term/view.rs` | grid to cells: `View::build`, damage, cursor and selection rows; `fold` lays the lines on the rows (the prompt docked at the bottom) |
| `term/color.rs` | the terminal's colours in axon's: `resolve`, `by_index` (OSC 4/10/11), `from_vte`/`to_vte` |
| `term/input.rs` | `encode_key` (an xkb key to xterm bytes), `arrow`, `sym`; pure |
| `term/mouse.rs` | mouse reports for programs (xterm 1000/1002/1003; SGR, UTF-8, classic); pure |
| `term/caret.rs` | a click on the line being typed: `steps` and `keys` ([0043](../../../knowledge/decisions/interface/0043-a-click-moves-the-shells-cursor.md)) |

### render
| Module | Responsibility |
|---|---|
| `render/soft.rs` + `soft/` | the CPU renderer into an `Argb8888` framebuffer: grid, title, status bar, `Pen` and `Target`; `slot` (one `Slot` per pane: layout, border, ring, dim, cross, `restore` under a toast), `dock` (the docked panels' box), `text` (`paint_text` in the grid font, `ui_text`/`ui_cut_text` in the UI font), `pixel` (blending) |
| `render/chrome.rs` | the window frame: glass, rounded corners, hairlines, buttons, shadow per pixel, `hit` testing, `Ui` state |
| `render/font.rs` | `Fonts` (fallbacks, rasterizing), `GlyphTable`, special tiles; `UiFont::shared`, the proportional font read through `cmap::narrow` ([0036](../../../knowledge/decisions/interface/0036-the-reference-cleaner.md)) |
| `render/cmap.rs` | a font with its character map narrowed to what an interface draws: own reader of `cmap` formats 4 and 12 |
| `render/paint.rs` | antialiased shapes (`Paint`: put, shape, rrect, outline, disc, ring, chevron) |
| `render/icons.rs` | the outline icons on the reference's 16-unit grid, the chips' icons, the agents' marks |

### ui
| Module | Responsibility |
|---|---|
| `ui/overlay.rs` + `overlay/` | the overlay kit ([0025](../../../knowledge/decisions/workspace/0025-overlay-kit.md)): the `Overlay` trait and `Out`; `stack` (`Stack`: the top overlay gets keys, pointer and wheel; `with`, `extent`, `Grid`), `modal` (scrim, glass card, fade), `text` (`Text`, `Ink`), `controls` (key caps, buttons, `Fade`) |
| `ui/field.rs` | a line being edited: pure state machine over `platform::Key`, its three looks |
| `ui/list.rs` | the filtered, scrolling list (the palette's ranking, matched positions, keys, wheel, hover) and its painting |
| `ui/menu.rs` | the context menu, an `Overlay` |
| `ui/toast.rs` | a toast: a pure function of the moment; `deadline` is the loop's only timer for it |

### features
| Module | Responsibility |
|---|---|
| `chips/bar.rs` | the prompt chips: pure `layout`, painting in the grid's font, `Chips::frame` (grid plus chips on the reserved prompt line) |
| `chips/context.rs` | what the chips say (`gather` on a thread) and the pure formatters |
| `chips/history.rs` | the chips' memory: the hook's title escapes, a ring of records, what runs now (`remote` for ssh) |
| `workspace/window_list.rs` + `window_list/` | the list of windows in the panel or as tabs ([0023](../../../knowledge/decisions/workspace/0023-windows-and-side-panel.md), [0030](../../../knowledge/decisions/workspace/0030-drag-groups-status.md)): `items` (`Items`, the flat text pool filled before each paint), `layout` (`Layout::Side`/`Top`, `hit`, `target`, `scroll`, `reveal`), `paint` (`Scene`, `Look`, the spinner, the drag's ghost) |
| `workspace/overview.rs` + `overview/` | the overview of windows ([0028](../../../knowledge/decisions/workspace/0028-overview.md)), an `Overlay`: `geometry` (columns, head, step, thumb), `screen` (the overlay: snapshot, filter, keys, pointer), `paint` |
| `workspace/groups.rs` | groups, pure: `Group`, `GroupItem`, `check`, `suggest_name`, `next_color`, `prune`/`dissolve`, `after_close`/`reinsert`, templates ([0029](../../../knowledge/decisions/workspace/0029-group-dialog-menus-rename-toasts.md)) |
| `workspace/group_dialog.rs` | the group dialog, an `Overlay`; leaves a valid form in a shared `Answer` |
| `workspace/dnd.rs` | drag and drop in the list, pure: `Grab`, `Target`, `arrange`, the threshold |
| `workspace/ctxmenu.rs` | the context menus of a window, a group and the empty list |
| `workspace/restore.rs` | the session kept between runs: the file, `claims` ([0042](../../../knowledge/decisions/workspace/0042-the-session-is-kept-between-runs.md)) |
| `commands/catalog.rs` | what the palette lists ([0027](../../../knowledge/decisions/workspace/0027-command-palette.md)): `Cmd`, `State`, `build` |
| `commands/picker.rs` | the palette's overlay (`Ctrl+K`) |
| `settings.rs` + `settings/` | the settings panel ([0026](../../../knowledge/decisions/workspace/0026-docked-settings-panel.md)): `rows` (pages and rows), `layout` (on demand; `Mark`, the note words), `input` (keys, pointer, scroll), `draw` |
| `hosts/ssh.rs` | SSH servers by alias ([0048](../../../knowledge/decisions/workspace/0048-ssh-servers-by-alias.md)): `Host`, ssh's options, the form's `check`, the search, axon's OpenSSH file and its `Include`, `Book` |
| `update.rs` | the releases ([0047](../../../knowledge/decisions/distribution/0047-axon-upgrade-runs-the-site-installer.md), [0051](../../../knowledge/decisions/distribution/0051-axon-updates-itself-in-the-background.md)): the latest tag, the prefix axon is installed in, the website's installer; `spawn_checker`, the thread that installs a new release where the prefix is the user's and leaves a `Found` for the app's toast |
| `hosts/panel.rs` + `panel/` | the servers' panel (`Alt+H`): `layout`, `list`, `edit`, `transfer` (import, export), `input`, `paint`; answers `Effect`s, never writes |

### app, x11, cli, debug
| Module | Responsibility |
|---|---|
| `app.rs` | the app on `Plat` + `Soft` + `session`: `App`, `Win`, `Pane` (one shell each; a group's windows shown side by side, `Shown`), `Proxy`, the blocking loop (`run`) |
| `app/events.rs`, `keys.rs`, `pointer.rs` | a platform event to the overlay stack, the panel, the pane, the selection |
| `app/draw.rs` | a frame: panes, chips, the window list, the overlays |
| `app/overlays.rs`, `settings_ui.rs`, `hosts_ui.rs`, `windows_overview.rs`, `list_ui.rs`, `chips_ui.rs`, `panes_ui.rs`, `dnd_ui.rs`, `groups_ui.rs` | the app's side of each feature (a name that clashes with a module `app.rs` imports takes `_ui`) |
| `app/keep.rs` | the session between runs, the app's side: `plan`, `snapshot`, `tick_session`, `restore_session` |
| `app/selftest.rs` | `AXON_SELFTEST=<dir>`: the app tests itself and writes a report and its frame; CI uses it |
| `x11/app.rs`, `x11/gpu.rs`, `x11/input.rs`, `x11/shader.wgsl` | the `winit` + `wgpu` fallback: its app, its renderer (to be deleted, [0011](../../../knowledge/decisions/core/0011-software-render-wl-shm.md)), its key encoder |
| `cli.rs`, `cli/upgrade.rs` | `--help`, `--version`, `config`, `shell-init`; `axon upgrade` over `update` ([0047](../../../knowledge/decisions/distribution/0047-axon-upgrade-runs-the-site-installer.md)) |
| `debug/design.rs` + `design/` | tests only: the design board's frames (`scripts/design.sh`), the PNG encoder, the incremental-equals-full repaint checks |
| `debug/overlay_demo.rs` | the kit's debug screens (`AXON_DEMO_OVERLAY`) |
| `debug/layers.rs`, `debug/no_comments.rs` | the source checks: imports point down, scaffolding in its layer, `#[cfg]` at the edges, no comments |

## Where a new thing goes
- A question to the system (a folder, a file's permissions, an environment variable about the system): `os`.
- A value every layer passes around: `base`. A setting: `config` (and `assets/config.example`, the settings panel).
- Something the terminal does: `term`. Something drawn the same way by every panel: `render` or `ui`.
- A feature: its folder in rank 6, pure model apart from its panel or overlay; the app's side is an `app/<name>_ui.rs`.
- A file that grows past a screenful of unrelated parts: a folder `name/` with children by what they do.
- Cross-platform: a new platform is a new `Plat` (the methods `app` calls: `wait_wake`, `read_events`,
  `framebuffer`, `present`, `set_clipboard`, ...), its `Wake`, and what `os` answers for it.
- A Cargo workspace waits for a second consumer ([0006](../../../knowledge/decisions/core/0006-modules-before-crates.md)); the layer folders are where the crates would be cut.

## When to update this skill
When a module is added or moved, or a rule changes: the tables, the rules and `debug/layers.rs` together.
