use std::{any::Any, borrow::Cow, cell::RefCell, fmt::Write, time::Instant};

use crate::{
    render::chrome::{self, rounded_rect},
    ui::field::{self, Edit, Field, H_SEARCH, Look},
    base::i18n::{Str, tr},
    render::icons::{self, Icon},
    term::input::sym,
    ui::list::clipped,
    base::geom::{Rect, inside},
    ui::overlay::{self, Cap, Click, Clicks, Cx, Cursor, Fade, Geo, Grid, Ink, Out, Overlay, PX, PX_HINT, PX_KBD, PX_SMALL, PX_TITLE, Text, accent, dim, faint, fg, fill, kbd, kbd_width},
    render::paint::{Paint, WHITE},
    base::palette::{self, group_color},
    workspace::window_list::Status,
    platform::Key,
};

pub const TAG: u32 = 0x4f56_5700;

pub const HEAD_H: i32 = 14 + H_SEARCH + 12 + 1;
const PAD_X: i32 = 20;
const BODY_TOP: i32 = 16;
const BODY_BOTTOM: i32 = 24;
const SEARCH_W: i32 = 220;
const BTN_H: i32 = 28;
const HEAD_GAP: i32 = 10;
const GAP: i32 = 12;
const MIN_COL: i32 = 210;
const SEC_PAD: i32 = 10;
const SEC_HEAD: i32 = 24;
const SEC_HEAD_GAP: i32 = 10;
const SEC_FIXED: i32 = 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP + 12 + 1;
const SEC_GAP: i32 = 18;
pub const CARD_H: i32 = 1 + PREV_H + FOOT_H + META_H + 1;
const PREV_H: i32 = 118;
const FOOT_H: i32 = 32;
const META_H: i32 = 26;
const TILE_H: i32 = 88;
const EMPTY_BOX: i32 = 1 + 18 + 20 + 18 + 1;
const EMPTY_H: i32 = 6 + EMPTY_BOX + 6;
pub const PREV_SCALE: f32 = 0.75;
const PREV_PAD_X: i32 = 12;
const PREV_PAD_Y: i32 = 10;
const PREV_FADE: f32 = 0.38;

const CARD_BG: [f32; 3] = [0.0627, 0.0627, 0.0706];
const PREV_INK: [f32; 3] = [0.706, 0.706, 0.733];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub id: u32,
    pub group: Option<u8>,
    pub title: String,
    pub meta: String,
    pub status: Status,
    pub unread: bool,
    pub panes: u16,
    pub current: bool,
    pub text_hit: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub color: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Go(u32),
    Close(u32),
    NewWindow,
    NewGroup(Option<u32>),
    AddTo(u8),
    EditGroup(u8),
    Move,
}

const MASK: u32 = 0x00ff_ffff;

impl Cmd {
    pub fn encode(self) -> u32 {
        match self {
            Cmd::Go(id) => 1 << 24 | id & MASK,
            Cmd::Close(id) => 2 << 24 | id & MASK,
            Cmd::NewWindow => 3 << 24,
            Cmd::NewGroup(id) => 4 << 24 | id.map_or(MASK, |i| i & MASK),
            Cmd::AddTo(g) => 5 << 24 | g as u32,
            Cmd::EditGroup(g) => 6 << 24 | g as u32,
            Cmd::Move => 7 << 24,
        }
    }

    pub fn decode(n: u32) -> Option<Cmd> {
        let arg = n & MASK;
        Some(match n >> 24 {
            1 => Cmd::Go(arg),
            2 => Cmd::Close(arg),
            3 => Cmd::NewWindow,
            4 => Cmd::NewGroup((arg != MASK).then_some(arg)),
            5 => Cmd::AddTo(arg as u8),
            6 => Cmd::EditGroup(arg as u8),
            7 => Cmd::Move,
            _ => return None,
        })
    }
}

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
enum Hit {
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

enum Item<'a> {
    Sec(&'a Sec, Rect),
    Card(usize, Rect),
    Tile(Rect),
    Empty(Rect),
    Nothing(i32),
}

struct Sec {
    group: Option<usize>,
}

const DRAG_PX: f32 = 5.0;
const DRAGGED: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    id: u32,
    from: (f32, f32),
    moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drop {
    Section(Option<usize>),
    Tile,
}

pub struct Overview {
    fade: Fade,
    pub cards: Vec<Card>,
    pub groups: Vec<Group>,
    pub area: Rect,
    field: Field,
    pub lower: String,
    pub text: String,
    sel: Option<u32>,
    scroll: i32,
    over: Option<Hit>,
    armed: Option<Hit>,
    drag: Option<Drag>,
    drop: Option<Drop>,
    pub dropped: Option<(u32, Option<usize>)>,
    clicks: Clicks,
    scratch: RefCell<String>,
    rows: RefCell<String>,
}

impl Overview {
    pub fn new(cards: Vec<Card>, groups: Vec<Group>, area: Rect) -> Overview {
        let mut o = Overview {
            fade: Fade::rising(0.14),
            cards,
            groups,
            area,
            field: Field::new(40, tr(Str::OvFieldSearch)),
            lower: String::new(),
            text: String::new(),
            sel: None,
            scroll: 0,
            over: None,
            armed: None,
            drag: None,
            drop: None,
            dropped: None,
            clicks: Clicks::default(),
            scratch: RefCell::default(),
            rows: RefCell::default(),
        };
        o.settle();
        o
    }

    #[cfg(test)]
    pub fn shown(mut self) -> Overview {
        self.fade = Fade::full();
        self
    }

    #[cfg(test)]
    pub fn state(mut self, filter: &str, sel: Option<u32>, over: Option<u32>, scroll: i32) -> Overview {
        self.field.set(filter);
        self.lower = filter.trim().to_lowercase();
        self.sel = sel.or(self.sel);
        self.over = over.map(Hit::Card);
        self.scroll = if scroll == i32::MIN { 0 } else { scroll };
        if scroll == i32::MIN
            && let Some(ci) = self.sel_card()
        {
            self.reveal(ci);
        }
        self.settle();
        self
    }

    #[cfg(test)]
    pub fn over_close(mut self, id: u32) -> Overview {
        self.over = Some(Hit::CardClose(id));
        self
    }

    #[cfg(test)]
    pub fn carrying(mut self, id: u32, over: Option<Option<usize>>) -> Overview {
        self.drag = Some(Drag { id, from: (0.0, 0.0), moved: true });
        self.drop = Some(over.map_or(Drop::Tile, Drop::Section));
        self
    }

    #[cfg(test)]
    pub fn over_button(mut self, n: usize) -> Overview {
        self.over = Some([Hit::NewGroup, Hit::NewWindow, Hit::Close, Hit::Tile][n]);
        self
    }

    pub fn settle(&mut self) {
        if self.sel.is_none_or(|id| !self.cards.iter().any(|c| c.id == id)) {
            self.sel = self.cards.iter().find(|c| c.current).or(self.cards.first()).map(|c| c.id);
        }
        let max = self.max_scroll();
        self.scroll = self.scroll.clamp(0, max);
    }

    #[cfg(test)]
    pub fn selected_id(&self) -> Option<u32> {
        self.sel_card().map(|ci| self.cards[ci].id)
    }

    fn passes(&self, c: &Card) -> bool {
        let q = self.lower.as_str();
        q.is_empty()
            || c.text_hit
            || contains_ci(&c.title, q)
            || contains_ci(&c.meta, q)
            || c.group.and_then(|g| self.groups.get(g as usize)).is_some_and(|g| contains_ci(&g.name, q))
    }

    fn in_section(&self, s: usize) -> impl Iterator<Item = (usize, &Card)> + '_ {
        let group = (s < self.groups.len()).then_some(s);
        self.cards.iter().enumerate().filter(move |(_, c)| c.group.map(usize::from) == group && self.passes(c))
    }

    fn order(&self) -> Vec<usize> {
        (0..=self.groups.len()).flat_map(|s| self.in_section(s).map(|(i, _)| i)).collect()
    }

    fn counts(&self) -> Vec<usize> {
        (0..=self.groups.len()).map(|s| self.in_section(s).count()).collect()
    }

    fn sel_card(&self) -> Option<usize> {
        let id = self.sel?;
        self.cards.iter().position(|c| c.id == id).filter(|&i| self.passes(&self.cards[i]))
    }

    fn grid(&self) -> (i32, i32) {
        let w = grid_width(self.area.2);
        let cols = columns(w);
        (cols, column_width(w, cols))
    }

    fn view_h(&self) -> i32 {
        (self.area.3 - HEAD_H).max(0)
    }

    fn layout(&self, mut f: impl FnMut(Item)) -> i32 {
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

    fn max_scroll(&self) -> i32 {
        (self.layout(|_| {}) - self.view_h()).max(0)
    }

    fn reveal(&mut self, ci: usize) {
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

    fn head(&self, t: &Text) -> Head {
        let mut buf = self.scratch.borrow_mut();
        buf.clear();
        self.count_text(&mut buf);
        head(self.area, t.width(tr(Str::Windows), PX_TITLE) + 2, t.width(&buf, PX_HINT), t.width(tr(Str::OvBtnNewGroup), PX), t.width(tr(Str::OvActNewWindow), PX))
    }

    fn count_text(&self, out: &mut String) {
        let n: usize = self.cards.iter().map(|c| c.panes.max(1) as usize).sum();
        let g = self.groups.len();
        let _ = write!(out, "{n} {} \u{b7} {g} {}", if n == 1 { tr(Str::OvWindow1) } else { tr(Str::OvWindowsN) }, if g == 1 { tr(Str::OvGroup1) } else { tr(Str::OvGroupsN) });
    }

    fn section_count(&self, group: Option<usize>) -> usize {
        self.cards.iter().filter(|c| c.group.map(usize::from) == group).map(|c| c.panes.max(1) as usize).sum()
    }

    fn close_box((x, y, w, _): Rect) -> Rect {
        (x + w - 1 - 10 - 18, y + 1 + PREV_H + 1 + 9 + 9 - 9, 18, 18)
    }

    fn add_box(&self, t: &Text, (x, y, w, _): Rect) -> Rect {
        let bw = 2 + 7 + 14 + 6 + t.width(tr(Str::OvBtnAdd), PX_HINT) + 9;
        (x + w - 1 - SEC_PAD - bw, y + 1 + SEC_PAD, bw, SEC_HEAD)
    }

    fn chip<'a>(&self, t: &Text, r: Rect, g: &'a Group) -> (Rect, Cow<'a, str>) {
        let (x, y, w, _) = r;
        let at = x + 1 + SEC_PAD;
        let limit = self.add_box(t, r).0 - 10;
        let name = t.fit(&g.name, PX, (limit - at - 9 - 8 - 6 - 9).clamp(24, w / 2));
        ((at, y + 1 + SEC_PAD, 9 + 8 + 6 + t.width(&name, PX) + 9, SEC_HEAD), name)
    }

    fn hit_at(&self, t: &Text, x: f32, y: f32) -> Option<Hit> {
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

    fn drop_at(&self, x: f32, y: f32) -> Option<Drop> {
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

    fn dragged(&self, id: u32) -> bool {
        self.drag.is_some_and(|d| d.moved && d.id == id)
    }

    fn lift(&self, id: u32) -> i32 {
        if matches!(self.over, Some(Hit::Card(i) | Hit::CardClose(i)) if i == id) { -1 } else { 0 }
    }

    fn go(&mut self, d: Dir) -> Out {
        let order = self.order();
        if order.is_empty() {
            return Out::None;
        }
        let at = self.sel_card().and_then(|ci| order.iter().position(|&o| o == ci));
        let to = match at {
            None => if matches!(d, Dir::Up | Dir::Left | Dir::Last) { order.len() - 1 } else { 0 },
            Some(a) => step(&self.counts(), self.grid().0 as usize, a, d),
        };
        let ci = order[to];
        self.sel = Some(self.cards[ci].id);
        self.reveal(ci);
        Out::Redraw
    }

    fn chosen(&self) -> Option<u32> {
        self.sel_card().or_else(|| self.order().first().copied()).map(|ci| self.cards[ci].id)
    }
}

impl Overlay for Overview {
    fn key(&mut self, k: &Key, _: &Cx) -> Out {
        if self.drag.is_some_and(|d| d.moved) {
            if k.sym == sym::ESCAPE {
                (self.drag, self.drop, self.armed) = (None, None, None);
                return Out::Redraw;
            }
            return Out::None;
        }
        let m = k.mods;
        if m.alt && !m.ctrl {
            let letter = char::from_u32(k.sym).map(|c| c.to_ascii_lowercase());
            return match (letter, k.sym) {
                (Some('o'), _) => Out::Close,
                (Some('n'), _) => Out::Act(Cmd::NewWindow.encode()),
                (_, d @ 0x31..=0x39) => self.cards.get((d - 0x31) as usize).map_or(Out::None, |c| Out::Run(Cmd::Go(c.id).encode())),
                _ => Out::None,
            };
        }
        let editing = !self.field.is_empty();
        match k.sym {
            sym::UP | sym::KP_UP => return self.go(Dir::Up),
            sym::DOWN | sym::KP_DOWN => return self.go(Dir::Down),
            sym::LEFT | sym::KP_LEFT if !editing && !m.ctrl && !m.shift => return self.go(Dir::Left),
            sym::RIGHT | sym::KP_RIGHT if !editing && !m.ctrl && !m.shift => return self.go(Dir::Right),
            sym::HOME | sym::KP_HOME if m.ctrl => return self.go(Dir::First),
            sym::END | sym::KP_END if m.ctrl => return self.go(Dir::Last),
            sym::TAB | sym::ISO_LEFT_TAB => {
                let back = m.shift || k.sym == sym::ISO_LEFT_TAB;
                let order = self.order();
                let at = self.sel_card().and_then(|ci| order.iter().position(|&o| o == ci));
                return self.go(match (back, at) {
                    (false, Some(a)) if a + 1 == order.len() => Dir::First,
                    (true, Some(0)) => Dir::Last,
                    (false, _) => Dir::Right,
                    (true, _) => Dir::Left,
                });
            }
            sym::PAGE_UP | sym::KP_PAGE_UP | sym::PAGE_DOWN | sym::KP_PAGE_DOWN => {
                let page = (self.view_h() - 40).max(40);
                let down = matches!(k.sym, sym::PAGE_DOWN | sym::KP_PAGE_DOWN);
                let was = self.scroll;
                self.scroll = (self.scroll + if down { page } else { -page }).clamp(0, self.max_scroll());
                return if was != self.scroll { Out::Redraw } else { Out::None };
            }
            sym::RETURN | sym::KP_ENTER => return self.chosen().map_or(Out::None, |id| Out::Run(Cmd::Go(id).encode())),
            _ => {}
        }
        match self.field.key(k) {
            Edit::Ignored | Edit::Same => Out::None,
            Edit::Moved => Out::Redraw,
            Edit::Changed => {
                self.lower = self.field.text().trim().to_lowercase();
                self.settle();
                Out::Redraw
            }
            Edit::Paste => Out::Paste,
            Edit::Copy(t) => Out::Copy(t),
            Edit::Cut(t) => {
                self.lower = self.field.text().trim().to_lowercase();
                self.settle();
                Out::Copy(t)
            }
        }
    }

    fn paste(&mut self, text: &str, _: &Cx) -> Out {
        if self.field.insert(&text.replace(['\n', '\r'], " ")) {
            self.lower = self.field.text().trim().to_lowercase();
            self.settle();
            Out::Redraw
        } else {
            Out::None
        }
    }

    fn pointer(&mut self, x: f32, y: f32, cx: &Cx) -> Out {
        if self.field.dragging() {
            let r = self.head(cx.text).search;
            return if self.field.drag_at(x, r, Look::Search, cx.text) { Out::Redraw } else { Out::None };
        }
        if let Some(d) = self.drag.as_mut() {
            d.moved |= (x - d.from.0).hypot(y - d.from.1) >= DRAG_PX;
            if d.moved {
                let (was, over) = (self.drop, self.over.take());
                self.drop = self.drop_at(x, y);
                return if was != self.drop || over.is_some() { Out::Redraw } else { Out::None };
            }
        }
        let over = self.hit_at(cx.text, x, y);
        if std::mem::replace(&mut self.over, over) != over { Out::Redraw } else { Out::None }
    }

    fn button(&mut self, c: Click, cx: &Cx) -> Out {
        let hit = self.hit_at(cx.text, c.x, c.y);
        if c.pressed {
            self.armed = hit;
            return match hit {
                Some(Hit::Field) => {
                    let r = self.head(cx.text).search;
                    let clicks = self.clicks.press(c.time);
                    self.field.press_at(c.x, r, Look::Search, cx.text, clicks, false);
                    Out::Redraw
                }
                Some(Hit::Card(id) | Hit::CardClose(id)) => {
                    self.sel = Some(id);
                    self.drag = matches!(hit, Some(Hit::Card(_))).then_some(Drag { id, from: (c.x, c.y), moved: false });
                    Out::Redraw
                }
                Some(_) => Out::Redraw,
                None => Out::None,
            };
        }
        self.field.release();
        let armed = self.armed.take();
        if let Some(d) = self.drag.take().filter(|d| d.moved) {
            let to = self.drop.take().or_else(|| self.drop_at(c.x, c.y));
            return match to {
                Some(Drop::Section(g)) => {
                    self.dropped = Some((d.id, g));
                    Out::Act(Cmd::Move.encode())
                }
                Some(Drop::Tile) => Out::Act(Cmd::NewGroup(Some(d.id)).encode()),
                None => Out::Redraw,
            };
        }
        self.drag = None;
        let Some(hit) = hit.filter(|&h| armed == Some(h)) else { return Out::Redraw };
        match hit {
            Hit::Card(id) => Out::Run(Cmd::Go(id).encode()),
            Hit::CardClose(id) => Out::Act(Cmd::Close(id).encode()),
            Hit::NewGroup | Hit::Tile => Out::Act(Cmd::NewGroup(None).encode()),
            Hit::NewWindow => Out::Act(Cmd::NewWindow.encode()),
            Hit::Close => Out::Close,
            Hit::Add(g) => Out::Act(Cmd::AddTo(g as u8).encode()),
            Hit::Chip(g) => Out::Act(Cmd::EditGroup(g as u8).encode()),
            Hit::Field => Out::Redraw,
        }
    }

    fn scroll(&mut self, dy: f32, _: f32, _: f32, _: &Cx) -> Out {
        let was = self.scroll;
        self.scroll = (self.scroll + dy.round() as i32).clamp(0, self.max_scroll());
        if was != self.scroll { Out::Redraw } else { Out::None }
    }

    fn contains(&self, x: f32, y: f32, _: &Cx) -> bool {
        inside(self.area, x, y)
    }

    fn cursor(&self, x: f32, y: f32, cx: &Cx) -> Cursor {
        match self.hit_at(cx.text, x, y) {
            Some(Hit::Field) => Cursor::Text,
            Some(_) => Cursor::Pointer,
            None => Cursor::Default,
        }
    }

    fn step(&mut self, now: Instant) -> bool {
        self.fade.step(now)
    }

    fn handles_escape(&self) -> bool {
        !self.field.is_empty() || self.drag.is_some_and(|d| d.moved)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }

    fn draw(&self, p: &mut Paint, cx: &Cx) {
        let t = cx.text;
        p.fade = self.fade.value();
        let (ax, ay, aw, ah) = self.area;
        if aw < 120 || ah < HEAD_H + 60 {
            return;
        }
        backdrop(p, self.area, cx.g);
        let h = self.head(t);
        let cy = ay + 14 + H_SEARCH / 2;
        t.draw(p, ax + PAD_X, cy, tr(Str::Windows), Ink::new(PX_TITLE, fg()).bold());
        if let Some(x) = h.count {
            let mut buf = self.scratch.borrow_mut();
            buf.clear();
            self.count_text(&mut buf);
            t.draw(p, x, cy + 1, &buf, Ink::new(PX_HINT, dim()));
        }
        field::paint(p, t, &self.field, h.search, Look::Search, true);
        let lit = |hit| self.over == Some(hit);
        if let (Some(g), Some(w)) = (h.group, h.window) {
            ghost(p, t, g, Icon::Group, h.labels.then(|| tr(Str::OvBtnNewGroup)), PX, lit(Hit::NewGroup), 8.0);
            ghost(p, t, w, Icon::Plus, h.labels.then(|| tr(Str::OvActNewWindow)), PX, lit(Hit::NewWindow), 8.0);
        }
        let c = h.close;
        if lit(Hit::Close) {
            p.rrect(c.0, c.1, c.2, c.3, 8.0, WHITE, 0.07);
        }
        icons::paint(p, Icon::Cross, (c.0 + c.2 / 2) as f32, (c.1 + c.3 / 2) as f32, 14.0, 1.5, if lit(Hit::Close) { fg() } else { dim() }, 1.0);
        fill(p, ax, ay + HEAD_H - 1, aw, 1, WHITE, 0.07);

        let (vy0, vy1) = (ay + HEAD_H, ay + ah);
        let off = vy0 - self.scroll;
        let mut q = clipped(p, vy0, vy1);
        let q = &mut q;
        let selected = self.sel_card().map(|i| self.cards[i].id);
        let content = self.layout(|it| match it {
            Item::Sec(s, (x, y, w, hh)) => {
                if y + off + hh < vy0 || y + off > vy1 {
                    return;
                }
                self.paint_section(q, t, s, (x, y + off, w, hh));
            }
            Item::Card(ci, r) => {
                if r.1 + off + r.3 < vy0 || r.1 + off > vy1 {
                    return;
                }
                let c = &self.cards[ci];
                let lift = self.lift(c.id);
                let gc = c.group.and_then(|g| self.groups.get(g as usize)).map(|g| g.color);
                let state = CardState { over: lift != 0, close_lit: self.over == Some(Hit::CardClose(c.id)), selected: selected == Some(c.id), closable: self.cards.len() > 1, hue: gc };
                let shown = q.fade;
                if self.dragged(c.id) {
                    q.fade = shown * DRAGGED;
                }
                paint_card(q, t, (r.0, r.1 + off + lift, r.2, r.3), c, c.current, &state, ci);
                q.fade = shown;
            }
            Item::Tile((x, y, w, hh)) => {
                if y + off + hh >= vy0 && y + off <= vy1 {
                    paint_tile(q, t, (x, y + off, w, hh), self.over == Some(Hit::Tile) || self.drop == Some(Drop::Tile));
                }
            }
            Item::Empty((x, y, w, hh)) => {
                if y + off + hh >= vy0 && y + off <= vy1 {
                    let msg = tr(Str::OvLooseEmpty);
                    dashed(q, (x, y + off, w, hh), 10, WHITE, 0.07);
                    t.draw(q, x + (w - t.width(msg, PX)) / 2, y + off + hh / 2, msg, Ink::new(PX, faint()));
                }
            }
            Item::Nothing(y) => {
                let mut buf = self.scratch.borrow_mut();
                buf.clear();
                let _ = write!(buf, "{}{}{}", tr(Str::OvNoneBefore), self.field.text().trim(), tr(Str::OvNoneAfter));
                let msg = t.fit(&buf, PX, aw - 2 * PAD_X);
                t.draw(q, ax + (aw - t.width(&msg, PX)) / 2, y + off + 9, &msg, Ink::new(PX, dim()));
            }
        });
        if let Some((ty, th)) = thumb(content, vy1 - vy0, self.scroll) {
            q.rrect(ax + aw - 8, vy0 + ty, 5, th, 2.5, WHITE, 0.16);
        }
    }

    fn draw_grid(&self, p: &mut Paint, grid: &mut dyn Grid, _: &Cx) {
        let (ax, ay, aw, ah) = self.area;
        if aw < 120 || ah < HEAD_H + 60 {
            return;
        }
        let (vy0, vy1) = (ay + HEAD_H, ay + ah);
        let off = vy0 - self.scroll;
        let fade = p.fade;
        let mut q = clipped(p, vy0, vy1);
        let mut rows = self.rows.borrow_mut();
        let (cw, lh) = grid.metrics(PREV_SCALE);
        let pitch = lh.max((10.5 * 1.55_f32).round() as i32);
        self.layout(|it| {
            let Item::Card(ci, r) = it else { return };
            let c = &self.cards[ci];
            let (x, y) = (r.0, r.1 + off + self.lift(c.id));
            if y + PREV_H < vy0 || y > vy1 {
                return;
            }
            let fade = if self.dragged(c.id) { fade * DRAGGED } else { fade };
            let (px, inner) = (x + 1 + PREV_PAD_X, r.2 - 2 - 2 * PREV_PAD_X);
            let (top, bottom) = (y + 1, y + 1 + PREV_H);
            let lines = ((PREV_H - PREV_PAD_Y) / pitch + 1).max(1) as usize;
            rows.clear();
            let running = grid.tail(c.id, lines, &mut rows);
            for (k, line) in rows.lines().rev().enumerate() {
                let cy = bottom - PREV_PAD_Y - pitch * k as i32 - pitch / 2;
                if cy - pitch / 2 < top || cy - lh / 2 < vy0 || cy - lh / 2 + lh > vy1 {
                    continue;
                }
                if line.is_empty() {
                    continue;
                }
                let mask = (((cy - top) as f32) / (PREV_FADE * PREV_H as f32)).clamp(0.0, 1.0) * fade;
                let base = if k == 0 { if running { accent() } else { fg() } } else { PREV_INK };
                let ink = [0, 1, 2].map(|i| CARD_BG[i] + (base[i] - CARD_BG[i]) * mask);
                let text = overlay::fit(line, inner, |s| s.chars().count() as i32 * cw);
                grid.text(&mut q, px, cy, &text, PREV_SCALE, ink);
            }
        });
        let _ = ax;
    }
}

const BACKDROP: f32 = 0.985;

fn backdrop(p: &mut Paint, (x, y, w, h): Rect, g: Geo) {
    let bg = palette::unit(palette::BG);
    let r = if g.square { 0 } else { chrome::RADIUS as i32 };
    if y + h >= g.h && r > 0 {
        let edge = y + h - r;
        fill(p, x, y, w, edge - y, bg, BACKDROP);
        let (ww, wh, rf) = (g.w as f32, g.h as f32, r as f32);
        p.shape(x, edge, x + w, y + h, bg, BACKDROP, &|px, py| if py < wh - rf { 1.0 } else { (0.5 - rounded_rect(px, py, ww, wh, rf)).clamp(0.0, 1.0) });
    } else {
        fill(p, x, y, w, h, bg, BACKDROP);
    }
}

fn slab(p: &mut Paint, (x, y, w, h): Rect, r: i32, c: [f32; 3], a: f32) {
    let r = r.min(h / 2).min(w / 2);
    if w <= 0 || h <= 0 {
        return;
    }
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let cov = |px: f32, py: f32| (0.5 - rounded_rect(px - fx, py - fy, fw, fh, r as f32)).clamp(0.0, 1.0);
    fill(p, x, y + r, w, h - 2 * r, c, a);
    p.shape(x, y, x + w, y + r, c, a, &cov);
    p.shape(x, y + h - r, x + w, y + h, c, a, &cov);
}

fn frame(p: &mut Paint, (x, y, w, h): Rect, r: i32, c: [f32; 3], a: f32) {
    let r = r.min(h / 2).min(w / 2);
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let line = |px: f32, py: f32| {
        let d = rounded_rect(px - fx, py - fy, fw, fh, r as f32);
        (0.5 - d).clamp(0.0, 1.0) * (d + 1.5).clamp(0.0, 1.0)
    };
    for (cx, cy) in [(x, y), (x + w - r, y), (x, y + h - r), (x + w - r, y + h - r)] {
        p.shape(cx, cy, cx + r, cy + r, c, a, &line);
    }
    fill(p, x + r, y, w - 2 * r, 1, c, a);
    fill(p, x + r, y + h - 1, w - 2 * r, 1, c, a);
    fill(p, x, y + r, 1, h - 2 * r, c, a);
    fill(p, x + w - 1, y + r, 1, h - 2 * r, c, a);
}

fn dashed(p: &mut Paint, (x, y, w, h): Rect, r: i32, c: [f32; 3], a: f32) {
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let line = |px: f32, py: f32| {
        let d = rounded_rect(px - fx, py - fy, fw, fh, r as f32);
        (0.5 - d).clamp(0.0, 1.0) * (d + 1.5).clamp(0.0, 1.0)
    };
    for (cx, cy) in [(x, y), (x + w - r, y), (x, y + h - r), (x + w - r, y + h - r)] {
        p.shape(cx, cy, cx + r, cy + r, c, a, &line);
    }
    let mut at = x + r;
    while at < x + w - r {
        let len = 6.min(x + w - r - at);
        fill(p, at, y, len, 1, c, a);
        fill(p, at, y + h - 1, len, 1, c, a);
        at += 10;
    }
    let mut at = y + r;
    while at < y + h - r {
        let len = 6.min(y + h - r - at);
        fill(p, x, at, 1, len, c, a);
        fill(p, x + w - 1, at, 1, len, c, a);
        at += 10;
    }
}

#[allow(clippy::too_many_arguments)]
fn ghost(p: &mut Paint, t: &Text, (x, y, w, h): Rect, icon: Icon, label: Option<&str>, px: f32, lit: bool, r: f32) {
    if lit {
        p.rrect(x, y, w, h, r, WHITE, 0.07);
    }
    p.outline(x, y, w, h, r, WHITE, 0.07);
    let ink = if lit { fg() } else { dim() };
    let cy = y + h / 2;
    match label {
        Some(l) => {
            icons::paint(p, icon, (x + 1 + 9) as f32 + 7.0, cy as f32, 14.0, 1.5, ink, 1.0);
            t.draw(p, x + 1 + 9 + 14 + 6, cy, l, Ink::new(px, ink));
        }
        None => icons::paint(p, icon, (x + w / 2) as f32, cy as f32, 14.0, 1.5, ink, 1.0),
    }
}

impl Overview {
    fn paint_section(&self, p: &mut Paint, t: &Text, s: &Sec, r: Rect) {
        let (x, y, w, _) = r;
        let group = s.group.and_then(|g| self.groups.get(g));
        if let Some(g) = group {
            slab(p, r, 14, group_color(g.color), 0.05);
        }
        if self.drop == Some(Drop::Section(s.group)) {
            let c = group.map_or_else(accent, |g| group_color(g.color));
            slab(p, r, 14, c, if group.is_some() { 0.05 } else { 0.10 });
            dashed(p, r, 14, c, 0.7);
        }
        let cy = y + 1 + SEC_PAD + SEC_HEAD / 2;
        let mut at = x + 1 + SEC_PAD;
        let add = s.group.map(|_| self.add_box(t, r));
        let limit = add.map_or(x + w - 1 - SEC_PAD, |b| b.0 - 10);
        match group {
            Some(g) => {
                let (chip, name) = self.chip(t, r, g);
                let lit = s.group.is_some_and(|i| self.over == Some(Hit::Chip(i)));
                if lit {
                    slab(p, chip, 8, group_color(g.color), 0.14);
                }
                p.disc((at + 9) as f32 + 4.0, cy as f32, 4.0, group_color(g.color), 1.0);
                t.draw(p, at + 9 + 8 + 6, cy, &name, Ink::new(PX, if lit { fg() } else { dim() }).medium());
                at += chip.2;
            }
            None => {
                let l = tr(Str::OvLoose);
                t.draw(p, at, cy, l, Ink::new(PX, dim()).bold());
                at += t.width(l, PX);
            }
        }
        let n = self.section_count(s.group);
        let mut buf = self.scratch.borrow_mut();
        buf.clear();
        let _ = write!(buf, "{n} {}", if n == 1 { tr(Str::OvWindow1) } else { tr(Str::OvWindowsN) });
        if at + 10 + t.width(&buf, PX_HINT) <= limit {
            t.draw(p, at + 10, cy + 1, &buf, Ink::new(PX_HINT, dim()));
        }
        if let (Some(g), Some(b)) = (s.group, add) {
            ghost(p, t, b, Icon::Plus, Some(tr(Str::OvBtnAdd)), PX_HINT, self.over == Some(Hit::Add(g)), 8.0);
        }
    }
}

struct CardState {
    over: bool,
    close_lit: bool,
    selected: bool,
    closable: bool,
    hue: Option<u8>,
}

fn paint_card(p: &mut Paint, t: &Text, r: Rect, c: &Card, active: bool, s: &CardState, number: usize) {
    let (x, y, w, _) = r;
    slab(p, r, 12, CARD_BG, 1.0);
    if active {
        frame(p, (x - 1, y - 1, w + 2, r.3 + 2), 13, accent(), 0.25);
        frame(p, r, 12, accent(), 0.70);
    } else {
        frame(p, r, 12, WHITE, if s.selected { 0.34 } else if s.over { 0.18 } else { 0.07 });
        if s.selected {
            frame(p, (x - 1, y - 1, w + 2, r.3 + 2), 13, WHITE, 0.08);
        }
    }
    let fy = y + 1 + PREV_H;
    fill(p, x + 1, fy, w - 2, 1, WHITE, 0.07);
    let cy = fy + 1 + 9 + 9;
    status_icon(p, c.status, (x + 19) as f32, cy as f32, active);
    let close = (x + w - 1 - 10 - 18, cy - 9, 18, 18);
    if s.over && s.closable {
        if s.close_lit {
            p.rrect(close.0, close.1, close.2, close.3, 5.0, WHITE, 0.12);
        }
        icons::paint(p, Icon::Cross, (close.0 + 9) as f32, cy as f32, 12.0, 1.6, if s.close_lit { fg() } else { dim() }, 1.0);
    }
    let mut right = close.0 - 8;
    let mut buf = [0u8; 20];
    if number < 9 {
        let n = overlay::dec(number + 1, &mut buf);
        let kw = kbd_width(t, Cap::Text(n));
        kbd(p, t, right - kw, cy, Cap::Text(n), 1.0);
        right -= kw + 8;
    }
    if c.panes > 1 {
        let n = overlay::dec(c.panes as usize, &mut buf);
        let bw = t.width(n, PX_KBD) + 10;
        p.rrect(right - bw, cy - 8, bw, 16, 5.0, WHITE, 0.07);
        t.draw(p, right - bw + 5, cy, n, Ink::new(PX_KBD, dim()));
        right -= bw + 8;
    }
    if c.unread && !c.current {
        p.disc((right - 3) as f32, cy as f32, 3.0, palette::unit(palette::CYAN), 1.0);
        right -= 6 + 8;
    }
    let title = t.fit(&c.title, PX, (right - (x + 35)).max(20));
    t.draw(p, x + 35, cy, &title, Ink::new(PX, fg()).medium());
    if !c.meta.is_empty() {
        let meta = t.fit(&c.meta, PX_SMALL, w - 2 - 24);
        t.draw(p, x + 12, fy + FOOT_H + 8, &meta, Ink::new(PX_SMALL, dim()));
    }
    let _ = s.hue;
}

fn status_icon(p: &mut Paint, st: Status, cx: f32, cy: f32, active: bool) {
    match st {
        Status::Idle => icons::paint(p, Icon::Prompt, cx, cy, 14.0, 1.5, if active { accent() } else { dim() }, 1.0),
        Status::Running => {
            let a = accent();
            p.shape(cx as i32 - 8, cy as i32 - 8, cx as i32 + 9, cy as i32 + 9, a, 1.0, &|px, py| {
                let (dx, dy) = (px - cx, py - cy);
                let ring = (0.9 - (dx.hypot(dy) - 5.0).abs()).clamp(0.0, 1.0);
                if dx >= 0.0 && dy <= 0.0 { ring } else { ring * 0.28 }
            });
        }
        Status::Agent(a, s) => icons::agent(p, a, s, cx, cy, 16.0, 1.0),
        Status::Remote => p.disc(cx, cy, 4.0, palette::unit(palette::CYAN), 1.0),
        Status::Failed => p.disc(cx, cy, 3.5, palette::unit(palette::RED), 1.0),
    }
}

fn paint_tile(p: &mut Paint, t: &Text, r: Rect, lit: bool) {
    let (x, y, w, h) = r;
    let ink = if lit { accent() } else { dim() };
    if lit {
        slab(p, r, 14, accent(), 0.06);
        dashed(p, r, 14, accent(), 0.7);
    } else {
        dashed(p, r, 14, WHITE, 0.14);
    }
    let title = tr(Str::OvBtnNewGroup);
    let tw = 14 + 6 + t.width(title, PX);
    let tx = x + (w - tw) / 2;
    let cy = y + 1 + (h - 2) / 4;
    icons::paint(p, Icon::Plus, (tx + 7) as f32, cy as f32, 14.0, 1.5, ink, 1.0);
    t.draw(p, tx + 14 + 6, cy, title, Ink::new(PX, ink).bold());
    let hint = tr(Str::OvTileHint);
    t.draw(p, x + (w - t.width(hint, PX_HINT)) / 2, y + 1 + (h - 2) * 3 / 4, hint, Ink::new(PX_HINT, ink).alpha(0.8));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ui::overlay::NoGrid, platform::Mods};

    const G: Geo = Geo { w: 900, h: 620, square: false };
    const AREA: Rect = (220, 42, 680, 550);

    fn card(id: u32, title: &str, group: Option<u8>) -> Card {
        Card { id, group, title: title.into(), meta: "~/lab/axon".into(), panes: 1, ..Card::default() }
    }

    fn sample() -> Overview {
        let cards = vec![card(1, "arcton", Some(0)), card(2, "servidor", Some(0)), card(3, "pruebas", Some(0)), card(4, "notas", Some(1)), Card { current: true, ..card(5, "~", None) }];
        let groups = vec![Group { name: "arcton".into(), color: 1 }, Group { name: "docs".into(), color: 3 }];
        Overview::new(cards, groups, AREA)
    }

    fn key(sym: u32) -> Key {
        Key { sym, ..Key::default() }
    }

    fn typed(s: &str) -> Key {
        Key { sym: s.chars().next().unwrap() as u32, text: s.into(), ..Key::default() }
    }

    fn alt(c: char) -> Key {
        Key { sym: c as u32, mods: Mods { alt: true, ..Mods::default() }, ..Key::default() }
    }

    #[test]
    fn columns_follow_the_reference_auto_fill_of_210_px_with_12_between() {
        assert_eq!(columns(827), 3);
        assert_eq!(column_width(827, 3), 267);
        assert_eq!(columns(607), 2);
        assert_eq!(column_width(607, 2), 297);
        assert_eq!(columns(100), 1);
        assert_eq!(columns(431), 1);
        assert_eq!(columns(432), 2);
        assert_eq!(columns(653), 2);
        assert_eq!(columns(654), 3);
        for w in 210..2000 {
            let c = columns(w);
            assert!(c == 1 || column_width(w, c) >= MIN_COL, "{w}");
            assert!(c * column_width(w, c) + (c - 1) * GAP <= w.max(MIN_COL));
        }
        assert_eq!(grid_width(899), 899 - 40 - 2 - 20);
    }

    #[test]
    fn a_card_is_178_px_high_and_a_row_of_cards_makes_the_reference_section() {
        assert_eq!(CARD_H, 178);
        assert_eq!(HEAD_H, 57, "14 + 30 + 12 + the hairline");
        let mut heights = Vec::new();
        let o = Overview::new(vec![card(1, "a", Some(0)), card(2, "b", Some(0)), card(3, "c", Some(0))], vec![Group { name: "g".into(), color: 1 }], (0, 42, 900, 550));
        o.layout(|it| {
            if let Item::Sec(s, r) = it
                && s.group.is_some()
            {
                heights.push(r.3);
            }
        });
        assert_eq!(heights, [236], "three cards in the three columns of a wide body");
        let narrow = Overview { area: (0, 42, 600, 550), ..o };
        narrow.layout(|it| {
            if let Item::Sec(s, r) = it
                && s.group.is_some()
            {
                heights = vec![r.3];
            }
        });
        assert_eq!(heights, [236 + 178 + 12], "the third card goes to a second row");
    }

    #[test]
    fn cards_sit_in_their_sections_in_a_grid_and_the_tile_ends_the_list() {
        let o = sample();
        let (mut secs, mut cards, mut tile) = (Vec::new(), Vec::new(), None);
        let total = o.layout(|it| match it {
            Item::Sec(s, r) => secs.push((s.group, r)),
            Item::Card(ci, r) => cards.push((o.cards[ci].id, r)),
            Item::Tile(r) => tile = Some(r),
            Item::Empty(_) => panic!("a window is in none"),
            Item::Nothing(_) => panic!("there are windows"),
        });
        assert_eq!(secs.iter().map(|s| s.0).collect::<Vec<_>>(), [Some(0), Some(1), None]);
        assert_eq!(cards.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
        assert_eq!(cards[0].1.1, cards[1].1.1);
        assert_eq!(cards[2].1.1, cards[0].1.1 + CARD_H + GAP);
        assert_eq!(cards[2].1.0, cards[0].1.0);
        assert_eq!(cards[1].1.0, cards[0].1.0 + cards[0].1.2 + GAP);
        assert_eq!(secs[1].1.1, secs[0].1.1 + secs[0].1.3 + SEC_GAP);
        let tile = tile.unwrap();
        assert_eq!(tile.1, secs[2].1.1 + secs[2].1.3 + SEC_GAP);
        assert_eq!(total, tile.1 + TILE_H + BODY_BOTTOM);
        assert_eq!(cards[0].1.0, secs[0].1.0 + 1 + SEC_PAD);
        assert!(cards[2].1.1 + CARD_H < secs[0].1.1 + secs[0].1.3 - 12);
    }

    #[test]
    fn the_filter_narrows_the_cards_by_name_directory_group_and_terminal_text() {
        let mut o = sample();
        o.cards[1].meta = "~/servicios · main".into();
        let shown = |o: &Overview| o.order().iter().map(|&i| o.cards[i].id).collect::<Vec<_>>();
        assert_eq!(shown(&o), [1, 2, 3, 4, 5]);
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        for c in "SERV".chars() {
            assert_eq!(o.key(&typed(&c.to_string()), &cx), Out::Redraw);
        }
        assert_eq!(shown(&o), [2], "the name and the directory, case ignored");
        o.field.set("");
        o.lower = "docs".into();
        assert_eq!(shown(&o), [4], "the group's name");
        o.lower = "hmr".into();
        assert!(shown(&o).is_empty());
        o.cards[2].text_hit = true;
        assert_eq!(shown(&o), [3], "the app found it in the terminal's text");
        o.cards[2].text_hit = false;
        let mut seen = (0, 0, 0);
        o.layout(|it| match it {
            Item::Tile(_) => seen.0 += 1,
            Item::Nothing(_) => seen.1 += 1,
            Item::Sec(..) => seen.2 += 1,
            Item::Card(..) | Item::Empty(_) => {}
        });
        assert_eq!(seen, (0, 1, 0));
        o.lower.clear();
        let mut tile = 0;
        o.layout(|it| tile += matches!(it, Item::Tile(_)) as i32);
        assert_eq!(tile, 1);
    }

    #[test]
    fn with_groups_and_no_loose_window_the_section_of_none_stays_and_says_it_is_empty() {
        let groups = vec![Group { name: "a".into(), color: 1 }, Group { name: "b".into(), color: 3 }];
        let mut o = Overview::new(vec![card(1, "x", Some(0)), card(2, "y", Some(1))], groups, AREA);
        let (mut secs, mut empty) = (Vec::new(), Vec::new());
        let total = o.layout(|it| match it {
            Item::Sec(s, r) => secs.push((s.group, r)),
            Item::Empty(r) => empty.push(r),
            _ => {}
        });
        assert_eq!(secs.iter().map(|s| s.0).collect::<Vec<_>>(), [Some(0), Some(1), None]);
        let (none, e) = (secs[2].1, empty[0]);
        assert_eq!(empty.len(), 1);
        assert_eq!(none.3, SEC_FIXED + EMPTY_H, "a head, the box with its margins and the padding");
        assert_eq!((e.0, e.1, e.2, e.3), (none.0 + 1 + SEC_PAD, none.1 + 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP + 6, none.2 - 2 - 2 * SEC_PAD, EMPTY_BOX));
        assert!(total > none.1 + none.3, "the tile follows it");
        o.lower = "x".into();
        let mut n = 0;
        o.layout(|it| n += matches!(it, Item::Empty(_)) as i32);
        assert_eq!(n, 0);
        let none_at_all = Overview::new(vec![], vec![], AREA);
        none_at_all.layout(|it| assert!(!matches!(it, Item::Empty(_))));
    }

    #[test]
    fn contains_ci_ignores_case_and_accents_of_the_pattern_only_as_lowercase() {
        assert!(contains_ci("Servidor ARCTON", "arcton"));
        assert!(contains_ci("~/Lab/Árbol", "árbol"));
        assert!(contains_ci("anything", ""));
        assert!(!contains_ci("abc", "abd"));
        assert!(!contains_ci("", "a"));
        assert!(contains_ci("x [HMR] y", "[hmr]"));
    }

    #[test]
    fn the_arrows_move_between_cards_by_rows_and_through_the_sections() {
        let c = [3, 1, 2];
        assert_eq!(step(&c, 2, 0, Dir::Right), 1);
        assert_eq!(step(&c, 2, 1, Dir::Right), 2, "reading order goes on to the next row");
        assert_eq!(step(&c, 2, 5, Dir::Right), 5, "and stops at the last card");
        assert_eq!(step(&c, 2, 0, Dir::Left), 0);
        assert_eq!(step(&c, 2, 0, Dir::Down), 2);
        assert_eq!(step(&c, 2, 1, Dir::Down), 2, "a shorter last row: the card that is there");
        assert_eq!(step(&c, 2, 2, Dir::Down), 3, "into the next section");
        assert_eq!(step(&c, 2, 3, Dir::Down), 4);
        assert_eq!(step(&c, 2, 5, Dir::Down), 5, "nothing below the last row");
        assert_eq!(step(&c, 2, 5, Dir::Up), 3, "up from the second column into a one-card section");
        assert_eq!(step(&c, 2, 3, Dir::Up), 2, "the last row of the section above, the same column or the last card");
        assert_eq!(step(&c, 2, 1, Dir::Up), 1, "nothing above the first row");
        assert_eq!(step(&c, 2, 4, Dir::Up), 3);
        assert_eq!((step(&c, 2, 3, Dir::First), step(&c, 2, 3, Dir::Last)), (0, 5));
        assert_eq!(step(&[2, 0, 2], 3, 1, Dir::Down), 3);
        assert_eq!(step(&[2, 0, 2], 3, 2, Dir::Up), 0);
        assert_eq!(step(&[4], 1, 1, Dir::Down), 2);
        assert_eq!(step(&[], 2, 0, Dir::Down), 0);
        assert_eq!(step(&[2], 2, 9, Dir::Left), 0, "a position past the end is clamped");
    }

    #[test]
    fn arrow_keys_select_cards_scroll_them_into_view_and_enter_goes_to_the_selected_one() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut o = sample();
        assert_eq!(o.selected_id(), Some(5), "the window on screen is selected when it opens");
        assert_eq!(o.key(&key(sym::UP), &cx), Out::Redraw);
        assert_eq!(o.selected_id(), Some(4));
        o.key(&key(sym::UP), &cx);
        o.key(&key(sym::UP), &cx);
        assert_eq!(o.selected_id(), Some(1), "back to the first card");
        assert!(o.scroll <= 8, "the first row's section head is in view");
        assert_eq!(o.key(&key(sym::RETURN), &cx), Out::Run(Cmd::Go(1).encode()));
        o.key(&key(sym::END), &cx);
        assert_eq!(o.selected_id(), Some(1), "End is the filter's, without Ctrl");
        let ctrl_end = Key { sym: sym::END, mods: Mods { ctrl: true, ..Mods::default() }, ..Key::default() };
        o.key(&ctrl_end, &cx);
        assert_eq!(o.selected_id(), Some(5));
        assert!(o.scroll > 0, "the last card is below the fold of a 550 px workspace and was scrolled to");
        let card_bottom = {
            let mut b = 0;
            o.layout(|it| {
                if let Item::Card(ci, r) = it
                    && o.cards[ci].id == 5
                {
                    b = r.1 + r.3;
                }
            });
            b
        };
        assert!(card_bottom - o.scroll <= o.view_h(), "the selected card ends inside the viewport");
        o.key(&key(sym::LEFT), &cx);
        assert_eq!(o.selected_id(), Some(4));
        o.key(&typed("x"), &cx);
        o.key(&key(sym::LEFT), &cx);
        assert_eq!(o.field.caret(), 0);
        let mut o = sample();
        o.key(&key(sym::TAB), &cx);
        assert_eq!(o.selected_id(), Some(1), "after the last, the first");
        let back = Key { sym: sym::TAB, mods: Mods { shift: true, ..Mods::default() }, ..Key::default() };
        o.key(&back, &cx);
        assert_eq!(o.selected_id(), Some(5), "before the first, the last");
        o.key(&back, &cx);
        assert_eq!(o.selected_id(), Some(4));
    }

    #[test]
    fn the_filter_keeps_the_selection_on_a_shown_card_and_enter_opens_the_first_when_it_is_gone() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut o = sample();
        for c in "pru".chars() {
            o.key(&typed(&c.to_string()), &cx);
        }
        assert_eq!(o.order().len(), 1);
        assert_eq!(o.selected_id(), None, "the selected window (5) is filtered out");
        assert_eq!(o.key(&key(sym::RETURN), &cx), Out::Run(Cmd::Go(3).encode()), "Enter takes the first shown");
        for c in "zz".chars() {
            o.key(&typed(&c.to_string()), &cx);
        }
        assert_eq!(o.key(&key(sym::RETURN), &cx), Out::None);
        assert_eq!(o.key(&key(sym::DOWN), &cx), Out::None);
    }

    #[test]
    fn escape_clears_the_filter_first_and_closes_after_that() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut o = sample();
        assert!(!o.handles_escape(), "nothing typed: the stack closes it");
        o.key(&typed("a"), &cx);
        assert!(o.handles_escape(), "the filter has text: Esc is the filter's");
        o.field.set("");
        o.lower.clear();
        assert!(!o.handles_escape());
        assert_eq!(o.key(&alt('o'), &cx), Out::Close);
        assert_eq!(o.key(&alt('n'), &cx), Out::Act(Cmd::NewWindow.encode()));
        assert_eq!(o.key(&alt('2'), &cx), Out::Run(Cmd::Go(2).encode()));
        assert_eq!(o.key(&alt('9'), &cx), Out::None, "there is no ninth window");
        assert_eq!(o.key(&alt('z'), &cx), Out::None, "other chords are swallowed");
    }

    #[test]
    fn commands_survive_the_trip_through_a_u32() {
        for c in [Cmd::Go(7), Cmd::Go(MASK - 1), Cmd::Close(0), Cmd::NewWindow, Cmd::NewGroup(None), Cmd::NewGroup(Some(3)), Cmd::AddTo(5), Cmd::EditGroup(2)] {
            assert_eq!(Cmd::decode(c.encode()), Some(c), "{c:?}");
        }
        assert_eq!(Cmd::decode(0), None);
        assert_eq!(Cmd::decode(9 << 24), None);
    }

    #[test]
    fn the_header_drops_what_does_not_fit_and_keeps_the_filter_and_the_cross() {
        let (tw, cw, gw, ww) = (68, 120, 76, 88);
        let wide = head((0, 42, 900, 550), tw, cw, gw, ww);
        assert!(wide.count.is_some() && wide.labels && wide.group.is_some() && wide.window.is_some());
        assert_eq!(wide.search.2, SEARCH_W);
        assert_eq!(wide.close.0 + wide.close.2, 900 - PAD_X);
        let (g, w) = (wide.group.unwrap(), wide.window.unwrap());
        assert_eq!(w.0 + w.2 + HEAD_GAP, wide.close.0, "10 px between the buttons and the cross");
        assert_eq!(g.0 + g.2 + HEAD_GAP, w.0);
        assert_eq!((g.2, w.2), (ghost_width(gw), ghost_width(ww)));
        assert!(wide.search.0 + wide.search.2 < g.0, "the filter is left of the buttons");
        let mid = head((220, 42, 680, 550), tw, cw, gw, ww);
        assert!(mid.count.is_none() && mid.labels && mid.group.is_some());
        let small = head((0, 42, 460, 550), tw, cw, gw, ww);
        assert!(!small.labels && small.group.is_some_and(|r| r.2 == BTN_H));
        let tiny = head((0, 42, 308, 550), tw, cw, gw, ww);
        assert!(tiny.group.is_none() && tiny.window.is_none());
        assert!(tiny.search.2 >= 40 && tiny.search.0 + tiny.search.2 <= tiny.close.0, "{tiny:?}");
        for h in [wide, mid, small, tiny] {
            assert!(h.search.1 >= 42 && h.search.1 + h.search.3 <= 42 + HEAD_H);
            assert!(h.close.1 >= 42 && h.close.1 + h.close.3 <= 42 + HEAD_H);
        }
    }

    #[test]
    fn the_scrollbar_thumb_is_in_proportion_and_ends_at_the_track() {
        assert_eq!(thumb(400, 500, 0), None);
        let (top, h) = thumb(1000, 500, 0).unwrap();
        assert_eq!((top, h), (0, 250));
        assert_eq!(thumb(1000, 500, 500), Some((250, 250)));
        assert_eq!(thumb(1000, 500, 9999).map(|t| t.0 + t.1), Some(500), "scrolling past the end is the end");
        assert_eq!(thumb(1_000_000, 500, 0).unwrap().1, 20, "never smaller than a grip");
    }

    #[test]
    fn clicks_go_where_the_things_are_drawn_and_run_on_release() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut o = sample().shown();
        let mut card1 = None;
        o.layout(|it| {
            if let Item::Card(ci, r) = it
                && o.cards[ci].id == 2
            {
                card1 = Some(r);
            }
        });
        let r = card1.unwrap();
        let (x, y) = ((r.0 + 40) as f32, (r.1 + 30 + AREA.1 + HEAD_H - o.scroll) as f32);
        let click = |x, y, pressed| Click { x, y, pressed, time: 0 };
        assert_eq!(o.pointer(x, y, &cx), Out::Redraw);
        assert_eq!(o.over, Some(Hit::Card(2)));
        assert_eq!(o.cursor(x, y, &cx), Cursor::Pointer);
        assert_eq!(o.button(click(x, y, true), &cx), Out::Redraw);
        assert_eq!(o.selected_id(), Some(2), "a press selects the card");
        assert_eq!(o.button(click(x, y, false), &cx), Out::Run(Cmd::Go(2).encode()));
        o.button(click(x, y, true), &cx);
        assert_eq!(o.button(click(x, 5.0, false), &cx), Out::Redraw);
        let close = Overview::close_box(r);
        let (cx_, cy_) = ((close.0 + 9) as f32, (close.1 + 9 + AREA.1 + HEAD_H - o.scroll) as f32);
        o.pointer(cx_, cy_, &cx);
        assert_eq!(o.over, Some(Hit::CardClose(2)));
        o.button(click(cx_, cy_, true), &cx);
        assert_eq!(o.button(click(cx_, cy_, false), &cx), Out::Act(Cmd::Close(2).encode()));
        let one = Overview::new(vec![Card { current: true, ..card(1, "a", None) }], vec![], AREA);
        let mut r1 = (0, 0, 0, 0);
        one.layout(|it| {
            if let Item::Card(_, r) = it {
                r1 = r;
            }
        });
        let close = Overview::close_box(r1);
        assert_eq!(one.hit_at(&text, (close.0 + 9) as f32, (close.1 + 9 + AREA.1 + HEAD_H) as f32), Some(Hit::Card(1)));
        let h = o.head(&text);
        let mid = |r: Rect| ((r.0 + r.2 / 2) as f32, (r.1 + r.3 / 2) as f32);
        let go = |o: &mut Overview, at: (f32, f32)| {
            o.button(click(at.0, at.1, true), &cx);
            o.button(click(at.0, at.1, false), &cx)
        };
        assert_eq!(go(&mut o, mid(h.window.unwrap())), Out::Act(Cmd::NewWindow.encode()));
        assert_eq!(go(&mut o, mid(h.close)), Out::Close);
        o.sel = Some(4);
        assert_eq!(go(&mut o, mid(h.group.unwrap())), Out::Act(Cmd::NewGroup(None).encode()), "the dialog opens empty, not around the selected window");
        assert_eq!(o.cursor(mid(h.search).0, mid(h.search).1, &cx), Cursor::Text);
        let mut sec0 = None;
        o.layout(|it| {
            if let Item::Sec(s, r) = it
                && s.group == Some(0)
            {
                sec0 = Some(r);
            }
        });
        let b = o.add_box(&text, sec0.unwrap());
        let at = (mid(b).0, mid(b).1 + (AREA.1 + HEAD_H - o.scroll) as f32);
        assert_eq!(go(&mut o, at), Out::Act(Cmd::AddTo(0).encode()));
        let (chip, _) = o.chip(&text, sec0.unwrap(), &o.groups[0]);
        assert_eq!((chip.2 > 9 + 8 + 6 + 9, chip.3), (true, SEC_HEAD));
        let at = (mid(chip).0, mid(chip).1 + (AREA.1 + HEAD_H - o.scroll) as f32);
        o.pointer(at.0, at.1, &cx);
        assert_eq!((o.over, o.cursor(at.0, at.1, &cx)), (Some(Hit::Chip(0)), Cursor::Pointer));
        assert_eq!(go(&mut o, at), Out::Act(Cmd::EditGroup(0).encode()));
        assert!(chip.0 + chip.2 < b.0, "the chip ends before the add button");
        assert!(o.contains(500.0, 300.0, &cx) && !o.contains(100.0, 300.0, &cx));
        assert_eq!(o.hit_at(&text, 100.0, 300.0), None);
    }

    #[test]
    fn a_card_carried_to_a_section_or_the_tile_goes_there_and_esc_puts_it_back() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut o = Overview { area: (AREA.0, AREA.1, AREA.2, 1400), ..sample().shown() };
        let click = |x, y, pressed| Click { x, y, pressed, time: 0 };
        let find = |o: &Overview| {
            let (mut card, mut docs, mut tile, mut none) = ((0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0));
            o.layout(|it| match it {
                Item::Card(ci, r) if o.cards[ci].id == 5 => card = r,
                Item::Sec(s, r) if s.group == Some(1) => docs = r,
                Item::Sec(s, r) if s.group.is_none() => none = r,
                Item::Tile(r) => tile = r,
                _ => {}
            });
            let at = |r: Rect| ((r.0 + 40) as f32, (r.1 + 6 + AREA.1 + HEAD_H - o.scroll) as f32);
            (at(card), at(docs), at(tile), at(none))
        };
        let (card, ..) = find(&o);
        o.button(click(card.0, card.1, true), &cx);
        assert_eq!(o.drag.map(|d| (d.id, d.moved)), Some((5, false)));
        assert_eq!(o.pointer(card.0 + 2.0, card.1 + 1.0, &cx), Out::Redraw, "the lift only");
        assert_eq!(o.drag.map(|d| d.moved), Some(false), "under 5 px it is not a drag");
        assert_eq!(o.button(click(card.0, card.1, false), &cx), Out::Run(Cmd::Go(5).encode()));
        assert!(o.drag.is_none());
        let (card, docs, ..) = find(&o);
        o.button(click(card.0, card.1, true), &cx);
        o.pointer(docs.0, docs.1, &cx);
        assert_eq!((o.drag.map(|d| d.moved), o.drop, o.over), (Some(true), Some(Drop::Section(Some(1))), None), "the pointer lights nothing while it carries");
        assert!(o.dragged(5) && !o.dragged(4));
        assert_eq!(o.button(click(docs.0, docs.1, false), &cx), Out::Act(Cmd::Move.encode()));
        assert_eq!((o.dropped.take(), o.drag, o.drop), (Some((5, Some(1))), None, None));
        let (card, _, _, none) = find(&o);
        o.button(click(card.0, card.1, true), &cx);
        o.pointer(none.0, none.1, &cx);
        assert_eq!(o.drop, Some(Drop::Section(None)));
        assert_eq!(o.button(click(none.0, none.1, false), &cx), Out::Act(Cmd::Move.encode()));
        assert_eq!(o.dropped.take(), Some((5, None)));
        let (card, _, tile, _) = find(&o);
        o.button(click(card.0, card.1, true), &cx);
        o.pointer(tile.0, tile.1, &cx);
        assert_eq!(o.drop, Some(Drop::Tile));
        assert_eq!(o.button(click(tile.0, tile.1, false), &cx), Out::Act(Cmd::NewGroup(Some(5)).encode()));
        let (card, docs, ..) = find(&o);
        o.button(click(card.0, card.1, true), &cx);
        o.pointer(docs.0, docs.1, &cx);
        assert!(o.handles_escape());
        assert_eq!(o.key(&typed("x"), &cx), Out::None);
        assert_eq!(o.key(&key(sym::ESCAPE), &cx), Out::Redraw);
        assert_eq!((o.drag, o.drop, o.handles_escape()), (None, None, false));
        assert_eq!(o.button(click(docs.0, docs.1, false), &cx), Out::Redraw);
        assert_eq!(o.dropped, None);
        o.button(click(card.0, card.1, true), &cx);
        o.pointer(card.0, AREA.1 as f32 + 10.0, &cx);
        assert_eq!(o.drop, None);
        assert_eq!(o.button(click(card.0, AREA.1 as f32 + 10.0, false), &cx), Out::Redraw);
        assert_eq!(o.dropped, None);
        let r = Overview::close_box(find_card(&o, 2));
        let (cx_, cy_) = ((r.0 + 9) as f32, (r.1 + 9 + AREA.1 + HEAD_H - o.scroll) as f32);
        o.pointer(cx_, cy_, &cx);
        o.button(click(cx_, cy_, true), &cx);
        assert_eq!(o.drag, None);
    }

    fn find_card(o: &Overview, id: u32) -> Rect {
        let mut r = (0, 0, 0, 0);
        o.layout(|it| {
            if let Item::Card(ci, b) = it
                && o.cards[ci].id == id
            {
                r = b;
            }
        });
        r
    }

    #[test]
    fn the_wheel_scrolls_the_body_inside_its_range() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut o = sample().shown();
        let max = o.max_scroll();
        assert!(max > 100, "{max}");
        assert_eq!(o.scroll(60.0, 400.0, 300.0, &cx), Out::Redraw);
        assert_eq!(o.scroll, 60);
        assert_eq!(o.scroll(-9999.0, 400.0, 300.0, &cx), Out::Redraw);
        assert_eq!(o.scroll, 0);
        assert_eq!(o.scroll(-5.0, 400.0, 300.0, &cx), Out::None);
        o.scroll(99999.0, 400.0, 300.0, &cx);
        assert_eq!(o.scroll, max);
        o.cards.truncate(1);
        o.settle();
        assert_eq!(o.scroll, o.max_scroll());
    }

    fn painted(o: &Overview) -> Vec<u32> {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        let mut fb = vec![0u32; 900 * 620];
        let mut p = Paint { fb: &mut fb, w: 900, h: 620, ox: 0, oy: 0, fade: 1.0 };
        o.draw(&mut p, &cx);
        o.draw_grid(&mut p, &mut NoGrid, &cx);
        fb
    }

    #[test]
    fn the_overview_covers_its_workspace_only_and_fades_in() {
        let fb = painted(&sample().shown());
        let at = |x: usize, y: usize| fb[y * 900 + x];
        assert_eq!(at(100, 300), 0, "the panel of windows is not painted over");
        assert_eq!(at(500, 10), 0, "nor the title bar");
        assert_eq!(at(500, 610), 0, "nor the status bar below the workspace");
        assert!(at(235, 70) >> 24 >= 0xf8, "the backdrop is nearly solid");
        let covered = fb.iter().filter(|&&px| px >> 24 != 0).count();
        assert!(covered > 600 * 500, "{covered}");
        assert!(painted(&sample()).iter().all(|&px| px == 0));
    }

    #[test]
    fn the_cards_the_filter_and_the_states_each_paint_differently() {
        let base = painted(&sample().shown());
        let differs = |o: &Overview| painted(o).iter().zip(&base).filter(|(a, b)| a != b).count();
        assert!(differs(&sample().shown().state("serv", None, None, 0)) > 20_000, "a filter removes cards");
        assert!(differs(&sample().shown().state("", Some(2), None, 0)) > 100, "the selection has an outline");
        assert!(differs(&sample().shown().state("", None, Some(1), 0)) > 100, "the pointer lifts and lights a card");
        assert!(differs(&sample().shown().over_close(1)) > 50);
        assert!(differs(&sample().shown().over_button(0)) > 50);
        let tile_hover = differs(&sample().shown().over_button(3));
        assert!(tile_hover == 0, "the tile is below the fold unscrolled: {tile_hover} pixels differ, the tile is at {:?}, the viewport {} tall", {
            let mut at = None;
            sample().layout(|it| if let Item::Tile(r) = it { at = Some(r) });
            at
        }, sample().view_h());
        let max = sample().max_scroll();
        assert!(differs(&sample().shown().state("", None, None, max)) > 20_000);
        assert!(differs(&sample().shown().state("", None, None, max).over_button(3)) > 20_000);
        assert!(differs(&sample().shown().state("zzzz", None, None, 0)) > 20_000, "the message");
    }

    #[test]
    fn a_narrow_or_short_workspace_paints_without_overflowing_the_buffer() {
        let text = Text::load();
        let cx = Cx { g: G, text: &text };
        for area in [(220, 42, 308, 550), (0, 42, 900, 550), (600, 42, 300, 200), (0, 42, 120, 120), (0, 42, 50, 50)] {
            let mut o = sample().shown();
            o.area = area;
            o.settle();
            let mut fb = vec![0u32; 900 * 620];
            let mut p = Paint { fb: &mut fb, w: 900, h: 620, ox: 0, oy: 0, fade: 1.0 };
            o.draw(&mut p, &cx);
            for scroll in [0, 80, 100_000] {
                o.scroll = scroll;
                o.settle();
                o.draw(&mut p, &cx);
            }
        }
    }

    #[test]
    fn the_count_reads_in_both_forms() {
        let o = sample();
        let mut s = String::new();
        o.count_text(&mut s);
        assert!(s.starts_with("5 ") && s.contains('2'), "{s}");
        let mut one = Overview::new(vec![card(1, "a", None)], vec![], AREA);
        s.clear();
        one.count_text(&mut s);
        assert!(s.starts_with("1 ") && s.contains(" 0 "), "{s}");
        one.cards[0].panes = 3;
        assert_eq!(one.section_count(None), 3);
    }
}
