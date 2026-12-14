---
type: task
status: in-progress
updated: 2026-12-14
related: [next-steps.md, ../decisions/core/0050-source-layers-english-no-comments.md, ../decisions/core/0049-no-unsafe-code.md]
---
# Source layout: the steps of ADR 0050

On branch `refactor/layout`. Every commit builds, keeps every test green, renders the design board byte-identical to the
baseline (`design/frames/*.png`, taken at `d3c4d97`) and passes `cargo check --release --target x86_64-pc-windows-msvc
--tests`. At the end of each phase: `windows.yml` on the branch (`workflow_dispatch`), `scripts/bench.sh`, the README
and `knowledge/performance/` updated. A commit only moves, splits or deletes comments; a logic change is its own commit.

## Phase 0: prepare
- [x] ADR 0050, this plan, the baseline frames and test count (2026-12-14)

## Phase 1: untangle the imports, no file moved
- [ ] `cli.rs`: the command line out of `config::command`
- [ ] `os.rs` + `os/windows.rs`: paths, a process's folder and life, locale, local time, the scope probe
- [ ] `shell.rs`: the shell hooks out of `context.rs`
- [ ] chip icon to `icons`, `group_color` to `palette`, `GroupItem` to `groups`, the dock width to `soft::Dock`
- [ ] `geom.rs`: one `Rect`, `inside`, `ease`, `mix`, `dec` (arithmetic untouched)
- [ ] an own `Rgb` and `palette::resolve` in `color.rs`; the renderer stops naming `vte`
- [ ] `config::aids`: the `AXON_*` debugging aids read once
  (the other `AXON_*` variables are each read once, by the module they are about: `AXON_BACKEND` in `main.rs`, `AXON_WL_DEBUG` in `wl.rs`, `AXON_SHELL` in `session.rs`, `AXON_SESSION` in `restore.rs`, `AXON_DECORATIONS` in `fallback.rs`, `AXON_SITE`/`AXON_RELEASES` in `upgrade.rs`, the font and opacity in `config.rs`)

## Phase 2: delete the comments
One commit per future folder. A why that no ADR records goes to `knowledge/` first. `// SAFETY:` lines stay.

## Phase 3: folders, bottom up
- [ ] `win.rs` still takes `chrome::margins` (the shadow's margins): the shadow's size goes down to `geom` before `win.rs` is in `platform/`
`git mv` and `use` changes only, one folder per commit: `os`, `base`, `config`, `platform`, `term`, `render`, `ui`,
`chips`, `workspace`, `commands`, `settings`, `hosts`, `debug`, `app` (renames `wlapp`). Paths in CLAUDE.md, the skills,
`knowledge/`, `Cargo.toml` and ADR 0049 follow in the same commit.

## Phase 4: split the large files
`app` (from `wlapp.rs`), `settings`, `window_list` (from `side.rs`), `overview`, `hosts` panel, `overlay`, `soft`,
`design`, `group_dialog`, `wayland` (from `wl.rs`), `win32` (from `win.rs`): blocks moved verbatim.

## Phase 5: hold the rules
`debug/layers.rs` and `debug/no_comments.rs`; clippy to zero and on CI; structs for the 17 `too_many_arguments`;
`unwrap` outside tests to `expect` or values; the `axon-architecture` skill, `axon-extend` and CLAUDE.md rewritten.
