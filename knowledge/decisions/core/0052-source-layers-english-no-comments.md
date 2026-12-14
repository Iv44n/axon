---
type: decision
status: accepted
updated: 2026-12-14
related: [0006-modules-before-crates.md, 0009-data-oriented-no-caches.md, 0010-own-implementations.md, 0039-windows-port.md, 0049-no-unsafe-code.md]
---
# 0052 · The source in layer folders, imports only downward, the code in English and without comments

**Decision:** `src/` is grouped by layer, bottom to top: `os` (the system without a window: paths, a process's folder,
the locale, local time, the systemd scope, the Win32 queries), `base` (pure types every layer shares: `geom`, `cell`,
`rgb`, `palette`, `panes`, `agent`, `i18n`), `config`, `platform` (`Event`, `Key`, `Mods`, `Plat`; `wayland`, `win32`,
`xkb`), then `term` and `render` side by side, `ui` (the overlay kit), the features `chips`, `workspace`, `commands`,
`settings`, `hosts`, `update` (the releases: `axon upgrade` and the background check of ADR 0051), and on top `app` and `x11` (the `winit` + `wgpu` fallback, a second app with its own terminal and
renderer until stage E), `cli` and `main`. `debug` holds the design board, the overlay demos and the source checks.
- A layer imports only layers below it; `term` and `render` never import each other (their contract, `Cell`,
  `Glyphs` and `Backend`, is in `base`). A feature may use another feature's pure model, never its panel or overlay.
  Only `app` calls `debug`, for the debugging aids.
- Only `term` names `alacritty_terminal`, only `render` names `fontdue`, only `x11` names `winit` and `wgpu`.
- A `#[cfg]` that asks the system (folders, permissions, the shell, the locale, time, the scope) lives in `os`; the
  window and the keyboard in `platform`; the choice of app in `main.rs`. Elsewhere a `#[cfg]` only marks code that
  exists on one system, in the files `debug/layers.rs` names: `app` keeps the xkb state on Linux (`app.rs`,
  `events.rs`, `keys.rs`) until the keyboard moves into `platform`; the self-test drags the Win32 window; `update`
  runs each system's installer; `term` follows alacritty's PTY, which differs by system.
- A folder is `name.rs` + `name/`; a layer's root file holds only its `mod` lines and the `pub use` of what the layer
  offers. A module with children of its own (`platform`, `app`, `cli`) keeps its code beside them.
- Everything in the code is English. The code carries no comments (`//`, `///`, `//!`): names say what, tests say how
  it behaves, ADRs say why. The one exception is the `// SAFETY:` line over an `unsafe` block.
- The Win32 queries (a process's folder, the locale, local time, the self-test's CPU and memory) move from `win.rs` to
  `os/windows.rs` with the same permission for `unsafe`; ADR 0049 names the new paths.
- `debug/layers.rs` fails when a layer imports a higher one, a scaffolding crate is named outside its layer or a
  `#[cfg]` names a system outside those files; `debug/no_comments.rs` fails when a comment comes back.

**Why:** on 2026-12-14 the code was 39,954 lines in 57 flat files. `wlapp.rs` had 3,381 lines of code and imported 37
of the other 47 modules; 9 imports pointed the wrong way (`config` ran `upgrade`, `i18n` asked `win.rs` for the
locale, `soft` and `bar` imported each other, four modules found the home folder through the prompt chips). Folders
make the layer visible and the check keeps it. Each scaffolding dependency ends in one folder, so ADR 0010's
replacements change a folder, not 14 files. The comments were 4,526 lines (11 % of `src/`), and 97 of them restated an
ADR: two copies of the why to keep in step. The user asked for the layout and for English code without comments.

**Rejected:** a Cargo workspace now (ADR 0006: still no second consumer; the folders are where the crates would be
cut); traits, registries or injection for "scalability" (ADR 0009); keeping the comments; removing the `SAFETY:`
lines too (on `unsafe` the compiler proves nothing, and ADR 0049's exceptions need their case beside the code).

**Number:** written on its branch as 0050; `main` took 0050 (a split is a tree) and 0051 (updates in the background)
first, so it is 0052. The branch's commits before the merge say 0050.

**Revisit if:** a second consumer appears (headless tests, another frontend): each layer becomes a crate; a layer
needs to import upward: the exception is argued here first.
