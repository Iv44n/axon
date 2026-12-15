---
type: task
status: in-progress
updated: 2026-12-14
related: [next-steps.md, ../decisions/core/0052-source-layers-english-no-comments.md, ../decisions/core/0049-no-unsafe-code.md]
---
# Source layout: the steps of ADR 0052

On branch `refactor/layout`. Every commit builds, keeps every test green, renders the design board byte-identical to the
baseline (`design/frames/*.png`, taken at `d3c4d97`) and passes `cargo check --release --target x86_64-pc-windows-msvc
--tests`. At the end of each phase: `windows.yml` on the branch (`workflow_dispatch`), `scripts/bench.sh`, the README
and `knowledge/performance/` updated. A commit only moves, splits or deletes comments; a logic change is its own commit.

## Phase 0: prepare
- [x] ADR 0052, this plan, the baseline frames and test count (2026-12-14)

## Phase 1: untangle the imports, no file moved
- [x] `cli.rs`: the command line out of `config::command` (2026-12-14)
- [x] `os.rs` + `os/windows.rs`: paths, a process's folder and life, locale, local time, the scope probe (2026-12-14)
- [x] `shell.rs`: the shell hooks out of `context.rs` (2026-12-14)
- [x] chip icon to `icons`, `group_color` to `palette`, `GroupItem` to `groups`, the dock width to `soft::Dock` (2026-12-14)
- [x] `geom.rs`: one `Rect`, `inside`, `ease`, `mix`, the resize edges and the shadow's margins (arithmetic untouched; `dec` stays in `overlay`) (2026-12-14)
- [x] `Backend` and `Fold` to `cell.rs`: the renderer no longer imports `view` (2026-12-14)
- [x] an own `Rgb` and `palette::resolve` in `color.rs`; the renderer stops naming `vte` (2026-12-14)
- [x] `config::aids`: the `AXON_*` debugging aids read once (2026-12-14)
  (the other `AXON_*` variables are each read once, by the module they are about: `AXON_BACKEND` in `main.rs`, `AXON_WL_DEBUG` in `wl.rs`, `AXON_SHELL` in `session.rs`, `AXON_SESSION` in `restore.rs`, `AXON_DECORATIONS` in `fallback.rs`, `AXON_SITE`/`AXON_RELEASES` in `upgrade.rs`, the font and opacity in `config.rs`)

## Phase 2: delete the comments
One commit per future folder. A why that no ADR records goes to `knowledge/` first. `// SAFETY:` lines stay.
- [x] The modules' notes to [code/](../code/INDEX.md) (2026-12-14)
- [x] 4,462 comment lines and 126 trailing comments out of `src/`, in 16 commits, each checked by `audit.py`-style diff rules (only text from a `//` on, or a whole comment line, goes); 61 `// SAFETY:` lines stay (2026-12-14)

## Phase 3: folders, bottom up
Where the layers differ from the first tree (2026-12-14): `palette` and `panes` are in `base` (the terminal's colours and the
renderer's slots need them, and both are pure); the `winit` + `wgpu` fallback is `x11/`, beside `app/` (it is a whole second
app, deleted at stage E), not under `platform/`.
`git mv` and `use` changes only, one folder per commit: `os`, `base`, `config`, `platform`, `term`, `render`, `ui`,
`chips`, `workspace`, `commands`, `settings`, `hosts`, `debug`, `app` (renames `wlapp`). Paths in CLAUDE.md, the skills,
`knowledge/`, `Cargo.toml` and ADR 0049 follow in the same commit.
- [x] 13 commits, `base` to `cli` (2026-12-14). Names settled on the way: `commands.rs` is `commands/catalog.rs` and
  `hosts.rs` is `hosts/panel.rs` (a folder's root holds only its `mod` lines), `fallback.rs` is `x11/app.rs`, `upgrade.rs`
  is `cli/upgrade.rs`. Old ADRs and logs keep the old paths; [code/paths.md](../code/paths.md) maps them. The layer check
  finds no import upward; the side imports are `history` → `hosts::ssh`, `catalog` → `workspace::groups`, `app` → `debug`.
- Left for phase 5: `alacritty_terminal` is still named in `app` (`TermEvent`, `Term`, `Notify`, scrolling), `chips/bar`,
  `debug` and `x11/app` (`term.rs` re-exports what they use); `winit` in `term/input.rs` (the fallback's `encode`, to `x11/`).

## Phase 4: split the large files
`app` (from `wlapp.rs`), `settings`, `window_list` (from `side.rs`), `overview`, `hosts` panel, `overlay`, `soft`,
`design`, `group_dialog`, `wayland` (from `wl.rs`), `win32` (from `win.rs`): blocks moved verbatim.
- [x] 2026-12-14: `app` (14 children: `events`, `keys`, `pointer`, `draw`, `overlays`, `panes_ui`, `list_ui`,
  `dnd_ui`, `settings_ui`, `chips_ui` besides the five it had; `_ui` where the name is a module `app.rs` imports),
  `settings` (`rows`, `layout`, `input`, `draw`, `tests`), `window_list` (`items`, `layout`, `paint`, `tests`),
  `overview` (`geometry`, `screen`, `paint`, `tests`: `overlay` is the kit's name), the hosts `panel` (`layout`, `list`,
  `edit`, `transfer`, `input`, `paint`, `tests`), `overlay` (`text`, `stack`, `modal`, `controls`, `tests`), `soft`
  (`slot`, `dock`, `text`, `pixel`, `tests`), `design` (`png`, `repaint`), and the tests of `group_dialog`, `panes`,
  `list` and `field`. Blocks moved as they were; a moved item is `pub(super)`, what a module offers is re-exported
  (`pub use child::*`); each commit audited line by line (only moves, the visibility and the `mod`/`use` lines).
- Not split: `platform/wayland.rs` (945 lines of code) and `platform/win32.rs` (904) fell under 1,000 lines, the size
  this phase splits at, when phase 1 took the Win32 queries out, and splitting them would add files to ADR 0049's list of `unsafe` places.

## Phase 5: hold the rules
- [x] `term.rs` re-exports what the other layers use of `alacritty_terminal`; the fallback's key encoder is
  `x11/input.rs` (2026-12-14)
- [x] `debug/layers.rs` (imports down, scaffolding in its layer, `#[cfg]` at the edges) and `debug/no_comments.rs`,
  each seen to fail on a planted case (2026-12-14)
- [x] clippy at zero, `-D warnings` in `windows.yml` and in `linux.yml` (every push that touches the code: a workflow
  can be dispatched only once it is on main); no `unwrap` outside tests: a lock takes the guard back from a poisoned
  mutex (`panic=abort` never poisons one), the Wayland reader takes its words with `first_chunk`/`as_chunks` (2026-12-14)
- [x] no function over seven arguments: `Rect`s, points, `soft::Pen`, `overlay::Ink` in the settings panel (its own enum
  is now `Mark`), `window_list::Scene`, `bar::Frame` + `Target`; 163 frames byte-identical (2026-12-14)
- [x] `#[cfg]`: `os::fs`, `os::shell` and `os::paths::CONFIG_FALLBACK` take those that asked the system. Seven files keep
  one, named in ADR 0052 and the check: `app`'s xkb state (moving it under `platform` changes the key path, its own
  task), the self-test's Win32 drags, `update`'s installers (`cli/upgrade` until the merge), alacritty's PTY in `term` (2026-12-14)
- [x] the `axon-architecture` and `axon-extend` skills by layer, CLAUDE.md's rules 9 and 10, the README (2026-12-14)
- [x] `main`'s v0.5.0 and v0.5.1 merged in (2026-12-14), ported to the layers: the tree in `base/panes.rs`, `tree=` in
  `workspace/restore.rs`, the `.tty` guard in `term/shell.rs` (its `/proc` read in `os::proc`), the release machinery
  from `cli/upgrade.rs` down to `update.rs` so `app` can start the check; 164 frames byte-identical to v0.5.1's.
  This ADR became 0052: `main` had taken 0050 and 0051. The update thread's lock is an `expect`: taking the guard back
  there made LLVM inline std's file and process calls into the thread, 7.8 KB of code.
