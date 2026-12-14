---
type: reference
status: current
updated: 2026-12-14
related: [../decisions/core/0050-source-layers-english-no-comments.md]
---
# Module notes: overlay kit, palette, settings

The overlay kit and the screens built only on it: the command palette and the settings panel. What each module's `//!` comment said until the comments left the code (ADR 0050, 2026-12-14). Every comment
as it was, the `///` and `//` ones too: `git show 3fff6ab:src/<file>`. Paths are the ones of that commit.

## `overlay.rs`
The overlay kit ([0025](../knowledge/decisions/workspace/0025-overlay-kit.md)): what the command palette, the overview, the dialogs, the context menus and the toasts are built from.
* [`Overlay`] is what a screen over the grid implements: a key, the pointer, a wheel, a draw. The app holds a [`Stack`] of them (`wlapp.rs`): the top one gets the keyboard and the pointer before anything else, `Esc` closes it, a press outside it closes it, and the terminal hears nothing while one is open. * [`Modal`] is the frame of a dialog: the scrim over the window, a glass card with its border, radius and shadow, and the fade-in of the settings screen. * [`Text`] draws the kit's text (the desktop's proportional font, loaded while an overlay is open and dropped after), [`Ink`] says how; [`kbd`] draws a key cap. * The pieces that go inside a card live apart: `field.rs` (a line of text being edited), `list.rs` (a filtered, scrolling list), `menu.rs` (a context menu, an overlay itself) and `toast.rs` (a message that goes by itself; the stack owns it next to the overlays).
Like the settings screen, nothing here is kept between frames: an overlay is a pure function of its state and the window size, painted over a complete grid on every redraw while it is open; its coordinates are window pixels (the origin is the window's top-left corner, not the shadow's).

## `field.rs`
A line of text being edited: the field of a dialog (`.f-input`), of the overview's filter (`.ov-search`) and of the palette (`.pal-input-row`). A state machine over `plat::Key` with a caret, a selection and a longest length, and the painting of the three looks in the glass style of the reference.
The model is pure: `Field::key` takes a key and says what happened (`Edit`), the clipboard is the app's (`Edit::Paste` asks, `insert` takes the text), and positions are character indices, so it is tested without a window or a font. The caret is solid, never blinking: a blinking caret would wake the process (idle is 0 % CPU). Where the text starts when it is longer than the field is a function of the caret, not state: the caret is kept in view by showing the text's end up to it.

## `list.rs`
A filtered, scrolling list: the model of the command palette (and of every other list in the overlays: the overview's results, the group dialog's windows). Entries with a label, a description, hidden keywords, a shortcut, a group, a dot or an icon and the app's command id; a query that keeps and ranks them the way the reference's palette does; a selection moved by the keyboard, the pointer and the wheel.
Pure and tested without a window or a font. The entries live in one text pool with `(start, len)` spans and a flat array of small items; what the query shows is an array of indices into it, best first. There is no cache: `filter` rebuilds that array from the entries and the query, and row positions are summed from the metrics when asked (a palette has a few dozen rows).
**Ranking** (the reference's `renderPalette`): the text searched is `label + " " + description + " " + keywords`, lower-cased with accents folded; a query found as a whole in it scores `100` less its position (at most 60), one whose letters are found in order scores `20`, anything else is out; best first, ties in the order the entries were given, at most 40 shown (70 when there is no query). **Highlighting** is ours: the positions of the characters that matched, in the text above (`hits`), so a row can colour them.

## `menu.rs`
The context menu, after the reference's `.menu` (`openMenu`): items with a label and a shortcut, a checkmark or a colour dot, a danger colour, a disabled look, separators and headings; opened at the pointer and kept inside the window; Up and Down move (skipping what cannot be chosen), Enter or a click chooses, Esc or a press outside closes. It is an overlay (`overlay::Overlay`): the app opens it on the stack and learns the item's command id from `Reply::ran`.
The geometry is pure (`size`, `place`, `item_at`) and tested with a fake font; the strings live in one pool with spans and the items are one flat array of small structs.

## `toast.rs`
A toast, after the reference's `.toast`: a short message at the bottom centre with an optional action button, gone by itself after a few seconds. It is not an overlay: it never takes a key, and the pointer only where it is, so the terminal keeps working under it. The stack (`overlay.rs`) owns it.
Its look over time is a pure function of the moment (`alpha`): it fades in over 0.18 s while it rises 6 px, stays, and fades out over the last 0.25 s. While it stays nothing runs: the app's `poll` wakes at `deadline`, once to start the fade and once to take it away; there is no timer while no toast is shown.

## `commands.rs`
What the command palette (`Ctrl+K`) lists and what each entry means: the reference's `paletteAll()`.
Pure: the app describes its windows and groups in a `State`, `build` turns that into the palette's `List` (entries in the reference's order: actions, windows, groups), and what the list reports for a chosen entry is an id that `Cmd::from_id` turns back into the command the app runs. The ranking, the headings and the highlighting are the list's (`list.rs`); this file only decides which entries exist.
**Entries** (the reference's, with what axon can do):
- *Actions*: new window, new group, new pane, split in columns / rows, the windows' panel (show or hide, left, right, top), search the history, clear the screen, settings, close the window; the overview only when the app has one (`State::overview`). More are listed, after the reference's, only where they apply: close the pane (the window has several), take the window out of its group (it is in one), and in a split make the window wider or narrower (the split has columns), taller or shorter (it has rows), or even the split out again (ADR 0045).
- *Windows*: one per window, its directory and group as the description, `Alt+1..9` as the shortcut.
- *Groups*: one to go to the group's first window, one to collapse or expand it in the panel.
- *Servers*: `ssh <alias>` for each saved server, the last used first, its `user@address` as the description (ADR 0048); the action *SSH servers* (`Alt+H`) opens their panel, after the overview as in the reference (which has *Full screen* between them, a window manager's business here).
The reference's *History* entries (its last eight commands, typed into its own editor) have no counterpart: the shell owns the line, axon never sees the commands, so the palette offers *Search the history* (the shell's `Ctrl+R`) instead. The reference's search box says "workflows" but defines none.

## `picker.rs`
The command palette's overlay (`Ctrl+K`, ADR 0027): a field in a row, a filtered list under it and a footer with the keys, in the modal card of the reference's `.palette`. It does not know what its entries mean: it is given a `List` (the app's: `commands::build`; the kit's demo: `overlay_demo::picker`) and answers `Out::Run(id)` with the id of the entry chosen, which the app turns into a command.
Type to filter, Up and Down move (wrapping), Enter or a click runs the entry, the wheel scrolls, Esc or `Ctrl+K` again closes it, a press on the scrim closes it.

## `settings.rs`
The settings panel (ADR 0026): docked beside the terminal, not modal, after the reference's `.prefs`. A header with a close button, three tabs with a sliding marker (Font, Input, Windows), rows with the label at the left and the control at the right (a font picker, sliders with a number box, switches, radio groups, the chips to switch and reorder), a note and a footer with the reset button. The grid is narrower while it is open; every change applies at once and is saved by the app (`wlapp.rs`) when the gesture ends, so there is no Save and no Cancel.
Like the chrome, nothing here is kept between frames but the state in `Settings`: the panel is a pure function of that state and its box, painted into the cleared box (`Soft::clear_rect`) whenever something in it changed. The geometry is computed when asked (the layout depends on the width of the labels, which depends on the language), never stored. The text is rasterized when drawn, with the desktop's proportional font loaded only while the panel is open (`UiFont`), so it costs no memory the rest of the time and does not move while the font being edited does.
Coordinates in this module are panel-local (the origin is the box's top-left corner) unless the function says window pixels; the body scrolls, and its content coordinates start under the tabs.
