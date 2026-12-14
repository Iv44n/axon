# Code notes

Since ADR 0050 the code carries no comments. What the modules' comments explained, and nothing in an ADR or a skill
says, is kept here, one leaf per group of layers. Every comment as it was: `git show 3fff6ab:src/<file>` (the branch
`refactor/layout` is merged without squashing, so that commit stays in the history).

- [System](system.md) — `os`, base types, settings, platform, X11 fallback, command line: each module's notes.
- [Terminal and renderer](terminal-and-render.md) — session, view, input, caret, fonts, CPU renderer; the shell hooks' protocol.
- [Interface](interface.md) — the overlay kit, the command palette and the settings panel.
- [Chips and workspace](chips-and-workspace.md) — prompt chips, groups, drag and drop, window list, overview, kept session.
- [Servers, app, debugging](servers-app-debug.md) — SSH servers, the app's parts, the design board and demos.
- [Where the old files went](paths.md) — the flat `src/` that older ADRs and logs name, file by file, and where each is now.
