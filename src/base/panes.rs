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

pub fn span(kind: Kind, n: usize, i: usize) -> usize {
    if kind == Kind::Grid && n > 0 && i == n - 1 {
        let (c, r) = dims(kind, n);
        c * r - n + 1
    } else {
        1
    }
}

pub const MAX_TRACKS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Cols = 0,
    Rows = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Tracks {
    pub n: [u8; 2],
    pub w: [[u16; MAX_TRACKS]; 2],
}

impl Tracks {
    pub const EVEN: Tracks = Tracks { n: [0; 2], w: [[0; MAX_TRACKS]; 2] };

    pub fn sized(&self, a: Axis, count: usize) -> bool {
        (2..=MAX_TRACKS).contains(&count) && self.n[a as usize] as usize == count
    }

    pub fn weights(&self, a: Axis, count: usize) -> &[u16] {
        const ONE: [u16; MAX_TRACKS] = [1; MAX_TRACKS];
        if self.sized(a, count) { &self.w[a as usize][..count] } else { &ONE[..count.min(MAX_TRACKS)] }
    }

    fn start(&self, a: Axis, k: usize, count: usize, avail: i32) -> i32 {
        if count > MAX_TRACKS || !self.sized(a, count) {
            return (k as i64 * avail as i64 / count.max(1) as i64) as i32;
        }
        let w = self.weights(a, count);
        let total: i64 = w.iter().map(|&x| x.max(1) as i64).sum();
        let before: i64 = w[..k].iter().map(|&x| x.max(1) as i64).sum();
        (avail as i64 * before / total) as i32
    }

    fn set(&mut self, a: Axis, lens: &[i32]) {
        if lens.len() > MAX_TRACKS {
            return;
        }
        let a = a as usize;
        self.n[a] = lens.len() as u8;
        self.w[a] = [0; MAX_TRACKS];
        for (w, &l) in self.w[a].iter_mut().zip(lens) {
            *w = l.clamp(1, u16::MAX as i32) as u16;
        }
    }

    pub fn even(&mut self, a: Axis) {
        self.n[a as usize] = 0;
        self.w[a as usize] = [0; MAX_TRACKS];
    }

    pub fn uneven(&self) -> bool {
        self.n != [0; 2]
    }

    pub fn split(&mut self, a: Axis, count: usize, k: usize) {
        if !self.sized(a, count) || count + 1 > MAX_TRACKS || k >= count {
            return;
        }
        let w = &mut self.w[a as usize];
        let half = w[k] / 2;
        w.copy_within(k + 1..count, k + 2);
        w[k + 1] = half.max(1);
        w[k] = (w[k] - half).max(1);
        self.n[a as usize] = (count + 1) as u8;
    }
}

fn axis(a: Axis, (c, r): (usize, usize), area: Rect) -> (i32, i32, usize) {
    let inner = area.inset(PAD);
    match a {
        Axis::Cols => (inner.x, inner.w - (c as i32 - 1) * GAP, c),
        Axis::Rows => (inner.y, inner.h - (r as i32 - 1) * GAP, r),
    }
}

fn bounds(t: &Tracks, a: Axis, cr: (usize, usize), area: Rect, k0: usize, k1: usize) -> (i32, i32) {
    let (o, avail, count) = axis(a, cr, area);
    (o + k0 as i32 * GAP + t.start(a, k0, count, avail), o + (k1 as i32 - 1) * GAP + t.start(a, k1, count, avail))
}

fn lengths(t: &Tracks, a: Axis, count: usize, avail: i32, out: &mut [i32; MAX_TRACKS]) {
    for (k, l) in out.iter_mut().enumerate().take(count) {
        *l = t.start(a, k + 1, count, avail) - t.start(a, k, count, avail);
    }
}

pub fn rect(kind: Kind, n: usize, i: usize, area: Rect, t: &Tracks) -> Rect {
    if n <= 1 || kind == Kind::Single {
        return area;
    }
    let cr = dims(kind, n);
    let (col, row) = (i % cr.0, i / cr.0);
    let (x0, x1) = bounds(t, Axis::Cols, cr, area, col, col + span(kind, n, i));
    let (y0, y1) = bounds(t, Axis::Rows, cr, area, row, row + 1);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

pub fn at(kind: Kind, n: usize, area: Rect, t: &Tracks, x: f32, y: f32) -> Option<usize> {
    (0..n).find(|&i| rect(kind, n, i, area, t).contains(x, y))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub axis: Axis,
    pub k: usize,
}

pub fn edge_at(kind: Kind, n: usize, area: Rect, t: &Tracks, x: f32, y: f32) -> Option<Edge> {
    if n <= 1 || kind == Kind::Single || !area.inset(PAD).contains(x, y) || at(kind, n, area, t, x, y).is_some() {
        return None;
    }
    let cr = dims(kind, n);
    [Axis::Cols, Axis::Rows].into_iter().find_map(|a| {
        let (o, avail, count) = axis(a, cr, area);
        let p = if a == Axis::Cols { x } else { y };
        (0..count.saturating_sub(1)).find_map(|k| {
            let end = o + k as i32 * GAP + t.start(a, k + 1, count, avail);
            (p >= end as f32 && p < (end + GAP) as f32).then_some(Edge { axis: a, k })
        })
    })
}

pub fn edge_pos(kind: Kind, n: usize, area: Rect, t: &Tracks, e: Edge) -> Option<i32> {
    let cr = dims(kind, n);
    let count = if e.axis == Axis::Cols { cr.0 } else { cr.1 };
    (n > 1 && kind != Kind::Single && e.k + 1 < count).then(|| bounds(t, e.axis, cr, area, e.k, e.k + 1).1)
}

pub fn edge_line(kind: Kind, n: usize, area: Rect, t: &Tracks, e: Edge) -> Option<Rect> {
    let inner = area.inset(PAD);
    let cr = dims(kind, n);
    let mid = edge_pos(kind, n, area, t, e)? + GAP / 2 - 1;
    Some(match e.axis {
        Axis::Rows => Rect::new(inner.x, mid, inner.w, 2),
        Axis::Cols => {
            let (c, r) = cr;
            let first = (n - 1) % c;
            let covered = kind == Kind::Grid && span(kind, n, n - 1) > 1 && e.k >= first && r > 1;
            let bottom = if covered { bounds(t, Axis::Rows, cr, area, r - 2, r - 1).1 } else { inner.y2() };
            Rect::new(mid, inner.y, 2, bottom - inner.y)
        }
    })
}

pub fn drag(t: &mut Tracks, kind: Kind, n: usize, area: Rect, e: Edge, to: i32, min: i32) -> bool {
    let cr = dims(kind, n);
    let (o, avail, count) = axis(e.axis, cr, area);
    if n <= 1 || kind == Kind::Single || e.k + 1 >= count || count > MAX_TRACKS {
        return false;
    }
    let mut lens = [0; MAX_TRACKS];
    lengths(t, e.axis, count, avail, &mut lens);
    let (a, b) = (lens[e.k], lens[e.k + 1]);
    let (lo, hi) = (min.min(a), a + b - min.min(b));
    let start = o + e.k as i32 * GAP + t.start(e.axis, e.k, count, avail);
    let a2 = (to - start).clamp(lo, hi.max(lo));
    if a2 == a {
        return false;
    }
    (lens[e.k], lens[e.k + 1]) = (a2, a + b - a2);
    t.set(e.axis, &lens[..count]);
    true
}

pub const STEP_DIV: i32 = 20;

#[allow(clippy::too_many_arguments)]
pub fn grow(t: &mut Tracks, kind: Kind, n: usize, i: usize, area: Rect, a: Axis, dir: i32, min: i32) -> bool {
    if n <= 1 || kind == Kind::Single {
        return false;
    }
    let cr = dims(kind, n);
    let (_, avail, count) = axis(a, cr, area);
    if !(2..=MAX_TRACKS).contains(&count) || i >= n {
        return false;
    }
    let (k0, k1) = match a {
        Axis::Cols => (i % cr.0, i % cr.0 + span(kind, n, i)),
        Axis::Rows => (i / cr.0, i / cr.0 + 1),
    };
    if k1 - k0 >= count {
        return false;
    }
    let mut lens = [0; MAX_TRACKS];
    lengths(t, a, count, avail, &mut lens);
    let floor = |l: i32| l.min(min);
    let mine: i32 = lens[k0..k1].iter().sum();
    let rest = avail - mine;
    let (mine_floor, rest_floor): (i32, i32) = lens[..count].iter().enumerate().fold((0, 0), |(m, r), (k, &l)| if (k0..k1).contains(&k) { (m + floor(l), r) } else { (m, r + floor(l)) });
    let step = (avail / STEP_DIV).max(1) * dir.signum();
    let target = (mine + step).clamp(mine_floor, (avail - rest_floor).max(mine_floor));
    if target == mine || mine <= 0 {
        return false;
    }
    let (spare, spare2) = (rest - rest_floor, avail - target - rest_floor);
    let others = (count - (k1 - k0)) as i64;
    let mut new = [0; MAX_TRACKS];
    for k in 0..count {
        new[k] = if (k0..k1).contains(&k) {
            (lens[k] as i64 * target as i64 / mine as i64) as i32
        } else if spare > 0 {
            floor(lens[k]) + ((lens[k] - floor(lens[k])) as i64 * spare2 as i64 / spare as i64) as i32
        } else {
            floor(lens[k]) + (spare2 as i64 / others) as i32
        };
    }
    let short = avail - new[..count].iter().sum::<i32>();
    new[k1 - 1] += short;
    t.set(a, &new[..count]);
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
