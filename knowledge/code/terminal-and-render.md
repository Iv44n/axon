---
type: reference
status: current
updated: 2026-12-14
related: [../decisions/core/0052-source-layers-english-no-comments.md]
---
# Module notes: terminal and renderer

The terminal side (`session`, `view`, `input`, `mouse`, `caret`) and the CPU renderer with its fonts. What each module's `//!` comment said until the comments left the code (ADR 0052, 2026-12-14). Every comment
as it was, the `///` and `//` ones too: `git show 3fff6ab:src/<file>`. Paths are the ones of that commit.

## `session.rs`
The terminal session: `Term` plus its PTY thread, and the grid geometry for a window size. Independent of the windowing backend; the listener is how the PTY thread reaches the UI.

## `view.rs`
Grid -> cells: reads the terminal and tells a backend which rows to paint, and on which rows its lines go (`Fold`). Backend-agnostic: the GPU renderer and the CPU renderer both implement `Backend`.

## `input.rs`
Keyboard -> bytes for the PTY. `encode_key` takes a resolved key (the own window layers: xkb on Wayland, the system's layout on Windows); `encode` takes a winit event and goes away with winit.

## `mouse.rs`
Mouse reports for programs that ask for them (vim, tmux, htop, less): xterm modes 1000, 1002, 1003 with the SGR (1006), UTF-8 (1005) or classic X10 encoding. Pure: no state, no I/O.

## `caret.rs`
Moving the shell's cursor with a click on what is being typed.
A terminal cannot move the shell's cursor: the shell owns the line. What it can do is press the arrow keys for the user, as many as it takes to get from the cursor to the cell that was clicked (kitty, iTerm2 and others do the same with the shell's cooperation). axon already has that cooperation: the hook puts a concealed space right before where the user types (`view::prompt_end`), so it knows where the typed text starts, and a command that wrapped over several rows is one line to the shell, which the arrows walk through, cell by cell, from one row's end to the next one's start.
Pure: the terminal and the clicked cell in, the number of arrows out (`steps`) and the bytes they are (`keys`). Whether to do it at all (the shell waits at its prompt, no program has the mouse, the button went down and up on the same cell) is the app's to say (`wlapp.rs`).

## `font.rs`
Fonts and glyph bookkeeping shared by the renderers: fallback loading, rasterizing one glyph into a cell-sized bitmap, the flat code point -> tile table and the special tiles. Everything here is scaffolding over `fontdue` (own font reader: task 12).

## `cmap.rs`
A font file narrowed to the characters the interface draws, so that parsing it costs what those cost.
`fontdue` parses, up front, the outline of every glyph the font's character map reaches: ~2 900 glyphs and ~8.5 MB of memory for an Inter-like UI font, of which the window's chrome draws a few hundred. The outlines are left as they are; only the map is replaced: a new `cmap` (one format 12 subtable with the characters `keep` accepts) goes at the end of the file and the table directory points at it. Glyphs no character reaches any more are never parsed. Composite glyphs still find their parts (they are read from `glyf` by glyph id), and the glyph ids, advances and kerning do not change. TrueType and CFF outlines alike.
No checksums are rewritten: nothing that reads the result checks them.

## `paint.rs`
Pixel painting for the overlays and panels drawn over the finished grid (the settings panel, the input bar): antialiased shapes composited by hand into the `wl_shm` framebuffer, which holds premultiplied `Argb8888`. Coordinates are window pixels; `ox`, `oy` is where the window starts in the buffer.

## `icons.rs`
The small outline icons of the overlays (palette rows, menu checks, search fields, key caps), after the `terminal.html` reference: each one is a few strokes on the reference's 16-unit grid, drawn as coverage per pixel with a round stroke (the chip icons of `bar.rs` are drawn the same way). No images, no cache.

## `chrome.rs`
Window chrome on the CPU renderer: geometry, hit testing and the glass look.
Nothing here is stored. Every pixel of the frame background is a pure function of its position, the window size and a few bits of UI state (`Ui`), so there is no texture, no mask and no cache: a rounded rectangle (signed distance) of one continuous translucent black glass, a faint uniform outline, the three window buttons and the title floating on it, and a soft shadow in a margin around the window (Mutter draws none for client-decorated windows).
One glass for the whole window (`knowledge/decisions/interface/0015`), now with the structure of the `terminal.html` reference (ADR 0021): a hairline under the title bar and above the status bar, a faint top-light on the title bar, grey window buttons that take their traffic-light colour when the pointer is over them, and a sliders icon for the settings. Nothing on the edge changes along it, so no line gathers in the corners.
Coordinates: `pixel` works in buffer pixels (window plus shadow margin, see `margins`); `hit` works in window pixels, so it can be negative over the margin.

## `soft.rs`
CPU renderer ([0011](../knowledge/decisions/core/0011-software-render-wl-shm.md)): paints the cell grid straight into a premultiplied `Argb8888` framebuffer, the memory a `wl_shm` buffer maps.
The framebuffer is the retained state: only damaged rows are repainted into it, so there is no cell buffer and no copy. Cells, text coverage and overlays match shader.wgsl; the frame around them (glass body, rounded corners, title bar and buttons) is `chrome.rs` and exists only here. Driven by `wlapp.rs` (`AXON_BACKEND=wl`); see `knowledge/plan/software-renderer.md`.

## Longer `//` comments
- `shell.rs`, the hooks: axon cannot see where the shell's prompt is, so the shell marks it: when the flag file `$AXON_CHIPS` exists, the prompt starts with a line of its own holding one concealed space (SGR 8) and ends with a concealed space right where the user types (`view::live_prompt` finds them), and at every prompt the shell writes what only it knows to `$AXON_CONTEXT`. axon creates the flag while the chips are on and removes it when they are off, so the setting takes effect at the next prompt, with no restart. The hook puts the shell's own prompt back when the flag is gone. Concealed spaces are invisible, count as one column each and are copied as spaces. A program started from the window (an editor with its own terminal) inherits `$AXON_CONTEXT` and `PROMPT_COMMAND`; axon writes the window's shell's terminal to `<report>.tty` (`write_tty`, read from `/proc` by `os::proc::terminal_of`), and a hook whose stdin is another terminal turns itself off instead of writing over the window's report. While the chips are on they are the prompt's context, so the shell's own prompt text (`user@host:~/dir`) is replaced by a bare `$`, in bold amber (the accent colour): showing both would say everything twice.
- `shell.rs`, the hooks' tests: The hooks are run for real, as a shell would at a prompt: where a unix shell is. zsh and fish are skipped when not installed; bash must be there.
- `icons.rs`, the agents' marks: The marks of the agents are their own published ones, not strokes: each outline was flattened once into a polygon (a curve cut into short lines, then every point within 1/250 of the mark of the line through its neighbours dropped). The points are in units of the mark's larger side, centred on 0, so all of them lie within ±0.5; `fill` scales them to the size asked for. About 200 points in all, read only when a mark is painted. No images, no cache.
- `font.rs`, reading font files: Just enough of the sfnt container to list fonts for the settings screen: two tables, read with seeks, so scanning a directory of fonts does not load them (own font reader: task 12).
- `font.rs`, supersampling: The glyph is drawn `SS` times bigger than needed and averaged down: every output sample is the exact area its box covers, whatever the box is (a pixel, a third of one for LCD, a row that hinting stretched). `sx` samples across a pixel: 3 for LCD.
- `font.rs`, hinting zones: The flat edge decides the row; a zone that would cross or touch the previous one is skipped. The row a zone lands on is its flat edge, rounded; the zone is widened to the grid the glyph is drawn on (`SS` samples a pixel), so a sample row cut by the edge never leaks into the row above.
- `soft.rs`, the title's place, in a test: The reference's `.win-title` is `flex: 1` from 114 (the panel button ends at 104, 10 px of gap) to 76 px short of the right edge (the servers' button and the gear, 28 px each and 2 between, 8 of padding and 10 of gap): its middle is 19 px right of the window's.
