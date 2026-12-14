---
type: reference
status: current
updated: 2026-12-14
related: [../decisions/core/0052-source-layers-english-no-comments.md]
---
# Module notes: prompt chips and windows

What the prompt chips say and remember, and the windows: groups, drag and drop, the list, the overview, the session kept between runs. What each module's `//!` comment said until the comments left the code (ADR 0052, 2026-12-14). Every comment
as it was, the `///` and `//` ones too: `git show 3fff6ab:src/<file>`. Paths are the ones of that commit.

## `bar.rs`
The prompt chips: the time, the user, the directory, the git branch... as quiet coloured text with an icon (the reference's composer: no box, 80 % opaque) on the line right above the prompt the user is typing at, drawn with the grid's own font at 84 % of its size and rasterized on the fly (no tiles of their own). The prompts of commands that have run keep no chips: their reserved line is the space between two commands, and how a command ended (a check or a cross, the status, the time) is shown at the right end of its line when it failed or the pointer is over it, as the reference's blocks do.
The line is one the shell reserved (`view::live_prompt`), the first of the composer (`view::Fold`); the chips are drawn over its blank cells. While nothing is typed at that prompt, the composer says what it is for (the reference's placeholder, in the faint colour after the cursor). A framebuffer that is repainted row by row must still equal a full repaint, so `Chips::frame` repaints the row something appears on, moves from or changes on, and draws again only on rows that were repainted: never twice over the same pixels. Coordinates are window pixels, the origin the window's top-left corner (not the shadow's).

## `context.rs`
What the prompt chips say: the time, the user, the directory the shell is in, the git branch and its changes, the Python and Kubernetes environments. Reading all of it touches the disk, so `gather` is meant for a short-lived thread, never the UI thread; the pieces that decide what the text is are pure functions with their own tests. axon itself never runs `git`.
Where each piece comes from:
- directory: `/proc/<shell>/cwd`, right without any help from the shell;
- branch: `.git/HEAD`, read up the directory tree (worktrees and submodules included);
- changes: the shell's hook runs `git diff HEAD --numstat` at each prompt, in the user's own git environment (so `safe.directory` and the like apply), with the repository's own hooks and filters off, and reports `files added removed`;
- Python and Kubernetes: files (`.python-version`, `~/.pyenv/version`, the kubeconfig's `current-context`), and the shell's own variables (`CONDA_DEFAULT_ENV`, `VIRTUAL_ENV`, `PYENV_VERSION`, `KUBECONFIG`), which only the shell knows: `axon shell-init` makes it write them to the file named by `$AXON_CONTEXT` at every prompt.

## `history.rs`
What each prompt said, and how its command ended: the data behind the status on the right of a prompt's chips (the exit mark and how long the command ran).
The shell's hook (`context.rs`) talks to axon through window-title escapes that the terminal thread recognises and swallows (`parse`): `S` when a command starts (bash adds a token, which arms its own `DEBUG` trap), `L <line>` with the command line that starts (the window is labelled with its first word while it runs), `E <n> <status>` at every prompt, where `n` counts the prompts. The start and the next prompt are timed when the PTY thread parses them, so the time is the command's, not the UI's. The prompt's reserved line carries its `n` in the colour of its concealed cell (`view::prompt_rows`), so a row on screen, in the scrollback or after a scroll finds its record again. A bounded ring: the oldest prompts forget their chips.

## `groups.rs`
Groups of windows, the pure part ([0029](../knowledge/decisions/workspace/0029-group-dialog-menus-rename-toasts.md)): what a group is, how the form of the group dialog is checked, how names and colours are suggested, how windows leave a group, how a close is undone, and what the dialog's templates open. Nothing here knows a window, a shell or a screen: the app (`wlapp/groups_ui.rs`) hands in plain numbers and strings, so every rule is tested without a terminal.
A window's group is an index into the app's list of groups (`Win::group`), as the panel needs it; a group also has a stable `id` that a menu or a dialog can hold on to while the indices shift under it.

## `dnd.rs`
Drag and drop in the list of windows (the panel or the tabs): what can be grabbed, where it can land and what the windows and groups look like afterwards. Pure: no window, no pixels; `side.rs` finds the target under the pointer and paints the marks, `wlapp.rs` applies the result.
The rules are the reference's (`terminal (2).html`, "arrastrar pestañas y grupos"): a window dropped on a window goes next to it and takes its group; on a group's header it goes into the group, first; on the empty part of the list it leaves its group and goes last. A group dropped on a group or on a window of one goes before or after that group. The one rule that is ours is ADR 0023's: the windows stay sorted (groups in order, each group's windows together, the windows in none last), so a group dropped near a loose window ends up after the last group, and a loose window cannot sit between two groups.

## `restore.rs`
The session kept between runs: which windows were open, in which folders, how they were grouped and which one was on screen, so that closing the terminal and opening it again puts the user back where they were (`[windows] restore`).
A small text file in the state directory (`$XDG_STATE_HOME/axon/session`, `~/.local/state/axon/session`; `%LOCALAPPDATA%\axon\session` on Windows), own format, own parser (no dependencies, ADR 0010):
```text axon-session 1 owner 4242 cur 1 group <colour> <folded 0|1> <layout>[ cols=<w>,<w>...][ rows=<w>,<w>...]\t<name> win <group index or ->\t<folder>\t<name> ```
What a shell was running is not kept: only where it was. Names and folders are escaped (`\\`, `\t`, `\n`, `\r`), so whatever a folder is called fits on its line. Unknown lines are ignored, so a newer file still reads in an older axon; so are the fields after a group's layout (the sizes of its split's columns and rows, ADR 0045, written only when the user resized them), which an axon from before them never reads.
One axon owns the file at a time (`owner`, its process id): a second axon opened while the first runs starts fresh and leaves the first's session alone, instead of opening a copy of it. The pure part is here (the format, the rules); the app builds the snapshot and puts it back (`wlapp.rs`).

## `ctxmenu.rs`
The context menus of the window list ([0029](../knowledge/decisions/workspace/0029-group-dialog-menus-rename-toasts.md)), after the reference's `tabMenu`, `groupMenu`, `paneMenu` and `stripMenu`: what each has, in which order, with which shortcut and which danger colour. They are `menu::Menu`s (the kit's overlay); this module only decides their items and numbers the commands, so the app and the design board build the same menus.
A menu's command ids are small numbers (`Cmd::id`); the group a window is moved to is part of the id (`MOVE_BASE + group id`), so a menu needs no list of targets next to it. What the menu is about (which window, which group, which pane) is the app's: it keeps it while the menu is open (`wlapp/groups_ui.rs`).

## `side.rs`
The list of windows, after the `terminal (1).html` reference, in either of its two places: a panel beside the grid (a header with a `+`, one 28 px row per window) or tabs in the title bar. A row or tab has an icon, the title, a dot when it printed while hidden and a cross on hover; the selected one is lit. Pure layout and hit testing in window pixels, and the painting of a box the caller has cleared (`Soft::clear_rect`). The text is the interface's proportional font (`Soft::ui_text`), at the reference's sizes: 12.5 px for a window, 12 for a group in the panel, 11.5 for the header.

## `overview.rs`
The overview of windows (`Alt+O`, [0028](../knowledge/decisions/workspace/0028-overview.md)), after the reference's "Vista general de ventanas": over the workspace (the panel of windows beside it stays live), a header with the count, a filter, two buttons and a cross; under it every window as a card, in a section per group (a tinted box with the group's dot and name) and one for the windows in none; at the end a dashed tile that makes a group. A card shows the last rows of the window's terminal, its status, name, panes, number and directory.
An overlay of the kit (`overlay.rs`): a pure function of its state and the window size. The state is a snapshot of the windows (`cards`, `groups`) that the app brings up to date every frame while it is open (`Stack::with`), so nothing here is kept longer than a frame's worth of truth; what only the terminal has (the rows of text, the grid's font) comes at draw time through `overlay::Grid`, read under the terminal's lock and dropped at once. Layout is computed on demand from the width and the counts: no stored rectangles.

## `group_dialog.rs`
The group dialog ([0029](../knowledge/decisions/workspace/0029-group-dialog-menus-rename-toasts.md)), after the reference's `#gdialog` and `openGroupDialog`: a name, one of the eight colours, the windows to put in the group, the templates that open new windows with it, an error line, a summary, Cancel and Create; in edit mode (`Edit group`) only the name and the colour. It is an overlay built from the kit (`Modal`, `Field`, `button`): a pure function of its state and the window, painted over the grid while it is open, nothing kept between frames.
The dialog checks its own form (`groups::check`: an empty name, a name another group has, nothing chosen) and shows the reason in its error line; the app hears only of a valid submission, which the dialog leaves in a cell it shares with it (`Submit`) before it answers `Out::Run(CMD_SUBMIT)`.
Keyboard: Tab goes name, colours, windows, templates, Cancel, Create (the windows and templates are absent in edit mode); arrows pick a colour or a template, move in the windows, Space ticks one, Enter submits (Esc closes: the stack does that). The body scrolls when the card does not fit the window; the windows' list has its own wheel.
