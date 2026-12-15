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

    pub const fn x2(self) -> i32 {
        self.x + self.w
    }

    pub const fn y2(self) -> i32 {
        self.y + self.h
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x as f32 && px < self.x2() as f32 && py >= self.y as f32 && py < self.y2() as f32
    }

    pub const fn inset(self, d: i32) -> Rect {
        Rect { x: self.x + d, y: self.y + d, w: self.w - 2 * d, h: self.h - 2 * d }
    }
}

pub const GAP: i32 = 6;
pub const PAD: i32 = 6;
pub const RADIUS: f32 = 10.0;
pub const CLOSE: i32 = 20;
const CLOSE_TOP: i32 = 7;
const CLOSE_RIGHT: i32 = 9;
pub const MIN_COLS: usize = 20;
pub const MIN_ROWS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Single,
    Cols,
    Rows,
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Cols,
    Rows,
    Auto,
}

pub fn dims(kind: Kind, n: usize) -> (usize, usize) {
    let n = n.max(1);
    match kind {
        Kind::Single => (1, 1),
        Kind::Cols => (n, 1),
        Kind::Rows => (1, n),
        Kind::Grid => {
            let cols = (1..=n).find(|c| c * c >= n).unwrap_or(1);
            (cols, n.div_ceil(cols))
        }
    }
}

pub const MAX_LEAVES: usize = 32;
const MAX_NODES: usize = 2 * MAX_LEAVES - 1;
const UNIT: u16 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Cols = 0,
    Rows = 1,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tracks {
    pub leaves: u8,
    pub node: [Node; MAX_NODES],
}

impl Default for Tracks {
    fn default() -> Tracks {
        Tracks::EVEN
    }
}

struct Placed {
    rect: [Rect; MAX_NODES],
    leaf: [u8; MAX_LEAVES],
    parent: [(u8, u8); MAX_NODES],
}

impl Tracks {
    pub const EVEN: Tracks = Tracks { leaves: 0, node: [Node { dir: LEAF, kids: 0, w: 0 }; MAX_NODES] };

    pub fn uneven(&self) -> bool {
        self.leaves != 0
    }

    fn push(&mut self, at: &mut usize, dir: u8, kids: usize) {
        self.node[*at] = Node { dir, kids: kids as u8, w: UNIT };
        *at += 1;
    }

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

    fn resolved(&self, kind: Kind, n: usize) -> Tracks {
        if self.leaves as usize == n && n >= 2 { *self } else { Tracks::default_for(kind, n) }
    }

    fn end(&self, i: usize) -> usize {
        let mut c = i + 1;
        for _ in 0..self.node[i].kids {
            c = self.end(c);
        }
        c
    }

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
        for (k, &child) in idx.iter().enumerate().take(kids) {
            let (a, b) = ((avail as i64 * before / total) as i32, (avail as i64 * (before + weight(k)) / total) as i32);
            before += weight(k);
            let o = k as i32 * GAP;
            let cr = if cols { Rect::new(r.x + o + a, r.y, b - a, r.h) } else { Rect::new(r.x, r.y + o + a, r.w, b - a) };
            p.parent[child] = (i as u8, k as u8);
            self.lay(child, cr, p, nleaf);
        }
        c
    }

    fn place(&self, area: Rect) -> Placed {
        let mut p = Placed { rect: [Rect::new(0, 0, 0, 0); MAX_NODES], leaf: [0; MAX_LEAVES], parent: [(0, 0); MAX_NODES] };
        let mut nleaf = 0;
        self.lay(0, area.inset(PAD), &mut p, &mut nleaf);
        p
    }

    fn minlen(&self, i: usize, a: Axis, min: i32) -> i32 {
        let nd = self.node[i];
        if nd.dir == LEAF {
            return min;
        }
        let kids = (0..nd.kids as usize).map(|k| self.minlen(self.kid(i, k), a, min));
        if nd.dir == dir_of(a) { kids.sum::<i32>() + (nd.kids as i32 - 1) * GAP } else { kids.max().unwrap_or(min) }
    }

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

    fn alike(&self, i: usize) -> bool {
        let w0 = self.node[i + 1].w;
        (0..self.node[i].kids as usize).all(|k| self.node[self.kid(i, k)].w == w0)
    }

    fn open(&mut self, at: usize, by: usize) {
        let end = self.node_count();
        self.node.copy_within(at..end, at + by);
    }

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

    fn parent_of(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|&c| self.node[c].dir != LEAF && i < self.end(c))
    }

    pub fn normalize(&mut self, kind: Kind, n: usize) {
        if *self == Tracks::default_for(kind, n) {
            *self = Tracks::EVEN;
        }
    }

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

pub fn rect(kind: Kind, n: usize, i: usize, area: Rect, t: &Tracks) -> Rect {
    if n <= 1 || kind == Kind::Single || n > MAX_LEAVES || i >= n {
        return area;
    }
    let tr = t.resolved(kind, n);
    let p = tr.place(area);
    p.rect[p.leaf[i] as usize]
}

pub fn at(kind: Kind, n: usize, area: Rect, t: &Tracks, x: f32, y: f32) -> Option<usize> {
    (0..n).find(|&i| rect(kind, n, i, area, t).contains(x, y))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub axis: Axis,
    pub node: u8,
    pub k: u8,
}

impl Tracks {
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

pub fn edge_pos(kind: Kind, n: usize, area: Rect, t: &Tracks, e: Edge) -> Option<i32> {
    let g = t.gap(kind, n, area, e)?;
    Some(if e.axis == Axis::Cols { g.x } else { g.y })
}

pub fn edge_line(kind: Kind, n: usize, area: Rect, t: &Tracks, e: Edge) -> Option<Rect> {
    let g = t.gap(kind, n, area, e)?;
    Some(if e.axis == Axis::Cols { Rect::new(g.x + GAP / 2 - 1, g.y, 2, g.h) } else { Rect::new(g.x, g.y + GAP / 2 - 1, g.w, 2) })
}

pub fn dims_of(kind: Kind, n: usize, t: &Tracks) -> (usize, usize) {
    let tr = t.resolved(kind, n);
    let most = |d: u8| (0..tr.node_count()).filter(|&i| tr.node[i].dir == d).map(|i| tr.node[i].kids as usize).max().unwrap_or(1);
    if n < 2 { (1, 1) } else { (most(COLS), most(ROWS)) }
}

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

pub const STEP_DIV: i32 = 20;

pub fn grow(t: &mut Tracks, kind: Kind, n: usize, i: usize, area: Rect, (a, dir): (Axis, i32), min: i32) -> bool {
    if n <= 1 || kind == Kind::Single || n > MAX_LEAVES || i >= n {
        return false;
    }
    let mut tr = t.resolved(kind, n);
    let p = tr.place(area);
    let mut cur = p.leaf[i] as usize;
    let (par, k) = loop {
        if cur == 0 {
            return false;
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
    new[k] += avail - new[..count].iter().sum::<i32>();
    tr.set_weights(par, &new[..count]);
    tr.leaves = n as u8;
    *t = tr;
    true
}


pub fn after_split(kind: Kind, n: usize, dir: Dir) -> Kind {
    if n <= 1 {
        return if dir == Dir::Rows { Kind::Rows } else { Kind::Cols };
    }
    match (kind, dir) {
        (Kind::Cols, Dir::Cols) | (Kind::Rows, Dir::Rows) | (Kind::Grid, Dir::Auto) => kind,
        _ => Kind::Grid,
    }
}

pub fn after_remove(kind: Kind, n: usize) -> Kind {
    match (kind, n) {
        (_, 0 | 1) => Kind::Single,
        (Kind::Grid, 2) => Kind::Cols,
        (k, _) => k,
    }
}

pub fn fit_kind(kind: Kind, n: usize) -> Kind {
    match (kind, n) {
        (_, 0 | 1) => Kind::Single,
        (Kind::Single, 2) => Kind::Cols,
        (Kind::Single, _) => Kind::Grid,
        (k, _) => k,
    }
}

pub fn cycle(i: usize, n: usize, d: i32) -> usize {
    if n == 0 {
        return 0;
    }
    (i as i64 + d as i64).rem_euclid(n as i64) as usize
}

pub fn focus_after_remove(i: usize) -> usize {
    i.saturating_sub(1)
}

pub fn fits(kind: Kind, n: usize, area: Rect, t: &Tracks, min_w: i32, min_h: i32) -> bool {
    (0..n).all(|i| {
        let r = rect(kind, n, i, area, t);
        r.w >= min_w && r.h >= min_h
    })
}

pub fn close_box(r: Rect) -> Rect {
    Rect::new(r.x2() - CLOSE_RIGHT - CLOSE, r.y + CLOSE_TOP, CLOSE, CLOSE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Grid {
    pub x: i32,
    pub y: i32,
    pub cols: usize,
    pub rows: usize,
}

pub fn grid(r: Rect, (ml, mt, mr, mb): (i32, i32, i32, i32), cw: u32, ch: u32) -> Grid {
    let cols = ((r.w - ml - mr).max(0) as u32 / cw.max(1)).max(2) as usize;
    let rows = ((r.h - mt - mb).max(0) as u32 / ch.max(1)).max(2) as usize;
    Grid { x: r.x + ml, y: r.y + mt, cols, rows }
}

#[cfg(test)]
mod tests;
