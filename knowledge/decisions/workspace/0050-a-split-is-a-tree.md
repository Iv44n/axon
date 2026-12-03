---
type: decision
status: accepted
updated: 2026-12-03
related: [0045-a-split-can-be-resized.md, 0034-a-group-is-the-split.md, 0024-split-panes.md, ../core/0009-data-oriented-no-caches.md]
---
# 0050 · A split is a tree: each boundary is resized on its own

**Problem:** with four panes `[1,2][3,4]`, widening pane 1 also widened pane 3. ADR 0045 kept one weight per column and per row of a
grid, shared by every pane in them, so a boundary could never move for one row only.

**Decision:** the panes of a group are the leaves of a tree of containers (`panes::Tracks`, on `Group`), left to right and top to
bottom in the order of the group's windows. A container lays its children side by side (columns) or one above the other (rows);
each node has a weight among its brothers. A boundary is the gap after child `k` of a container (`Edge { axis, node, k }`) and
dragging it moves only that container's children: panes 1 and 2 of `[1,2][3,4]` have their own gap, and 3 and 4 theirs. A
split `[1,2][3,4]` made by splitting rows first shares the *height* of 1 and 2 (they are one row); one made by columns first shares
the *width* of 1 and 3. A tiling cannot do both: panes of one row are as tall as the row, and independent segments in both
directions would overlap or leave holes. The structure follows how the user split.

**Data.** Nodes in preorder, `u8 dir` (leaf, columns, rows), `u8 kids`, `u16 weight`: 4 bytes, at most 63 nodes (`MAX_LEAVES` = 32
panes), 254 bytes per group (was 66). Flat array, no pointers; geometry is one recursive walk over it (`place`), nothing cached,
`rect()` lays the tree out for each call (at most 32 leaves). `leaves == 0` (`Tracks::EVEN`, the default) holds no tree: the
layout is what `Kind` and the count make (`default_for`: a row of columns, a column of rows, the grid of rows of `ceil(sqrt(n))`
columns, the last row with what is left: its panes share the whole width, where ADR 0034's last pane spanned the cells). A tree
holds only for the count of panes it was made for, as the weights of 0045 did: another count (a window joined or left by a drag,
a menu, a close, an *Undo*) is the default again, so no path that changes members has to know about the tree.

**Split.** Direction-asked splits (`Alt+\`, `Alt+-`) split the pane on screen: in a container of that axis it gets a brother
(brothers that were alike stay alike; otherwise it takes half of the pane's weight), else it becomes a container of itself and the
new pane. `Ctrl+Space` keeps the grid's growth until somebody has shaped the split, then splits along the pane's longer side. A
tree equal to the default is stored as none (`normalize`). Refused, with the toast, past 32 panes or when a pane would fall under 20x5.

**Resize.** A drag keeps the minimum of every pane inside the two children (a container along the axis needs its children and
the gaps, one across it needs its widest child: `minlen`). `Alt+Shift+arrows` take from the nearest container around the pane
that runs along the axis (a pane with none beside it along that axis does nothing). A double click on a gap evens that container;
`Alt+=` evens every container and keeps the shape.

**Kept.** Session (ADR 0042): ` tree=c64:2,r500:2,l64,l64,l300` after the group's layout (`c`/`r` container with its child
count, `l` a pane, then the weight), only for a split with a tree of its own; the `cols=`/`rows=` of 0045 are skipped like any
unknown field and the split is the default; a damaged tree is the default.

**Rejected:** per-segment independent boundaries (overlaps and holes); binary nodes (a drag between three equal columns would
move the other two together; n-ary containers move one boundary); dropping the pane from the tree when it closes (every path
that closes would need it, see 0045); a tree per pane in the window instead of in the group (the group owns the split).

**Revisit if:** a closed pane should give its room to a neighbour, or the default grid should keep the last pane spanning.
