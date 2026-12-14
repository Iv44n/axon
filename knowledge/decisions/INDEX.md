# Decisions (ADR)

One leaf per decision, in the branch of its topic; the number is global and never reused. A decision changes through a new
ADR (a statement the code made false is corrected where it stands). A new ADR goes in the branch it belongs to; none fits: a new branch.

- [Core](core/INDEX.md) — 0001-0013, 0039, 0041, 0049, 0052: stack, rendering, data-oriented rules, own implementations, Wayland client, Windows port, the lock, no `unsafe`, the source layout.
- [Interface](interface/INDEX.md) — 0012-0022, 0036-0037, 0043: glass look, config and settings file, prompt chips, text quality, i18n, the reference cleaner, the docked prompt, the click on the typed line.
- [Workspace](workspace/INDEX.md) — 0023-0034, 0038, 0042, 0044-0046, 0048: windows, panes, overlays, palette, overview, groups, drag, fidelity, a scope per window, the kept session, agent marks, resizing a split, SSH servers.
- [Distribution](distribution/INDEX.md) — 0035, 0040, 0047: release bundles, the `curl | sh` and `irm | iex` installers, the website on GitHub Pages, `axon upgrade`.
