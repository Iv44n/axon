use super::*;

pub fn columns(w: i32) -> i32 {
    ((w + GAP) / (MIN_COL + GAP)).max(1)
}

pub fn column_width(w: i32, cols: i32) -> i32 {
    ((w - GAP * (cols - 1)) / cols.max(1)).max(0)
}

pub fn grid_width(w: i32) -> i32 {
    w - 2 * PAD_X - 2 - 2 * SEC_PAD
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
    First,
    Last,
}

pub fn step(counts: &[usize], cols: usize, at: usize, d: Dir) -> usize {
    let total: usize = counts.iter().sum();
    if total == 0 {
        return 0;
    }
    let at = at.min(total - 1);
    let (mut s, mut base) = (0, 0);
    while at >= base + counts[s] {
        base += counts[s];
        s += 1;
    }
    let (cols, j) = (cols.max(1), at - base);
    let (row, col) = (j / cols, j % cols);
    let first_of = |from: usize| -> usize { counts[..from].iter().sum() };
    match d {
        Dir::First => 0,
        Dir::Last => total - 1,
        Dir::Left => at.saturating_sub(1),
        Dir::Right => (at + 1).min(total - 1),
        Dir::Up => {
            if row > 0 {
                return at - cols;
            }
            match (0..s).rev().find(|&k| counts[k] > 0) {
                Some(k) => first_of(k) + (((counts[k] - 1) / cols) * cols + col).min(counts[k] - 1),
                None => at,
            }
        }
        Dir::Down => {
            if row < (counts[s] - 1) / cols {
                return base + (j + cols).min(counts[s] - 1);
            }
            match (s + 1..counts.len()).find(|&k| counts[k] > 0) {
                Some(k) => first_of(k) + col.min(counts[k] - 1),
                None => at,
            }
        }
    }
}

pub fn thumb(content: i32, view: i32, scroll: i32) -> Option<(i32, i32)> {
    if content <= view || view <= 0 {
        return None;
    }
    let h = (view as i64 * view as i64 / content as i64).clamp(20, view as i64) as i32;
    let scroll = scroll.clamp(0, content - view);
    Some(((scroll as i64 * (view - h) as i64 / (content - view) as i64) as i32, h))
}

pub fn contains_ci(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.char_indices().any(|(i, _)| {
        let mut h = hay[i..].chars().flat_map(char::to_lowercase);
        needle.chars().all(|n| h.next() == Some(n))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub count: Option<i32>,
    pub search: Rect,
    pub group: Option<Rect>,
    pub window: Option<Rect>,
    pub close: Rect,
    pub labels: bool,
}

pub fn ghost_width(label_w: i32) -> i32 {
    2 + 9 + 14 + 6 + label_w + 11
}

pub fn head((ax, ay, aw, _): Rect, title_w: i32, count_w: i32, group_w: i32, window_w: i32) -> Head {
    let close = (ax + aw - PAD_X - BTN_H, ay + 15, BTN_H, BTN_H);
    let end = close.0 - HEAD_GAP;
    let title_end = ax + PAD_X + title_w;
    for (with_count, labels, buttons) in [(true, true, true), (false, true, true), (false, false, true), (false, false, false)] {
        let (gw, ww) = if labels { (ghost_width(group_w), ghost_width(window_w)) } else { (BTN_H, BTN_H) };
        let search_x = title_end + HEAD_GAP + if with_count { count_w + HEAD_GAP } else { 0 };
        let need = SEARCH_W + if buttons { HEAD_GAP + gw + HEAD_GAP + ww } else { 0 };
        if search_x + need <= end {
            let window = (end - ww, ay + 15, ww, BTN_H);
            let group = (window.0 - HEAD_GAP - gw, ay + 15, gw, BTN_H);
            return Head {
                count: with_count.then_some(title_end + HEAD_GAP),
                search: (search_x, ay + 14, SEARCH_W, H_SEARCH),
                group: buttons.then_some(group),
                window: buttons.then_some(window),
                close,
                labels,
            };
        }
    }
    let x = title_end + HEAD_GAP;
    Head { count: None, search: (x, ay + 14, (end - x).max(40), H_SEARCH), group: None, window: None, close, labels: false }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Field,
    NewGroup,
    NewWindow,
    Close,
    Card(u32),
    CardClose(u32),
    Add(usize),
    Chip(usize),
    Tile,
}

pub(super) enum Item<'a> {
    Sec(&'a Sec, Rect),
    Card(usize, Rect),
    Tile(Rect),
    Empty(Rect),
    Nothing(i32),
}

pub(super) struct Sec {
    pub(super) group: Option<usize>,
}

impl Overview {
    pub(super) fn passes(&self, c: &Card) -> bool {
        let q = self.lower.as_str();
        q.is_empty()
            || c.text_hit
            || contains_ci(&c.title, q)
            || contains_ci(&c.meta, q)
            || c.group.and_then(|g| self.groups.get(g as usize)).is_some_and(|g| contains_ci(&g.name, q))
    }

    pub(super) fn in_section(&self, s: usize) -> impl Iterator<Item = (usize, &Card)> + '_ {
        let group = (s < self.groups.len()).then_some(s);
        self.cards.iter().enumerate().filter(move |(_, c)| c.group.map(usize::from) == group && self.passes(c))
    }

    pub(super) fn order(&self) -> Vec<usize> {
        (0..=self.groups.len()).flat_map(|s| self.in_section(s).map(|(i, _)| i)).collect()
    }

    pub(super) fn counts(&self) -> Vec<usize> {
        (0..=self.groups.len()).map(|s| self.in_section(s).count()).collect()
    }

    pub(super) fn sel_card(&self) -> Option<usize> {
        let id = self.sel?;
        self.cards.iter().position(|c| c.id == id).filter(|&i| self.passes(&self.cards[i]))
    }

    pub(super) fn grid(&self) -> (i32, i32) {
        let w = grid_width(self.area.2);
        let cols = columns(w);
        (cols, column_width(w, cols))
    }

    pub(super) fn view_h(&self) -> i32 {
        (self.area.3 - HEAD_H).max(0)
    }

    pub(super) fn layout(&self, mut f: impl FnMut(Item)) -> i32 {
        let (cols, cw) = self.grid();
        let (x0, sw) = (self.area.0 + PAD_X, self.area.2 - 2 * PAD_X);
        let mut y = BODY_TOP;
        for s in 0..=self.groups.len() {
            let n = self.in_section(s).count();
            let empty_loose = n == 0 && s == self.groups.len() && s > 0 && self.lower.is_empty();
            if n == 0 && !empty_loose {
                continue;
            }
            let rows = (n as i32 + cols - 1) / cols;
            let h = SEC_FIXED + if n == 0 { EMPTY_H } else { rows * CARD_H + (rows - 1) * GAP };
            let sec = Sec { group: (s < self.groups.len()).then_some(s) };
            f(Item::Sec(&sec, (x0, y, sw, h)));
            if empty_loose {
                f(Item::Empty((x0 + 1 + SEC_PAD, y + 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP + 6, sw - 2 - 2 * SEC_PAD, EMPTY_BOX)));
            }
            for (j, (ci, _)) in self.in_section(s).enumerate() {
                let (col, row) = (j as i32 % cols, j as i32 / cols);
                let r = (x0 + 1 + SEC_PAD + col * (cw + GAP), y + 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP + row * (CARD_H + GAP), cw, CARD_H);
                f(Item::Card(ci, r));
            }
            y += h + SEC_GAP;
        }
        if self.lower.is_empty() {
            f(Item::Tile((x0, y, sw, TILE_H)));
            y += TILE_H;
        } else if y == BODY_TOP {
            f(Item::Nothing(y + 40));
            y += 40 + 18 + 40;
        }
        y + BODY_BOTTOM
    }

    pub(super) fn max_scroll(&self) -> i32 {
        (self.layout(|_| {}) - self.view_h()).max(0)
    }

    pub(super) fn reveal(&mut self, ci: usize) {
        let mut at = None;
        let mut sec_top = 0;
        self.layout(|it| match it {
            Item::Sec(_, r) => sec_top = r.1,
            Item::Card(i, r) if i == ci => at = Some((if r.1 == sec_top + 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP { sec_top } else { r.1 }, r.1 + r.3)),
            _ => {}
        });
        if let Some((top, bottom)) = at {
            let view = self.view_h();
            if top - 8 < self.scroll {
                self.scroll = (top - 8).max(0);
            } else if bottom + 8 > self.scroll + view {
                self.scroll = bottom + 8 - view;
            }
            self.scroll = self.scroll.clamp(0, self.max_scroll());
        }
    }

    pub(super) fn head(&self, t: &Text) -> Head {
        let mut buf = self.scratch.borrow_mut();
        buf.clear();
        self.count_text(&mut buf);
        head(self.area, t.width(tr(Str::Windows), PX_TITLE) + 2, t.width(&buf, PX_HINT), t.width(tr(Str::OvBtnNewGroup), PX), t.width(tr(Str::OvActNewWindow), PX))
    }

    pub(super) fn count_text(&self, out: &mut String) {
        let n: usize = self.cards.iter().map(|c| c.panes.max(1) as usize).sum();
        let g = self.groups.len();
        let _ = write!(out, "{n} {} \u{b7} {g} {}", if n == 1 { tr(Str::OvWindow1) } else { tr(Str::OvWindowsN) }, if g == 1 { tr(Str::OvGroup1) } else { tr(Str::OvGroupsN) });
    }

    pub(super) fn section_count(&self, group: Option<usize>) -> usize {
        self.cards.iter().filter(|c| c.group.map(usize::from) == group).map(|c| c.panes.max(1) as usize).sum()
    }

    pub(super) fn close_box((x, y, w, _): Rect) -> Rect {
        (x + w - 1 - 10 - 18, y + 1 + PREV_H + 1 + 9 + 9 - 9, 18, 18)
    }

    pub(super) fn add_box(&self, t: &Text, (x, y, w, _): Rect) -> Rect {
        let bw = 2 + 7 + 14 + 6 + t.width(tr(Str::OvBtnAdd), PX_HINT) + 9;
        (x + w - 1 - SEC_PAD - bw, y + 1 + SEC_PAD, bw, SEC_HEAD)
    }

    pub(super) fn chip<'a>(&self, t: &Text, r: Rect, g: &'a Group) -> (Rect, Cow<'a, str>) {
        let (x, y, w, _) = r;
        let at = x + 1 + SEC_PAD;
        let limit = self.add_box(t, r).0 - 10;
        let name = t.fit(&g.name, PX, (limit - at - 9 - 8 - 6 - 9).clamp(24, w / 2));
        ((at, y + 1 + SEC_PAD, 9 + 8 + 6 + t.width(&name, PX) + 9, SEC_HEAD), name)
    }

    pub(super) fn hit_at(&self, t: &Text, x: f32, y: f32) -> Option<Hit> {
        if !inside(self.area, x, y) {
            return None;
        }
        let ay = self.area.1;
        if y < (ay + HEAD_H) as f32 {
            let h = self.head(t);
            return if inside(h.close, x, y) {
                Some(Hit::Close)
            } else if h.group.is_some_and(|r| inside(r, x, y)) {
                Some(Hit::NewGroup)
            } else if h.window.is_some_and(|r| inside(r, x, y)) {
                Some(Hit::NewWindow)
            } else if inside(h.search, x, y) {
                Some(Hit::Field)
            } else {
                None
            };
        }
        let yc = y - (ay + HEAD_H - self.scroll) as f32;
        let (mut hit, many) = (None, self.cards.len() > 1);
        self.layout(|it| match it {
            Item::Card(ci, r) if inside(r, x, yc) => {
                let id = self.cards[ci].id;
                hit = Some(if many && inside(Self::close_box(r), x, yc) { Hit::CardClose(id) } else { Hit::Card(id) });
            }
            Item::Sec(s, r) => {
                if let Some(g) = s.group.filter(|_| inside(self.add_box(t, r), x, yc)) {
                    hit = Some(Hit::Add(g));
                } else if let Some((g, group)) = s.group.and_then(|g| Some((g, self.groups.get(g)?)))
                    && inside(self.chip(t, r, group).0, x, yc)
                {
                    hit = Some(Hit::Chip(g));
                }
            }
            Item::Tile(r) if inside(r, x, yc) => hit = Some(Hit::Tile),
            _ => {}
        });
        hit
    }

    pub(super) fn drop_at(&self, x: f32, y: f32) -> Option<Drop> {
        if !inside(self.area, x, y) || y < (self.area.1 + HEAD_H) as f32 {
            return None;
        }
        let yc = y - (self.area.1 + HEAD_H - self.scroll) as f32;
        let mut to = None;
        self.layout(|it| match it {
            Item::Sec(s, r) if inside(r, x, yc) => to = Some(Drop::Section(s.group)),
            Item::Tile(r) if inside(r, x, yc) => to = Some(Drop::Tile),
            _ => {}
        });
        to
    }

    pub(super) fn dragged(&self, id: u32) -> bool {
        self.drag.is_some_and(|d| d.moved && d.id == id)
    }

    pub(super) fn lift(&self, id: u32) -> i32 {
        if matches!(self.over, Some(Hit::Card(i) | Hit::CardClose(i)) if i == id) { -1 } else { 0 }
    }
}
