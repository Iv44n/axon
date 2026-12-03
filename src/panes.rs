//! Split panes of a window: pure layout, after the reference's `Tab` (`terminal (2).html`, CSS `.panes`).
//!
//! A window with one pane has no frame at all: the pane is the whole workspace, as before panes
//! existed. With more, they sit in a grid with a 6 px gap and 6 px of padding around: `Cols` is one row of
//! `n` columns, `Rows` one column of `n` rows, `Grid` has `ceil(sqrt(n))` columns and `ceil(n / cols)` rows
//! and the last pane spans the cells the last row leaves empty. Every rectangle is arithmetic on the
//! index and the sizes of the columns and rows (`rect`, `Tracks`): nothing else is stored, so a layout can never
//! disagree with the panes it lays out. The columns and rows share their axis evenly until the user resizes them
//! (a drag on the gap between two panes, or the keys: `drag`, `grow`, ADR 0045).
//!
//! Coordinates are window pixels. No dependencies.

/// A rectangle in window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    /// The first column and row outside it.
    pub const fn x2(self) -> i32 {
        self.x + self.w
    }

    pub const fn y2(self) -> i32 {
        self.y + self.h
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x as f32 && px < self.x2() as f32 && py >= self.y as f32 && py < self.y2() as f32
    }

    /// Smaller by `d` on every side.
    pub const fn inset(self, d: i32) -> Rect {
        Rect { x: self.x + d, y: self.y + d, w: self.w - 2 * d, h: self.h - 2 * d }
    }
}

/// The space between panes and around them, in pixels (the reference's `gap` and `padding`).
pub const GAP: i32 = 6;
pub const PAD: i32 = 6;
/// The panes' corner radius and the cross at the top right of one: its size, its distance from the top and from
/// the right edge.
pub const RADIUS: f32 = 10.0;
pub const CLOSE: i32 = 20;
const CLOSE_TOP: i32 = 7;
const CLOSE_RIGHT: i32 = 9;
/// What a split may leave a pane: no fewer columns and rows than this (the reference has no limit and scrolls;
/// axon refuses the split instead, ADR 0024).
pub const MIN_COLS: usize = 20;
pub const MIN_ROWS: usize = 5;

/// How the panes of a window are arranged (the reference's `data-layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    /// One pane, no frame.
    #[default]
    Single,
    /// One row of columns.
    Cols,
    /// One column of rows.
    Rows,
    /// The automatic grid.
    Grid,
}

/// Where a split goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// `Alt+\`: another column.
    Cols,
    /// `Alt+-`: another row.
    Rows,
    /// `Ctrl+Space`: to the right at first, then the grid.
    Auto,
}

/// Columns and rows of the track grid of `n` panes.
pub fn dims(kind: Kind, n: usize) -> (usize, usize) {
    let n = n.max(1);
    match kind {
        Kind::Single => (1, 1),
        Kind::Cols => (n, 1),
        Kind::Rows => (1, n),
        Kind::Grid => {
            // ceil(sqrt(n)) without floats.
            let cols = (1..=n).find(|c| c * c >= n).unwrap_or(1);
            (cols, n.div_ceil(cols))
        }
    }
}

/// The most panes a split lays out as a tree; one with more (a group of that many windows) is not laid out at all, a split
/// that would make one is refused like one with no room.
pub const MAX_LEAVES: usize = 32;
const MAX_NODES: usize = 2 * MAX_LEAVES - 1;
/// The weight every child of a container has until somebody resizes it.
const UNIT: u16 = 64;

/// The axis a boundary or a container runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Cols = 0,
    Rows = 1,
}

/// A node of the layout tree: a pane (`LEAF`), or a container that lays `kids` children side by side (`COLS`) or one
/// above the other (`ROWS`). `w` is the node's weight among its brothers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Node {
    pub dir: u8,
    pub kids: u8,
    pub w: u16,
}

const LEAF: u8 = 0;
const COLS: u8 = 1;
const ROWS: u8 = 2;

fn dir_of(a: Axis) -> u8 {
    if a == Axis::Cols { COLS } else { ROWS }
}

/// How the panes of a split are arranged as a tree, kept by the group whose windows the split shows (ADR 0045, ADR 0050).
/// The nodes are in preorder: a container is followed by its children, each with its own descendants. The panes are the
/// leaves, left to right, top to bottom in the order of the group's windows, so pane `i` is the `i`-th leaf. A node's share
/// of its container is its weight over the sum of its brothers'; the weights are the lengths in pixels when last set, so a
/// split nobody resized since is laid out to the pixel and a window resized afterwards keeps the proportions.
///
/// Every container is resized on its own: dragging the boundary between panes 1 and 2 of `[1,2][3,4]` leaves 3 and 4
/// alone, because they are in another container. `leaves == 0` (`EVEN`, the default) holds no tree: the layout is the
/// one `Kind` and the count of panes make (`Tracks::default_for`), every weight alike. A tree holds only for the count of
/// panes it was made for: another count now (a window joined or left the split by a drag, a menu, a close or an *Undo*) is
/// laid out as the default again, never by a shape that was for other panes, so no path that changes a group's members has
/// to know about it. The split itself is the exception: it puts the new pane into the tree (`split`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tracks {
    /// How many panes the nodes are for (0: no tree).
    pub leaves: u8,
    pub node: [Node; MAX_NODES],
}

impl Default for Tracks {
    fn default() -> Tracks {
        Tracks::EVEN
    }
}

/// Where every node of a tree is in a workspace.
struct Placed {
    rect: [Rect; MAX_NODES],
    /// The node of each pane.
    leaf: [u8; MAX_LEAVES],
    /// The container of each node and the node's place in it (a container is its own for the root).
    parent: [(u8, u8); MAX_NODES],
}

impl Tracks {
    /// No tree: the default arrangement of the count of panes.
    pub const EVEN: Tracks = Tracks { leaves: 0, node: [Node { dir: LEAF, kids: 0, w: 0 }; MAX_NODES] };

    /// Whether somebody made this arrangement (a split or a resize), as against the default.
    pub fn uneven(&self) -> bool {
        self.leaves != 0
    }

    fn push(&mut self, at: &mut usize, dir: u8, kids: usize) {
        self.node[*at] = Node { dir, kids: kids as u8, w: UNIT };
        *at += 1;
    }

    /// The arrangement `kind` makes of `n` panes, all weights alike: a row of columns, a column of rows, or the grid:
    /// rows of `ceil(sqrt(n))` columns, the last with what is left (a row with one pane is that pane).
    pub fn default_for(kind: Kind, n: usize) -> Tracks {
        let mut t = Tracks::EVEN;
        let n = n.clamp(1, MAX_LEAVES);
        t.leaves = n as u8;
        let mut at = 0;
        match (kind, n) {
            (_, 1) => t.push(&mut at, LEAF, 0),
            (Kind::Rows, _) => {
                t.push(&mut at, ROWS, n);
                (0..n).for_each(|_| t.push(&mut at, LEAF, 0));
            }
            (Kind::Grid, _) => {
                let (c, r) = dims(Kind::Grid, n);
                t.push(&mut at, ROWS, r);
                for row in 0..r {
                    let k = c.min(n - row * c);
                    if k > 1 {
                        t.push(&mut at, COLS, k);
                    }
                    (0..k).for_each(|_| t.push(&mut at, LEAF, 0));
                }
            }
            _ => {
                t.push(&mut at, COLS, n);
                (0..n).for_each(|_| t.push(&mut at, LEAF, 0));
            }
        }
        t
    }

    /// The tree to lay `n` panes out by: this one when it is for `n`, else the default of `kind`.
    fn resolved(&self, kind: Kind, n: usize) -> Tracks {
        if self.leaves as usize == n && n >= 2 { *self } else { Tracks::default_for(kind, n) }
    }

    /// The index after the subtree that starts at node `i`.
    fn end(&self, i: usize) -> usize {
        let mut c = i + 1;
        for _ in 0..self.node[i].kids {
            c = self.end(c);
        }
        c
    }

    /// The node of child `k` of container `i`.
    fn kid(&self, i: usize, k: usize) -> usize {
        let mut c = i + 1;
        for _ in 0..k {
            c = self.end(c);
        }
        c
    }

    fn lay(&self, i: usize, r: Rect, p: &mut Placed, nleaf: &mut usize) -> usize {
        p.rect[i] = r;
        let nd = self.node[i];
        if nd.dir == LEAF {
            p.leaf[*nleaf] = i as u8;
            *nleaf += 1;
            return i + 1;
        }
        let kids = nd.kids as usize;
        let cols = nd.dir == COLS;
        let avail = (if cols { r.w } else { r.h }) - (kids as i32 - 1) * GAP;
        let mut idx = [0usize; MAX_LEAVES];
        let mut c = i + 1;
        for slot in idx.iter_mut().take(kids) {
            *slot = c;
            c = self.end(c);
        }
        let weight = |k: usize| self.node[idx[k]].w.max(1) as i64;
        let total: i64 = (0..kids).map(weight).sum();
        let mut before = 0i64;
        for k in 0..kids {
            let (a, b) = ((avail as i64 * before / total) as i32, (avail as i64 * (before + weight(k)) / total) as i32);
            before += weight(k);
            let o = k as i32 * GAP;
            let cr = if cols { Rect::new(r.x + o + a, r.y, b - a, r.h) } else { Rect::new(r.x, r.y + o + a, r.w, b - a) };
            p.parent[idx[k]] = (i as u8, k as u8);
            self.lay(idx[k], cr, p, nleaf);
        }
        c
    }

    fn place(&self, area: Rect) -> Placed {
        let mut p = Placed { rect: [Rect::new(0, 0, 0, 0); MAX_NODES], leaf: [0; MAX_LEAVES], parent: [(0, 0); MAX_NODES] };
        let mut nleaf = 0;
        self.lay(0, area.inset(PAD), &mut p, &mut nleaf);
        p
    }

    /// The least node `i` may be along `a`, with `min` pixels for a pane: containers along `a` add their children and
    /// the gaps, the others take their widest need.
    fn minlen(&self, i: usize, a: Axis, min: i32) -> i32 {
        let nd = self.node[i];
        if nd.dir == LEAF {
            return min;
        }
        let kids = (0..nd.kids as usize).map(|k| self.minlen(self.kid(i, k), a, min));
        if nd.dir == dir_of(a) { kids.sum::<i32>() + (nd.kids as i32 - 1) * GAP } else { kids.max().unwrap_or(min) }
    }

    /// The node of pane `i`.
    fn leaf_node(&self, i: usize) -> Option<usize> {
        (0..self.node_count()).filter(|&k| self.node[k].dir == LEAF).nth(i)
    }

    fn node_count(&self) -> usize {
        self.end(0)
    }

    fn set_weights(&mut self, i: usize, lens: &[i32]) {
        for (k, &l) in lens.iter().enumerate() {
            let c = self.kid(i, k);
            self.node[c].w = l.clamp(1, u16::MAX as i32) as u16;
        }
    }

    /// Whether the children of container `i` all weigh the same.
    fn alike(&self, i: usize) -> bool {
        let w0 = self.node[i + 1].w;
        (0..self.node[i].kids as usize).all(|k| self.node[self.kid(i, k)].w == w0)
    }

    /// Makes room for `by` nodes at `at`.
    fn open(&mut self, at: usize, by: usize) {
        let end = self.node_count();
        self.node.copy_within(at..end, at + by);
    }

    /// Splits pane `i` of `n` along `axis`, as `kind` laid them out until now: the new pane follows it (it is pane `i + 1`)
    /// and takes half of its room, the others keep theirs (all brothers alike stay alike). A pane in a container along
    /// `axis` gets a brother; one in a container the other way is replaced by a container of itself and the new one.
    /// False (nothing changes) when there is no such pane or the split already has the most panes.
    pub fn split(&mut self, kind: Kind, n: usize, i: usize, axis: Axis) -> bool {
        let mut t = self.resolved(kind, n);
        if n >= MAX_LEAVES || i >= n || t.node_count() > MAX_NODES - 2 {
            return false;
        }
        let Some(li) = t.leaf_node(i) else { return false };
        let dir = dir_of(axis);
        let parent = if n > 1 { t.parent_of(li) } else { None };
        match parent {
            Some(par) if t.node[par].dir == dir => {
                t.open(li + 1, 1);
                let w = t.node[li].w;
                let like = t.alike(par);
                let half = if like { w } else { (w / 2).max(1) };
                t.node[li].w = if like { w } else { (w - w / 2).max(1) };
                t.node[li + 1] = Node { dir: LEAF, kids: 0, w: half };
                t.node[par].kids += 1;
            }
            _ => {
                t.open(li + 1, 2);
                let w = t.node[li].w;
                t.node[li] = Node { dir, kids: 2, w };
                t.node[li + 1] = Node { dir: LEAF, kids: 0, w: UNIT };
                t.node[li + 2] = Node { dir: LEAF, kids: 0, w: UNIT };
            }
        }
        t.leaves = (n + 1) as u8;
        *self = t;
        true
    }

    /// The container of node `i`.
    fn parent_of(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|&c| self.node[c].dir != LEAF && i < self.end(c))
    }

    /// Whether the tree is what `kind` makes of `n` panes: kept as the default then, so it follows the shape the kind
    /// gives when panes come and go.
    pub fn normalize(&mut self, kind: Kind, n: usize) {
        if *self == Tracks::default_for(kind, n) {
            *self = Tracks::EVEN;
        }
    }

    /// Gives every brother of the same container the same weight again, in the whole split (`Alt+=`).
    pub fn even_all(&mut self, kind: Kind, n: usize) {
        let mut t = self.resolved(kind, n);
        for i in 0..t.node_count() {
            if t.node[i].dir != LEAF {
                for k in 0..t.node[i].kids as usize {
                    let c = t.kid(i, k);
                    t.node[c].w = UNIT;
                }
            }
        }
        *self = Tracks::EVEN;
        if t != Tracks::default_for(kind, n) {
            *self = t;
        }
    }

    /// Gives the children of the container at boundary `e` the same weight again (a double click on a gap). False
    /// when there is no such boundary or they were alike already.
    pub fn even_edge(&mut self, kind: Kind, n: usize, e: Edge) -> bool {
        let mut t = self.resolved(kind, n);
        let i = e.node as usize;
        if n < 2 || i >= t.node_count() || t.node[i].dir == LEAF || t.alike(i) {
            return false;
        }
        for k in 0..t.node[i].kids as usize {
            let c = t.kid(i, k);
            t.node[c].w = UNIT;
        }
        *self = t;
        self.normalize(kind, n);
        true
    }

    /// The tree as text for the session file: its nodes in order, `l64` a pane, `c64:2` a container of columns with two
    /// children, `r64:3` one of rows, the number each node's weight. Nothing for a split with no tree of its own.
    pub fn write(&self, out: &mut String) {
        use std::fmt::Write;
        if self.leaves == 0 {
            return;
        }
        for (i, nd) in self.node.iter().enumerate().take(self.node_count()) {
            let _ = match nd.dir {
                LEAF => write!(out, "{}l{}", if i == 0 { "" } else { "," }, nd.w),
                COLS => write!(out, "{}c{}:{}", if i == 0 { "" } else { "," }, nd.w, nd.kids),
                _ => write!(out, "{}r{}:{}", if i == 0 { "" } else { "," }, nd.w, nd.kids),
            };
        }
    }

    /// The tree `write` made; None when the text is not one (a container with fewer than two children, more panes than
    /// `MAX_LEAVES`, a weight of 0, anything left over): the split is then the default.
    pub fn read(text: &str) -> Option<Tracks> {
        let mut t = Tracks::EVEN;
        let (mut leaves, mut open) = (0usize, 1usize);
        for (at, tok) in text.split(',').enumerate() {
            if open == 0 || at >= MAX_NODES {
                return None;
            }
            let (dir, rest) = match tok.as_bytes().first()? {
                b'l' => (LEAF, &tok[1..]),
                b'c' => (COLS, &tok[1..]),
                b'r' => (ROWS, &tok[1..]),
                _ => return None,
            };
            let (w, kids) = match dir {
                LEAF => (rest.parse::<u16>().ok()?, 0u8),
                _ => {
                    let (w, k) = rest.split_once(':')?;
                    (w.parse::<u16>().ok()?, k.parse::<u8>().ok()?)
                }
            };
            if w == 0 || (dir != LEAF && !(2..=MAX_LEAVES as u8).contains(&kids)) {
                return None;
            }
            t.node[at] = Node { dir, kids, w };
            open = open - 1 + kids as usize;
            leaves += (dir == LEAF) as usize;
            if leaves > MAX_LEAVES {
                return None;
            }
        }
        (open == 0 && leaves >= 2).then(|| {
            t.leaves = leaves as u8;
            t
        })
    }
}

/// The rectangle of pane `i` of `n` in the workspace `area`, laid out by `t`. One pane is the whole `area`.
pub fn rect(kind: Kind, n: usize, i: usize, area: Rect, t: &Tracks) -> Rect {
    if n <= 1 || kind == Kind::Single || n > MAX_LEAVES || i >= n {
        return area;
    }
    let tr = t.resolved(kind, n);
    let p = tr.place(area);
    p.rect[p.leaf[i] as usize]
}

/// The pane under window pixel `(x, y)`, if any: the gaps and the padding belong to none.
pub fn at(kind: Kind, n: usize, area: Rect, t: &Tracks, x: f32, y: f32) -> Option<usize> {
    (0..n).find(|&i| rect(kind, n, i, area, t).contains(x, y))
}

/// A boundary of a split: the gap after child `k` of container `node`, between it and child `k + 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub axis: Axis,
    pub node: u8,
    pub k: u8,
}

impl Tracks {
    /// The gap of boundary `e`, in window pixels, for the tree of `kind` x `n`.
    fn gap(&self, kind: Kind, n: usize, area: Rect, e: Edge) -> Option<Rect> {
        let t = self.resolved(kind, n);
        let i = e.node as usize;
        if n < 2 || kind == Kind::Single || n > MAX_LEAVES || i >= t.node_count() || t.node[i].dir != dir_of(e.axis) || e.k + 1 >= t.node[i].kids {
            return None;
        }
        let p = t.place(area);
        let (c, r) = (p.rect[t.kid(i, e.k as usize)], p.rect[i]);
        Some(if e.axis == Axis::Cols { Rect::new(c.x2(), r.y, GAP, r.h) } else { Rect::new(r.x, c.y2(), r.w, GAP) })
    }
}

/// The boundary whose gap is under window pixel `(x, y)`: a gap between two panes, not the padding round them, not a pane.
pub fn edge_at(kind: Kind, n: usize, area: Rect, t: &Tracks, x: f32, y: f32) -> Option<Edge> {
    if n <= 1 || kind == Kind::Single || n > MAX_LEAVES || !area.inset(PAD).contains(x, y) {
        return None;
    }
    let tr = t.resolved(kind, n);
    (0..tr.node_count()).filter(|&i| tr.node[i].dir != LEAF).find_map(|i| {
        let axis = if tr.node[i].dir == COLS { Axis::Cols } else { Axis::Rows };
        (0..tr.node[i].kids - 1).find_map(|k| {
            let e = Edge { axis, node: i as u8, k };
            t.gap(kind, n, area, e).filter(|g| g.contains(x, y)).map(|_| e)
        })
    })
}

/// Where the gap of boundary `e` starts along its axis, in window pixels (the first pixel after the child before it).
/// None when the split has no such boundary (any more: a window left it).
pub fn edge_pos(kind: Kind, n: usize, area: Rect, t: &Tracks, e: Edge) -> Option<i32> {
    let g = t.gap(kind, n, area, e)?;
    Some(if e.axis == Axis::Cols { g.x } else { g.y })
}

/// The line boundary `e` is drawn as while the pointer is on it or drags it: 2 px down the middle of its gap, as long
/// as the container it divides. None when the split has no such boundary.
pub fn edge_line(kind: Kind, n: usize, area: Rect, t: &Tracks, e: Edge) -> Option<Rect> {
    let g = t.gap(kind, n, area, e)?;
    Some(if e.axis == Axis::Cols { Rect::new(g.x + GAP / 2 - 1, g.y, 2, g.h) } else { Rect::new(g.x, g.y + GAP / 2 - 1, g.w, 2) })
}

/// The axes the split has: columns, and rows, as the number of children of the container with the most (1: none).
pub fn dims_of(kind: Kind, n: usize, t: &Tracks) -> (usize, usize) {
    let tr = t.resolved(kind, n);
    let most = |d: u8| (0..tr.node_count()).filter(|&i| tr.node[i].dir == d).map(|i| tr.node[i].kids as usize).max().unwrap_or(1);
    if n < 2 { (1, 1) } else { (most(COLS), most(ROWS)) }
}

/// Moves boundary `e` so that its gap starts at window pixel `to` along its axis, as far as the two children either side
/// keep `min` pixels along it for each pane (or what they have, when that is less already). The other children of the
/// container keep their size, and every other container is left alone. Returns whether a size changed.
pub fn drag(t: &mut Tracks, kind: Kind, n: usize, area: Rect, e: Edge, to: i32, min: i32) -> bool {
    let Some(_) = t.gap(kind, n, area, e) else { return false };
    let mut tr = t.resolved(kind, n);
    let (i, k) = (e.node as usize, e.k as usize);
    let p = tr.place(area);
    let along = |r: Rect| if e.axis == Axis::Cols { r.w } else { r.h };
    let kids = tr.node[i].kids as usize;
    let mut lens = [0; MAX_LEAVES];
    for (j, l) in lens.iter_mut().enumerate().take(kids) {
        *l = along(p.rect[tr.kid(i, j)]);
    }
    let (a, b) = (lens[k], lens[k + 1]);
    let (m0, m1) = (tr.minlen(tr.kid(i, k), e.axis, min), tr.minlen(tr.kid(i, k + 1), e.axis, min));
    let (lo, hi) = (m0.min(a), a + b - m1.min(b));
    let r0 = p.rect[tr.kid(i, k)];
    let start = if e.axis == Axis::Cols { r0.x } else { r0.y };
    let a2 = (to - start).clamp(lo, hi.max(lo));
    if a2 == a {
        return false;
    }
    (lens[k], lens[k + 1]) = (a2, a + b - a2);
    tr.set_weights(i, &lens[..kids]);
    tr.leaves = n as u8;
    *t = tr;
    true
}

/// The step of `grow`: a twentieth of what the container shares.
pub const STEP_DIV: i32 = 20;

/// Makes pane `i` longer along axis `a` by a step (`dir` 1) or shorter (`dir` -1): the nearest container around it that
/// runs along `a` gives its child with the pane that room, or takes it from it, from its brothers in proportion to what each
/// has above `min` pixels. Nothing goes below `min` that was not below it already. Returns whether a size changed (not
/// when no container around the pane runs along `a`, or nothing can give).
#[allow(clippy::too_many_arguments)]
pub fn grow(t: &mut Tracks, kind: Kind, n: usize, i: usize, area: Rect, a: Axis, dir: i32, min: i32) -> bool {
    if n <= 1 || kind == Kind::Single || n > MAX_LEAVES || i >= n {
        return false;
    }
    let mut tr = t.resolved(kind, n);
    let p = tr.place(area);
    let mut cur = p.leaf[i] as usize;
    let (par, k) = loop {
        if cur == 0 {
            return false; // no container along this axis: nothing beside the pane to take from
        }
        let (par, k) = p.parent[cur];
        if tr.node[par as usize].dir == dir_of(a) {
            break (par as usize, k as usize);
        }
        cur = par as usize;
    };
    let count = tr.node[par].kids as usize;
    let along = |r: Rect| if a == Axis::Cols { r.w } else { r.h };
    let mut lens = [0; MAX_LEAVES];
    let mut floors = [0; MAX_LEAVES];
    for j in 0..count {
        let c = tr.kid(par, j);
        lens[j] = along(p.rect[c]);
        floors[j] = lens[j].min(tr.minlen(c, a, min));
    }
    let avail: i32 = lens[..count].iter().sum();
    let mine = lens[k];
    let rest = avail - mine;
    let rest_floor: i32 = (0..count).filter(|&j| j != k).map(|j| floors[j]).sum();
    let step = (avail / STEP_DIV).max(1) * dir.signum();
    let target = (mine + step).clamp(floors[k], (avail - rest_floor).max(floors[k]));
    if target == mine || mine <= 0 {
        return false;
    }
    // The brothers share what is left above their floors in proportion to what they had above them (evenly when none
    // had any).
    let (spare, spare2) = (rest - rest_floor, avail - target - rest_floor);
    let mut new = [0; MAX_LEAVES];
    for j in 0..count {
        new[j] = if j == k {
            target
        } else if spare > 0 {
            floors[j] + ((lens[j] - floors[j]) as i64 * spare2 as i64 / spare as i64) as i32
        } else {
            floors[j] + (spare2 as i64 / (count as i64 - 1)) as i32
        };
    }
    // What the divisions rounded away goes to the pane itself, so the children fill the container exactly.
    new[k] += avail - new[..count].iter().sum::<i32>();
    tr.set_weights(par, &new[..count]);
    tr.leaves = n as u8;
    *t = tr;
    true
}


/// The layout after a split in direction `dir` of a window that had `n` panes (the reference's `split`):
/// the first split picks the direction; later, the same direction keeps the layout and a different one
/// makes the grid.
pub fn after_split(kind: Kind, n: usize, dir: Dir) -> Kind {
    if n <= 1 {
        return if dir == Dir::Rows { Kind::Rows } else { Kind::Cols };
    }
    match (kind, dir) {
        (Kind::Cols, Dir::Cols) | (Kind::Rows, Dir::Rows) | (Kind::Grid, Dir::Auto) => kind,
        _ => Kind::Grid,
    }
}

/// The layout once a pane has gone and `n` are left: one pane is `Single`; a grid of two is just two columns.
pub fn after_remove(kind: Kind, n: usize) -> Kind {
    match (kind, n) {
        (_, 0 | 1) => Kind::Single,
        (Kind::Grid, 2) => Kind::Cols,
        (k, _) => k,
    }
}

/// The layout `n` panes have when what holds them (a group, ADR 0034) only remembers the last choice: one is
/// `Single`, and two or more never are (two columns, then the automatic grid), whatever was remembered.
pub fn fit_kind(kind: Kind, n: usize) -> Kind {
    match (kind, n) {
        (_, 0 | 1) => Kind::Single,
        (Kind::Single, 2) => Kind::Cols,
        (Kind::Single, _) => Kind::Grid,
        (k, _) => k,
    }
}

/// The pane `d` places (-1, +1) from `i` among `n`, wrapping round.
pub fn cycle(i: usize, n: usize, d: i32) -> usize {
    if n == 0 {
        return 0;
    }
    (i as i64 + d as i64).rem_euclid(n as i64) as usize
}

/// The pane that takes the focus when pane `i` closes: the one before it, or the first (the reference's
/// `panes[max(0, i - 1)]`, an index into the panes that are left).
pub fn focus_after_remove(i: usize) -> usize {
    i.saturating_sub(1)
}

/// Whether every pane of `n` in the layout `kind` is at least `min_w` x `min_h` pixels in `area`.
pub fn fits(kind: Kind, n: usize, area: Rect, t: &Tracks, min_w: i32, min_h: i32) -> bool {
    (0..n).all(|i| {
        let r = rect(kind, n, i, area, t);
        r.w >= min_w && r.h >= min_h
    })
}

/// The cross at the top right of a pane's box `r`.
pub fn close_box(r: Rect) -> Rect {
    Rect::new(r.x2() - CLOSE_RIGHT - CLOSE, r.y + CLOSE_TOP, CLOSE, CLOSE)
}

/// A pane's text grid: where column 0 of row 0 starts, and how many columns and rows fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Grid {
    pub x: i32,
    pub y: i32,
    pub cols: usize,
    pub rows: usize,
}

/// The grid of a pane in the box `r`, `(left, top, right, bottom)` pixels of margin, for cells `cw` x `ch`: at
/// least 2 x 2 whatever the room (a terminal cannot be smaller).
pub fn grid(r: Rect, (ml, mt, mr, mb): (i32, i32, i32, i32), cw: u32, ch: u32) -> Grid {
    let cols = ((r.w - ml - mr).max(0) as u32 / cw.max(1)).max(2) as usize;
    let rows = ((r.h - mt - mb).max(0) as u32 / ch.max(1)).max(2) as usize;
    Grid { x: r.x + ml, y: r.y + mt, cols, rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVEN: Tracks = Tracks::EVEN;

    const AREA: Rect = Rect::new(220, 42, 680, 550);

    fn all(kind: Kind, n: usize) -> Vec<Rect> {
        (0..n).map(|i| rect(kind, n, i, AREA, &EVEN)).collect()
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x2() && b.x < a.x2() && a.y < b.y2() && b.y < a.y2()
    }

    #[test]
    fn a_remembered_layout_always_fits_the_count() {
        assert_eq!(fit_kind(Kind::Grid, 1), Kind::Single);
        assert_eq!(fit_kind(Kind::Cols, 0), Kind::Single);
        assert_eq!(fit_kind(Kind::Single, 2), Kind::Cols);
        assert_eq!(fit_kind(Kind::Single, 3), Kind::Grid);
        assert_eq!(fit_kind(Kind::Single, 9), Kind::Grid);
        // A real choice is kept.
        assert_eq!(fit_kind(Kind::Rows, 4), Kind::Rows);
        assert_eq!(fit_kind(Kind::Cols, 3), Kind::Cols);
        // Whatever it returns for two or more panes can be laid out without overlap.
        for n in 2..=8 {
            let rs: Vec<Rect> = (0..n).map(|i| rect(fit_kind(Kind::Single, n), n, i, AREA, &EVEN)).collect();
            assert!(rs.iter().enumerate().all(|(i, a)| rs.iter().skip(i + 1).all(|b| !overlap(*a, *b))), "n = {n}");
        }
    }

    #[test]
    fn one_pane_is_the_whole_workspace_with_no_frame() {
        assert_eq!(rect(Kind::Single, 1, 0, AREA, &EVEN), AREA);
        // Even a stale layout kind cannot frame a single pane.
        assert_eq!(rect(Kind::Grid, 1, 0, AREA, &EVEN), AREA);
        assert_eq!(rect(Kind::Cols, 1, 0, AREA, &EVEN), AREA);
    }

    #[test]
    fn the_automatic_grid_has_ceil_sqrt_columns_and_the_rows_that_follow() {
        let want = [(1, 1, 1), (2, 2, 1), (3, 2, 2), (4, 2, 2), (5, 3, 2), (6, 3, 2), (7, 3, 3), (9, 3, 3), (10, 4, 3), (12, 4, 3), (13, 4, 4), (17, 5, 4)];
        for (n, c, r) in want {
            let k = if n == 1 { Kind::Single } else { Kind::Grid };
            assert_eq!(dims(k, n), (c, r), "n = {n}");
        }
        assert_eq!(dims(Kind::Cols, 5), (5, 1));
        assert_eq!(dims(Kind::Rows, 5), (1, 5));
    }

    #[test]
    fn rectangles_never_overlap_and_stay_inside_the_padding_for_every_count_and_layout() {
        for kind in [Kind::Cols, Kind::Rows, Kind::Grid] {
            for n in 2..=12 {
                let rs = all(kind, n);
                let inner = AREA.inset(PAD);
                for (i, r) in rs.iter().enumerate() {
                    assert!(r.w > 0 && r.h > 0, "{kind:?} {n} #{i}: {r:?}");
                    assert!(r.x >= inner.x && r.y >= inner.y && r.x2() <= inner.x2() && r.y2() <= inner.y2(), "{kind:?} {n} #{i}: {r:?}");
                    for (j, s) in rs.iter().enumerate().skip(i + 1) {
                        assert!(!overlap(*r, *s), "{kind:?} {n}: #{i} {r:?} overlaps #{j} {s:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn panes_fill_the_padded_area_exactly_and_are_a_gap_apart() {
        let inner = AREA.inset(PAD);
        // Columns: the first starts at the padding, the last ends at the padding, neighbours are a gap apart.
        for n in 2..=12 {
            let rs = all(Kind::Cols, n);
            assert_eq!(rs[0].x, inner.x);
            assert_eq!(rs[n - 1].x2(), inner.x2());
            for w in rs.windows(2) {
                assert_eq!(w[1].x - w[0].x2(), GAP);
                assert_eq!((w[0].y, w[0].h), (inner.y, inner.h));
            }
            // The widths differ by at most one pixel (the remainder is spread).
            let (lo, hi) = rs.iter().fold((i32::MAX, 0), |(lo, hi), r| (lo.min(r.w), hi.max(r.w)));
            assert!(hi - lo <= 1, "n = {n}: {lo}..{hi}");
            let rs = all(Kind::Rows, n);
            assert_eq!(rs[0].y, inner.y);
            assert_eq!(rs[n - 1].y2(), inner.y2());
            assert!(rs.windows(2).all(|w| w[1].y - w[0].y2() == GAP && w[0].x == inner.x && w[0].w == inner.w));
        }
    }

    #[test]
    fn a_grid_of_five_is_two_rows_the_last_with_what_is_left() {
        let rs = all(Kind::Grid, 5);
        let inner = AREA.inset(PAD);
        // Row 0: three panes, row 1: two, which share the whole width.
        assert_eq!(rs[0].y, rs[1].y);
        assert_eq!(rs[1].y, rs[2].y);
        assert_eq!(rs[3].y, rs[4].y);
        assert!(rs[3].y > rs[0].y2());
        assert_eq!((rs[3].x, rs[4].x2()), (inner.x, inner.x2()));
        assert_eq!(rs[4].x - rs[3].x2(), GAP);
        // And the grid of three: two on top, the last as wide as both.
        let rs = all(Kind::Grid, 3);
        assert_eq!((rs[2].x, rs[2].x2()), (inner.x, inner.x2()));
    }

    #[test]
    fn a_split_picks_the_direction_first_and_the_grid_when_directions_mix() {
        // From one pane: the direction asked for, and Ctrl+Space (auto) goes to the right.
        assert_eq!(after_split(Kind::Single, 1, Dir::Cols), Kind::Cols);
        assert_eq!(after_split(Kind::Single, 1, Dir::Rows), Kind::Rows);
        assert_eq!(after_split(Kind::Single, 1, Dir::Auto), Kind::Cols);
        // The same direction keeps it; a different one gives the grid.
        assert_eq!(after_split(Kind::Cols, 2, Dir::Cols), Kind::Cols);
        assert_eq!(after_split(Kind::Rows, 3, Dir::Rows), Kind::Rows);
        assert_eq!(after_split(Kind::Cols, 2, Dir::Rows), Kind::Grid);
        assert_eq!(after_split(Kind::Rows, 2, Dir::Cols), Kind::Grid);
        assert_eq!(after_split(Kind::Cols, 2, Dir::Auto), Kind::Grid);
        assert_eq!(after_split(Kind::Rows, 2, Dir::Auto), Kind::Grid);
        assert_eq!(after_split(Kind::Grid, 4, Dir::Auto), Kind::Grid);
        assert_eq!(after_split(Kind::Grid, 4, Dir::Cols), Kind::Grid);
        assert_eq!(after_split(Kind::Grid, 4, Dir::Rows), Kind::Grid);
        // Ctrl+Space over and over: one to the right, then the grid for good.
        let (mut kind, mut n) = (Kind::Single, 1);
        let mut seen = vec![];
        for _ in 0..6 {
            kind = after_split(kind, n, Dir::Auto);
            n += 1;
            seen.push(kind);
        }
        assert_eq!(seen, [Kind::Cols, Kind::Grid, Kind::Grid, Kind::Grid, Kind::Grid, Kind::Grid]);
    }

    #[test]
    fn closing_leaves_single_for_one_pane_and_columns_for_a_grid_of_two() {
        assert_eq!(after_remove(Kind::Cols, 1), Kind::Single);
        assert_eq!(after_remove(Kind::Grid, 1), Kind::Single);
        assert_eq!(after_remove(Kind::Grid, 2), Kind::Cols);
        assert_eq!(after_remove(Kind::Grid, 3), Kind::Grid);
        assert_eq!(after_remove(Kind::Rows, 2), Kind::Rows);
        assert_eq!(after_remove(Kind::Cols, 4), Kind::Cols);
    }

    #[test]
    fn cycling_wraps_both_ways_and_focus_goes_to_the_pane_before_the_closed_one() {
        assert_eq!(cycle(0, 3, 1), 1);
        assert_eq!(cycle(2, 3, 1), 0);
        assert_eq!(cycle(0, 3, -1), 2);
        assert_eq!(cycle(1, 3, -1), 0);
        assert_eq!(cycle(0, 1, 1), 0);
        assert_eq!(cycle(0, 0, 1), 0);
        assert_eq!(focus_after_remove(0), 0);
        assert_eq!(focus_after_remove(1), 0);
        assert_eq!(focus_after_remove(4), 3);
    }

    #[test]
    fn the_pane_under_a_point_is_found_and_the_gaps_belong_to_none() {
        let rs = all(Kind::Grid, 5);
        for (i, r) in rs.iter().enumerate() {
            assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, r.x as f32 + 1.0, r.y as f32 + 1.0), Some(i));
            assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, r.x2() as f32 - 0.5, r.y2() as f32 - 0.5), Some(i));
        }
        // The gap between two columns, the padding, and outside.
        let gap_x = rs[0].x2() as f32 + 2.0;
        assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, gap_x, rs[0].y as f32 + 5.0), None);
        assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, AREA.x as f32 + 2.0, AREA.y as f32 + 2.0), None);
        assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, 0.0, 0.0), None);
        // One pane: the whole workspace, padding included.
        assert_eq!(at(Kind::Single, 1, AREA, &EVEN, AREA.x as f32 + 1.0, AREA.y as f32 + 1.0), Some(0));
    }

    #[test]
    fn a_split_is_refused_when_a_pane_would_be_too_small() {
        let (min_w, min_h) = (200, 100);
        // 680 px: three columns of ~218 fit, four of ~162 do not.
        assert!(fits(Kind::Cols, 3, AREA, &EVEN, min_w, min_h));
        assert!(!fits(Kind::Cols, 4, AREA, &EVEN, min_w, min_h));
        // 550 px: five rows of ~100 do not fit with the gaps, four do.
        assert!(fits(Kind::Rows, 4, AREA, &EVEN, min_w, min_h));
        assert!(!fits(Kind::Rows, 6, AREA, &EVEN, min_w, min_h));
        // The grid: nine panes (3 x 3) fit, ten (4 x 3) do not.
        assert!(fits(Kind::Grid, 9, AREA, &EVEN, min_w, min_h));
        assert!(!fits(Kind::Grid, 10, AREA, &EVEN, min_w, min_h));
    }

    #[test]
    fn a_pane_of_exactly_the_minimum_is_allowed() {
        // The smallest pane of each layout is the limit: it fits at its own size and not a pixel more either way.
        for (kind, n) in [(Kind::Cols, 3), (Kind::Rows, 4), (Kind::Grid, 5), (Kind::Grid, 9)] {
            let min_w = (0..n).map(|i| rect(kind, n, i, AREA, &EVEN).w).min().unwrap();
            let min_h = (0..n).map(|i| rect(kind, n, i, AREA, &EVEN).h).min().unwrap();
            assert!(fits(kind, n, AREA, &EVEN, min_w, min_h), "{kind:?} {n}: exactly the smallest");
            assert!(!fits(kind, n, AREA, &EVEN, min_w + 1, min_h), "{kind:?} {n}: one pixel wider");
            assert!(!fits(kind, n, AREA, &EVEN, min_w, min_h + 1), "{kind:?} {n}: one pixel taller");
        }
    }

    #[test]
    fn the_cross_sits_at_the_top_right_inside_the_pane() {
        let r = rect(Kind::Cols, 2, 1, AREA, &EVEN);
        let b = close_box(r);
        assert_eq!((b.w, b.h), (CLOSE, CLOSE));
        assert_eq!((b.y - r.y, r.x2() - b.x2()), (7, 9));
        assert!(b.x > r.x && b.x2() < r.x2());
    }

    #[test]
    fn the_grid_of_a_pane_follows_its_margins_and_is_never_smaller_than_two_by_two() {
        let r = Rect::new(100, 50, 400, 300);
        let g = grid(r, (11, 7, 11, 7), 9, 19);
        assert_eq!((g.x, g.y), (111, 57));
        assert_eq!((g.cols, g.rows), ((400 - 22) / 9, (300 - 14) / 19));
        assert_eq!(grid(Rect::new(0, 0, 10, 10), (11, 7, 11, 7), 9, 19), Grid { x: 11, y: 7, cols: 2, rows: 2 });
    }

    /// The panes of `kind` x `n` laid out by `t`.
    fn sized(kind: Kind, n: usize, t: &Tracks) -> Vec<Rect> {
        (0..n).map(|i| rect(kind, n, i, AREA, t)).collect()
    }

    /// A split's panes stay inside the padding and apart, and with the gaps fill the padded area exactly.
    fn sound(kind: Kind, n: usize, t: &Tracks) {
        let rs = sized(kind, n, t);
        let inner = AREA.inset(PAD);
        for (i, r) in rs.iter().enumerate() {
            assert!(r.w > 0 && r.h > 0, "{kind:?} {n} #{i}: {r:?}");
            assert!(r.x >= inner.x && r.y >= inner.y && r.x2() <= inner.x2() && r.y2() <= inner.y2(), "{kind:?} {n} #{i}: {r:?}");
            for (j, s) in rs.iter().enumerate().skip(i + 1) {
                assert!(!overlap(*r, *s), "{kind:?} {n}: #{i} {r:?} overlaps #{j} {s:?}");
            }
        }
        // Every pixel of the padded area is a pane or a gap: the area of the panes plus the gaps' is the area's.
        let panes: i64 = rs.iter().map(|r| r.w as i64 * r.h as i64).sum();
        let tr = t.resolved(kind, n);
        let mut gaps = 0i64;
        for i in 0..tr.node_count() {
            if tr.node[i].dir != LEAF {
                let axis = if tr.node[i].dir == COLS { Axis::Cols } else { Axis::Rows };
                for k in 0..tr.node[i].kids - 1 {
                    let g = t.gap(kind, n, AREA, Edge { axis, node: i as u8, k }).unwrap();
                    gaps += g.w as i64 * g.h as i64;
                }
            }
        }
        assert_eq!(panes + gaps, inner.w as i64 * inner.h as i64, "{kind:?} {n}: the panes and the gaps fill the padded area");
    }

    /// `[1,2][3,4]`: a split of four made by splitting rows, then each of the rows.
    fn four() -> Tracks {
        let mut t = EVEN;
        assert!(t.split(Kind::Single, 1, 0, Axis::Rows));
        assert!(t.split(Kind::Rows, 2, 0, Axis::Cols));
        assert!(t.split(Kind::Rows, 3, 2, Axis::Cols));
        t
    }

    #[test]
    fn a_split_makes_a_tree_with_the_new_pane_after_the_one_it_splits() {
        let t = four();
        assert_eq!(t.leaves, 4);
        let rs = sized(Kind::Grid, 4, &t);
        // 1 and 2 on top, 3 and 4 below, the new pane always the next one.
        assert!(rs[0].x < rs[1].x && rs[0].y == rs[1].y && rs[2].x < rs[3].x && rs[2].y == rs[3].y && rs[2].y > rs[0].y2());
        sound(Kind::Grid, 4, &t);
        // The default grid of four is the same picture, so it is not kept as a tree of its own.
        let mut d = t;
        d.normalize(Kind::Grid, 4);
        assert_eq!(d, EVEN);
        assert_eq!(sized(Kind::Grid, 4, &EVEN), rs);
    }

    #[test]
    fn a_boundary_moves_only_the_panes_of_its_own_container() {
        let mut t = four();
        let before = sized(Kind::Grid, 4, &t);
        // The gap between 1 and 2 is the first container of columns: node 1 (node 0 is the rows).
        let e = Edge { axis: Axis::Cols, node: 1, k: 0 };
        let to = before[0].x2() + 80;
        assert!(drag(&mut t, Kind::Grid, 4, AREA, e, to, 50));
        let after = sized(Kind::Grid, 4, &t);
        assert_eq!(after[0].x2(), to);
        assert_eq!(after[1].x2(), before[1].x2());
        assert_eq!((after[2], after[3]), (before[2], before[3]), "the other row did not change");
        assert_eq!((after[0].y, after[0].h), (before[0].y, before[0].h), "nor did the heights");
        sound(Kind::Grid, 4, &t);
        // The second row has its own boundary, and moving it leaves the first alone.
        let e2 = Edge { axis: Axis::Cols, node: 4, k: 0 };
        assert!(drag(&mut t, Kind::Grid, 4, AREA, e2, before[2].x2() - 60, 50));
        let last = sized(Kind::Grid, 4, &t);
        assert_eq!((last[0], last[1]), (after[0], after[1]));
        assert_eq!(last[2].x2(), before[2].x2() - 60);
        sound(Kind::Grid, 4, &t);
    }

    #[test]
    fn a_pane_can_be_taller_without_its_neighbour_when_the_split_was_made_by_columns() {
        // Columns first, then each column split in rows: [1,3] and [2,4]; heights are per column.
        let mut t = EVEN;
        assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
        assert!(t.split(Kind::Cols, 2, 0, Axis::Rows));
        assert!(t.split(Kind::Cols, 3, 2, Axis::Rows));
        let before = sized(Kind::Grid, 4, &t);
        // Panes in order: the first column's two, then the second column's two.
        assert!(before[0].x == before[1].x && before[2].x == before[3].x && before[2].x > before[0].x2());
        let e = Edge { axis: Axis::Rows, node: 1, k: 0 };
        assert!(drag(&mut t, Kind::Grid, 4, AREA, e, before[0].y2() + 60, 50));
        let after = sized(Kind::Grid, 4, &t);
        assert_eq!(after[0].y2(), before[0].y2() + 60);
        assert_eq!((after[2], after[3]), (before[2], before[3]), "the other column's heights did not change");
        sound(Kind::Grid, 4, &t);
    }

    #[test]
    fn a_drag_keeps_the_minimum_of_the_panes_inside_a_child() {
        // [1,[2,3]] in columns: the second child is a column of two rows; along rows it needs two panes and a gap.
        let mut t = EVEN;
        assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
        assert!(t.split(Kind::Cols, 2, 1, Axis::Rows));
        let e = Edge { axis: Axis::Cols, node: 0, k: 0 };
        assert!(drag(&mut t, Kind::Cols, 3, AREA, e, AREA.x2() + 900, 50));
        assert!(sized(Kind::Cols, 3, &t)[1].w >= 50, "the container on the right keeps the width of a pane");
        assert_eq!(t.minlen(t.kid(0, 1), Axis::Rows, 50), 50 * 2 + GAP, "two rows and the gap between them");
        assert_eq!(t.minlen(t.kid(0, 1), Axis::Cols, 50), 50, "a column of rows is as wide as one pane");
        sound(Kind::Cols, 3, &t);
    }

    #[test]
    fn splitting_a_pane_of_columns_the_same_way_adds_a_brother_and_the_other_way_a_container() {
        let mut t = EVEN;
        assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
        assert!(t.split(Kind::Cols, 2, 0, Axis::Cols));
        assert_eq!(t.node_count(), 4, "one container with three panes");
        assert_eq!(t.node[0].kids, 3);
        assert!(t.split(Kind::Cols, 3, 1, Axis::Rows));
        assert_eq!(t.leaves, 4);
        assert_eq!(t.node_count(), 6, "a container of three: one pane, a container of two, one pane");
        // Alike brothers stay alike: columns that nobody resized stay even.
        let rs = sized(Kind::Cols, 4, &t);
        let (a, b) = (rs[0].w, rs[3].w);
        assert!((a - b).abs() <= 1 && (rs[1].w - a).abs() <= 1, "{rs:?}");
        sound(Kind::Cols, 4, &t);
        // Resized columns: the new pane takes half of the one it splits, the others keep their size.
        let mut t = EVEN;
        assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
        let e = Edge { axis: Axis::Cols, node: 0, k: 0 };
        assert!(drag(&mut t, Kind::Cols, 2, AREA, e, AREA.x + 100, 50));
        let before = sized(Kind::Cols, 2, &t);
        assert!(t.split(Kind::Cols, 2, 1, Axis::Cols));
        let after = sized(Kind::Cols, 3, &t);
        // The new gap takes a few pixels from everybody: the first pane keeps its share to within them.
        assert!((after[0].w - before[0].w).abs() <= GAP, "{after:?} {before:?}");
        assert!((after[1].w + GAP + after[2].w - before[1].w).abs() <= 1 && (after[1].w - after[2].w).abs() <= GAP + 1);
    }

    #[test]
    fn a_split_stops_at_the_most_panes() {
        let mut t = Tracks::default_for(Kind::Cols, MAX_LEAVES);
        assert!(!t.split(Kind::Cols, MAX_LEAVES, 0, Axis::Rows));
        assert!(!EVEN.clone().split(Kind::Cols, 3, 3, Axis::Cols), "there is no pane 3 of 3");
        for n in 2..=MAX_LEAVES {
            sound(Kind::Grid, n, &EVEN);
        }
        assert_eq!(t.leaves as usize, MAX_LEAVES);
        t.normalize(Kind::Cols, MAX_LEAVES);
        assert_eq!(t, EVEN);
    }

    #[test]
    fn the_default_of_each_kind_is_laid_out_without_overlap_for_every_count() {
        for kind in [Kind::Cols, Kind::Rows, Kind::Grid] {
            for n in 2..=12 {
                sound(kind, n, &EVEN);
            }
        }
        // The old even layouts, to the pixel: columns and rows share their axis with the remainder spread.
        let rs = sized(Kind::Cols, 3, &EVEN);
        assert_eq!(rs.iter().map(|r| r.w).sum::<i32>() + 2 * GAP, AREA.inset(PAD).w);
    }

    #[test]
    fn a_tree_for_another_count_is_the_default() {
        let t = four();
        assert_eq!(sized(Kind::Grid, 5, &t), sized(Kind::Grid, 5, &EVEN), "a window joined");
        assert_eq!(sized(Kind::Grid, 3, &t), sized(Kind::Grid, 3, &EVEN), "a window left");
    }

    #[test]
    fn the_gap_under_the_pointer_is_its_boundary() {
        let t = four();
        let rs = sized(Kind::Grid, 4, &t);
        let top = rs[0];
        let gx = top.x2() as f32 + 2.0;
        assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, gx, top.y as f32 + 5.0), Some(Edge { axis: Axis::Cols, node: 1, k: 0 }));
        let low = rs[2];
        assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, low.x2() as f32 + 2.0, low.y as f32 + 5.0), Some(Edge { axis: Axis::Cols, node: 4, k: 0 }));
        // Between the rows, the whole width.
        let gy = top.y2() as f32 + 2.0;
        assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, top.x as f32 + 5.0, gy), Some(Edge { axis: Axis::Rows, node: 0, k: 0 }));
        // A pane, the padding, outside, a split of one.
        assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, top.x as f32 + 5.0, top.y as f32 + 5.0), None);
        assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, AREA.x as f32 + 2.0, AREA.y as f32 + 2.0), None);
        assert_eq!(edge_at(Kind::Single, 1, AREA, &EVEN, gx, gy), None);
        // The line lies down the middle of the gap, as long as the container, and the position is where the gap starts.
        let e = Edge { axis: Axis::Cols, node: 1, k: 0 };
        let l = edge_line(Kind::Grid, 4, AREA, &t, e).unwrap();
        assert_eq!((l.w, l.y, l.h), (2, top.y, top.h));
        assert_eq!(edge_pos(Kind::Grid, 4, AREA, &t, e), Some(top.x2()));
        assert_eq!(edge_pos(Kind::Grid, 4, AREA, &t, Edge { axis: Axis::Cols, node: 1, k: 1 }), None, "no boundary after the last");
        assert_eq!(edge_pos(Kind::Grid, 4, AREA, &t, Edge { axis: Axis::Rows, node: 1, k: 0 }), None, "node 1 is a container of columns");
    }

    #[test]
    fn growing_a_pane_takes_from_the_brothers_of_the_nearest_container_along_the_axis() {
        let mut t = four();
        let before = sized(Kind::Grid, 4, &t);
        // Wider: inside its own row only.
        assert!(grow(&mut t, Kind::Grid, 4, 0, AREA, Axis::Cols, 1, 50));
        let a = sized(Kind::Grid, 4, &t);
        assert!(a[0].w > before[0].w && a[1].w < before[1].w);
        assert_eq!((a[2], a[3]), (before[2], before[3]));
        // Taller: the rows are the root container, so the first row grows and the second shrinks.
        assert!(grow(&mut t, Kind::Grid, 4, 0, AREA, Axis::Rows, 1, 50));
        let b = sized(Kind::Grid, 4, &t);
        assert!(b[0].h > a[0].h && b[2].h < a[2].h && b[1].h == b[0].h);
        sound(Kind::Grid, 4, &t);
        // Nothing beside a pane along an axis its containers do not run on: one column of rows has no columns.
        let mut r = EVEN;
        assert!(!grow(&mut r, Kind::Rows, 3, 1, AREA, Axis::Cols, 1, 50));
        // Never below the minimum.
        let mut t = four();
        for _ in 0..100 {
            grow(&mut t, Kind::Grid, 4, 0, AREA, Axis::Cols, -1, 50);
        }
        assert!(sized(Kind::Grid, 4, &t)[0].w >= 50);
        sound(Kind::Grid, 4, &t);
    }

    #[test]
    fn evening_gives_the_weights_back() {
        let mut t = four();
        let e = Edge { axis: Axis::Cols, node: 1, k: 0 };
        assert!(!t.even_edge(Kind::Grid, 4, e), "alike already (and it is the default)");
        assert!(drag(&mut t, Kind::Grid, 4, AREA, e, AREA.x + 100, 50));
        assert!(t.uneven());
        let rs = sized(Kind::Grid, 4, &t);
        assert!(t.even_edge(Kind::Grid, 4, e));
        assert_eq!(t, EVEN, "the tree is the default again");
        assert_ne!(sized(Kind::Grid, 4, &t)[0], rs[0]);
        // All of it at once.
        let mut t = four();
        assert!(drag(&mut t, Kind::Grid, 4, AREA, e, AREA.x + 100, 50));
        assert!(drag(&mut t, Kind::Grid, 4, AREA, Edge { axis: Axis::Rows, node: 0, k: 0 }, AREA.y + 100, 50));
        t.even_all(Kind::Grid, 4);
        assert_eq!(t, EVEN);
        // A tree that is not the default keeps its shape.
        let mut t = Tracks::EVEN;
        assert!(t.split(Kind::Single, 1, 0, Axis::Rows));
        assert!(t.split(Kind::Rows, 2, 0, Axis::Cols));
        t.even_all(Kind::Rows, 3);
        assert!(t.uneven());
    }

    #[test]
    fn a_tree_is_written_and_read_back_and_a_bad_text_is_none() {
        let mut t = four();
        assert!(drag(&mut t, Kind::Grid, 4, AREA, Edge { axis: Axis::Cols, node: 1, k: 0 }, AREA.x + 120, 50));
        let mut s = String::new();
        t.write(&mut s);
        assert_eq!(Tracks::read(&s), Some(t), "{s}");
        let mut none = String::new();
        EVEN.write(&mut none);
        assert_eq!(none, "");
        for bad in ["", "l5", "c5:2,l1", "c5:1,l1", "c5:2,l1,l1,l1", "c0:2,l1,l1", "x1", "c5:2,l1,l", "r5:2,l1,c5:2,l1", "c5:99,l1"] {
            assert_eq!(Tracks::read(bad), None, "{bad:?}");
        }
        assert!(Tracks::read("c5:2,l1,r7:2,l3,l4").is_some());
    }

    #[test]
    fn many_splits_drags_and_steps_keep_every_layout_sound() {
        // A little pseudo-random walk over every operation: the panes never overlap and always fill the area.
        let mut x = 0x2545_f491u32;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        for _ in 0..40 {
            let (mut kind, mut n, mut t) = (Kind::Single, 1usize, EVEN);
            for _ in 0..60 {
                match next() % 5 {
                    0 | 1 if n < 9 => {
                        let axis = if next() % 2 == 0 { Axis::Cols } else { Axis::Rows };
                        let i = next() as usize % n;
                        let dir = if axis == Axis::Cols { Dir::Cols } else { Dir::Rows };
                        let next_kind = after_split(kind, n, dir);
                        if t.split(kind, n, i, axis) {
                            (kind, n) = (next_kind, n + 1);
                            t.normalize(kind, n);
                        }
                    }
                    2 => {
                        let tr = t.resolved(fit_kind(kind, n), n);
                        let conts: Vec<usize> = (0..tr.node_count()).filter(|&i| tr.node[i].dir != LEAF).collect();
                        if let Some(&c) = conts.get(next() as usize % conts.len().max(1)) {
                            let axis = if tr.node[c].dir == COLS { Axis::Cols } else { Axis::Rows };
                            let k = next() as u8 % (tr.node[c].kids - 1);
                            drag(&mut t, fit_kind(kind, n), n, AREA, Edge { axis, node: c as u8, k }, (next() % 700) as i32 + 200, 30);
                        }
                    }
                    3 if n > 1 => {
                        let axis = if next() % 2 == 0 { Axis::Cols } else { Axis::Rows };
                        grow(&mut t, fit_kind(kind, n), n, next() as usize % n, AREA, axis, if next() % 2 == 0 { 1 } else { -1 }, 30);
                    }
                    _ => {}
                }
                if n > 1 {
                    sound(fit_kind(kind, n), n, &t);
                }
            }
        }
    }
}
