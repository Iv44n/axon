use crate::{
    base::agent::{Agent, State},
    render::chrome::TITLE_H,
    render::icons::{self, Icon},
    workspace::dnd::{Grab, Target},
    render::paint::{Paint, WHITE, seg},
    base::geom::{Rect, inside},
    workspace::groups::GroupItem,
    ui::overlay::dec,
    base::palette::{self, group_color},
    render::soft::Soft,
};

pub const HEAD_H: i32 = 38;
const SLOT_PAD: i32 = 4;
const HEAD_TOP: i32 = 10;
pub const ROW_H: i32 = 30;
pub const GAP: i32 = 1;
pub const PAD: i32 = 8;
const GROUP_H: i32 = 26;
const GROUP_GAP: i32 = 10;
const INDENT: i32 = 8;
const TAB_H: i32 = 28;
const BTN: i32 = 24;
const CLOSE: i32 = 18;
const PANE_H: i32 = 26;
const PANE_IND: i32 = 22;
const PANE_IND_GROUPED: i32 = 24;
const PANE_RIGHT: i32 = 4;
const TAB_W: i32 = 168;
const TAB_MIN: i32 = 96;
const TAB_GAP: i32 = 4;
const TAB_NEW: i32 = 28;
const GROUP_PAD: i32 = 2;
const GROUP_INNER: i32 = 2;
const CHIP_H: i32 = 24;
const CHIP_PAD: i32 = 9;
const CHIP_DOT: i32 = 8;
const CHIP_GAP: i32 = 6;
const CHIP_MAX: i32 = 180;
const CHIP_FIXED: i32 = 2 * CHIP_PAD + CHIP_DOT + 2 * CHIP_GAP;
const DRAGGED: f32 = 0.4;
const MARK: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Row(usize),
    Close(usize),
    New,
    NewGroup,
    Head(usize),
    Pane(usize, usize),
    ClosePane(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Head(usize),
    Row { win: usize, grouped: bool },
    Pane { win: usize, idx: usize, grouped: bool },
}

pub const TITLE_PX: f32 = 12.5;
const GROUP_PX: f32 = 12.0;
const PANE_PX: f32 = 12.0;
const HEAD_PX: f32 = 11.5;
const COUNT_PX: f32 = 11.0;
const BADGE_PX: f32 = 10.5;

pub fn measure(groups: &mut [GroupItem], soft: &Soft) {
    let mut buf = [0u8; 20];
    for g in groups {
        let count = soft.ui_width(dec(g.count, &mut buf), COUNT_PX);
        g.label_w = label_w(soft.ui_width(&g.name, TITLE_PX), count);
    }
}

fn label_w(name_w: i32, count_w: i32) -> i32 {
    name_w.min((CHIP_MAX - CHIP_FIXED - count_w).max(0)) + count_w
}

pub fn entries(win_group: &[Option<usize>], collapsed: &[bool], panes: &[usize], active: Option<usize>) -> Vec<Entry> {
    let mut out = Vec::with_capacity(win_group.len() + collapsed.len());
    let window = |out: &mut Vec<Entry>, win: usize, grouped: bool| {
        out.push(Entry::Row { win, grouped });
        let n = panes.get(win).copied().unwrap_or(1);
        if n > 1 {
            out.extend((0..n).map(|idx| Entry::Pane { win, idx, grouped }));
        }
    };
    for (g, &folded) in collapsed.iter().enumerate() {
        out.push(Entry::Head(g));
        for (win, _) in win_group.iter().enumerate().filter(|(win, w)| **w == Some(g) && (!folded || Some(*win) == active)) {
            window(&mut out, win, true);
        }
    }
    for (win, _) in win_group.iter().enumerate().filter(|(_, w)| w.is_none()) {
        window(&mut out, win, false);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Running,
    Agent(Agent, State),
    Remote,
    Failed,
}

impl Status {
    pub fn of(panes: impl IntoIterator<Item = Status>) -> Status {
        panes.into_iter().fold(Status::Idle, |a, s| if s.rank() > a.rank() { s } else { a })
    }

    fn rank(self) -> u8 {
        match self {
            Status::Idle => 0,
            Status::Failed => 1,
            Status::Agent(_, State::Waiting) => 4,
            Status::Agent(..) | Status::Remote => 2,
            Status::Running => 3,
        }
    }
}

pub const SPIN_MS: u128 = 800;
pub const SPIN_EVERY_MS: u64 = 40;

pub fn spin_phase(ms: u128) -> f32 {
    (ms % SPIN_MS) as f32 / SPIN_MS as f32
}

pub struct PaneItem<'a> {
    pub title: &'a str,
    pub active: bool,
    pub status: Status,
}

pub struct Item<'a> {
    pub title: &'a str,
    pub selected: bool,
    pub unread: bool,
    pub badge: usize,
    pub status: Status,
}

#[derive(Clone, Copy)]
struct Span(u32, u32);

struct WinRow {
    title: Span,
    selected: bool,
    unread: bool,
    badge: usize,
    status: Status,
    first: u32,
}

struct PaneRow {
    title: Span,
    active: bool,
    status: Status,
}

#[derive(Default)]
pub struct Items {
    text: String,
    wins: Vec<WinRow>,
    panes: Vec<PaneRow>,
}

impl Items {
    pub fn clear(&mut self) {
        self.text.clear();
        self.wins.clear();
        self.panes.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.wins.len()
    }

    pub fn push_win(&mut self, title: &str, selected: bool, unread: bool, badge: usize, status: Status) {
        let title = self.put(|t| t.push_str(title));
        self.wins.push(WinRow { title, selected, unread, badge, status, first: self.panes.len() as u32 });
    }

    pub fn push_pane(&mut self, active: bool, status: Status, label: impl FnOnce(&mut String)) {
        let title = self.put(label);
        self.panes.push(PaneRow { title, active, status });
    }

    pub fn win(&self, i: usize) -> Item<'_> {
        let w = &self.wins[i];
        Item { title: self.str(w.title), selected: w.selected, unread: w.unread, badge: w.badge, status: w.status }
    }

    pub fn pane(&self, win: usize, idx: usize) -> PaneItem<'_> {
        let p = &self.panes[self.wins[win].first as usize + idx];
        PaneItem { title: self.str(p.title), active: p.active, status: p.status }
    }

    fn put(&mut self, write: impl FnOnce(&mut String)) -> Span {
        let start = self.text.len();
        write(&mut self.text);
        Span(start as u32, (self.text.len() - start) as u32)
    }

    fn str(&self, s: Span) -> &str {
        &self.text[s.0 as usize..(s.0 + s.1) as usize]
    }
}

pub fn top_entries(win_group: &[Option<usize>], collapsed: &[bool], active: usize) -> Vec<Entry> {
    entries(win_group, collapsed, &[], Some(active))
}

fn digits(n: usize) -> i32 {
    n.checked_ilog10().map_or(1, |l| l as i32 + 1)
}

fn chip_w(g: &GroupItem) -> i32 {
    CHIP_FIXED + g.label_w
}

#[derive(Clone, Copy)]
enum Placed {
    Entry(usize, Rect),
    Group(usize, Rect),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Line(Rect),
    Ring(Rect, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout<'a> {
    Side { x0: i32, y0: i32, w: i32, entries: &'a [Entry] },
    Top { x0: i32, x1: i32, entries: &'a [Entry], groups: &'a [GroupItem], first: usize },
}

fn unit_start(entries: &[Entry], i: usize) -> usize {
    let mut i = i.min(entries.len());
    while i > 0 && i < entries.len() && matches!(entries[i], Entry::Row { grouped: true, .. } | Entry::Pane { .. }) {
        i -= 1;
    }
    i
}

fn unit_next(entries: &[Entry], i: usize) -> usize {
    let mut j = unit_start(entries, i) + 1;
    while j < entries.len() && matches!(entries[j], Entry::Row { grouped: true, .. } | Entry::Pane { .. }) {
        j += 1;
    }
    j.min(entries.len())
}

impl<'a> Layout<'a> {
    fn each(self, f: &mut dyn FnMut(usize, Rect) -> bool) {
        match self {
            Layout::Side { x0, y0, w, entries } => {
                let mut y = y0 + HEAD_H + SLOT_PAD;
                for (i, e) in entries.iter().enumerate() {
                    if matches!(e, Entry::Head(_)) {
                        y += GROUP_GAP;
                    }
                    let (h, ind) = match e {
                        Entry::Head(_) => (GROUP_H, 0),
                        Entry::Row { grouped, .. } => (ROW_H, if *grouped { INDENT } else { 0 }),
                        Entry::Pane { grouped, .. } => (PANE_H, if *grouped { PANE_IND_GROUPED } else { PANE_IND }),
                    };
                    if f(i, (x0 + PAD + ind, y, w - 2 * PAD - ind, h)) {
                        return;
                    }
                    y += h + GAP;
                }
            }
            Layout::Top { .. } => {
                self.top_walk(&mut |p| match p {
                    Placed::Entry(k, r) => f(k, r),
                    Placed::Group(..) => false,
                });
            }
        }
    }

    fn top_walk(self, f: &mut dyn FnMut(Placed) -> bool) -> i32 {
        let Layout::Top { x0, x1, entries, groups, first } = self else { return 0 };
        let (mut tabs, mut fixed, mut units) = (0, TAB_NEW + TAB_GAP, 0);
        for e in entries {
            match e {
                Entry::Head(g) => {
                    units += 1;
                    fixed += 2 * GROUP_PAD + chip_w(&groups[*g]);
                }
                Entry::Row { grouped, .. } => {
                    tabs += 1;
                    if *grouped {
                        fixed += GROUP_INNER;
                    } else {
                        units += 1;
                    }
                }
                Entry::Pane { .. } => {}
            }
        }
        let w = ((x1 - x0 - fixed - units * TAB_GAP) / tabs.max(1)).clamp(TAB_MIN, TAB_W);
        let y = (TITLE_H as i32 - 1 - TAB_H) / 2;
        let (mut x, mut i) = (x0, unit_start(entries, first));
        while i < entries.len() {
            match entries[i] {
                Entry::Head(g) => {
                    let cwid = chip_w(&groups[g]);
                    let mut gx = x + GROUP_PAD;
                    if f(Placed::Entry(i, (gx, y + (TAB_H - CHIP_H) / 2, cwid, CHIP_H))) {
                        return x;
                    }
                    gx += cwid;
                    let mut j = i + 1;
                    while let Some(Entry::Row { grouped: true, .. }) = entries.get(j) {
                        gx += GROUP_INNER;
                        if f(Placed::Entry(j, (gx, y, w, TAB_H))) {
                            return x;
                        }
                        gx += w;
                        j += 1;
                    }
                    let total = gx + GROUP_PAD - x;
                    if f(Placed::Group(g, (x, y - GROUP_PAD, total, TAB_H + 2 * GROUP_PAD))) {
                        return x;
                    }
                    x += total + TAB_GAP;
                    i = j;
                }
                Entry::Row { .. } => {
                    if f(Placed::Entry(i, (x, y, w, TAB_H))) {
                        return x;
                    }
                    x += w + TAB_GAP;
                    i += 1;
                }
                Entry::Pane { .. } => i += 1,
            }
        }
        x
    }

    fn rect(self, k: usize) -> Rect {
        let mut found = (0, 0, 0, 0);
        self.each(&mut |i, r| {
            if i == k {
                found = r;
            }
            i == k
        });
        found
    }

    fn entries(self) -> &'a [Entry] {
        match self {
            Layout::Side { entries, .. } | Layout::Top { entries, .. } => entries,
        }
    }

    fn entry(self, k: usize) -> Entry {
        match self {
            Layout::Side { entries, .. } | Layout::Top { entries, .. } => entries[k],
        }
    }

    fn group_box(self) -> Option<Rect> {
        match self {
            Layout::Side { x0, y0, w, .. } => Some((x0 + w - 6 - BTN, y0 + HEAD_TOP, BTN, BTN)),
            Layout::Top { .. } => None,
        }
    }

    fn new_box(self) -> Rect {
        match self {
            Layout::Side { x0, y0, w, .. } => (x0 + w - 6 - 2 * BTN - 2, y0 + HEAD_TOP, BTN, BTN),
            Layout::Top { x0, x1, .. } => {
                let end = self.top_walk(&mut |_| false);
                let at = if end + TAB_NEW <= x1 { end } else { (x1 - TAB_NEW).max(x0) };
                (at, (TITLE_H as i32 - 1 - TAB_H) / 2, TAB_NEW, TAB_H)
            }
        }
    }

    fn shown(self, r: Rect) -> bool {
        match self {
            Layout::Side { .. } => true,
            Layout::Top { .. } => r.2 > 0 && r.0 + r.2 + TAB_GAP <= self.new_box().0,
        }
    }

    fn from(self, first: usize) -> Layout<'a> {
        match self {
            Layout::Top { x0, x1, entries, groups, .. } => Layout::Top { x0, x1, entries, groups, first },
            side => side,
        }
    }

    pub fn scroll(self, by: i32) -> usize {
        let Layout::Top { entries, first, .. } = self else { return 0 };
        let mut f = unit_start(entries, first);
        for _ in 0..by.unsigned_abs() {
            if by > 0 {
                let last = entries.len().saturating_sub(1);
                let next = unit_next(entries, f);
                if next >= entries.len() || self.from(f).shown(self.from(f).rect(last)) {
                    break;
                }
                f = next;
            } else if f > 0 {
                f = unit_start(entries, f - 1);
            }
        }
        f
    }

    pub fn reveal(self, k: usize) -> usize {
        let Layout::Top { entries, first, .. } = self else { return 0 };
        let mut f = unit_start(entries, first);
        if k >= entries.len() {
            return f;
        }
        let ku = unit_start(entries, k);
        if ku < f {
            return ku;
        }
        while !self.from(f).shown(self.from(f).rect(k)) {
            let next = unit_next(entries, f);
            if next > ku {
                break;
            }
            f = next;
        }
        f
    }

    pub fn hit(self, px: f32, py: f32) -> Option<Part> {
        if self.group_box().is_some_and(|b| inside(b, px, py)) {
            return Some(Part::NewGroup);
        }
        if inside(self.new_box(), px, py) {
            return Some(Part::New);
        }
        let mut found = None;
        self.each(&mut |k, b| {
            if !inside(b, px, py) {
                return false;
            }
            if self.shown(b) {
                found = Some(match self.entry(k) {
                    Entry::Head(g) => Part::Head(g),
                    Entry::Row { win, .. } if inside(close_box(b), px, py) => Part::Close(win),
                    Entry::Row { win, .. } => Part::Row(win),
                    Entry::Pane { win, idx, .. } if inside(pane_close_box(b), px, py) => Part::ClosePane(win, idx),
                    Entry::Pane { win, idx, .. } => Part::Pane(win, idx),
                });
            }
            true
        });
        found
    }

    pub fn grab_box(self, grab: Grab) -> Option<Rect> {
        let mut found = None;
        self.each(&mut |k, r| {
            let hit = match (grab, self.entry(k)) {
                (Grab::Win(w), Entry::Row { win, .. }) => w == win,
                (Grab::Group(g), Entry::Head(h)) => g == h,
                _ => false,
            };
            if hit {
                found = Some(r);
            }
            hit
        });
        found
    }

    fn block(self, win: usize) -> Option<Rect> {
        let mut found: Option<Rect> = None;
        self.each(&mut |k, r| match self.entry(k) {
            Entry::Row { win: w, .. } if w == win => {
                found = Some(r);
                false
            }
            Entry::Pane { win: w, .. } if w == win => {
                if let Some(b) = found.as_mut() {
                    b.3 = r.1 + r.3 - b.1;
                }
                false
            }
            _ => found.is_some(),
        });
        found
    }

    fn group_block(self, g: usize) -> Option<Rect> {
        match self {
            Layout::Side { entries, .. } => {
                let mut found: Option<Rect> = None;
                self.each(&mut |k, r| {
                    let Some(b) = found.as_mut() else {
                        if entries[k] == Entry::Head(g) {
                            found = Some(r);
                        }
                        return false;
                    };
                    if matches!(entries[k], Entry::Head(_) | Entry::Row { grouped: false, .. }) {
                        return true;
                    }
                    b.3 = r.1 + r.3 - b.1;
                    false
                });
                found
            }
            Layout::Top { .. } => {
                let mut found = None;
                self.top_walk(&mut |p| match p {
                    Placed::Group(h, r) if h == g => {
                        found = Some(r);
                        true
                    }
                    _ => false,
                });
                found
            }
        }
    }

    fn group_at(self, k: usize) -> Option<usize> {
        let entries = match self {
            Layout::Side { entries, .. } | Layout::Top { entries, .. } => entries,
        };
        match entries[k] {
            Entry::Head(g) => Some(g),
            Entry::Row { grouped: true, .. } | Entry::Pane { grouped: true, .. } => entries[..k].iter().rev().find_map(|e| if let Entry::Head(g) = e { Some(*g) } else { None }),
            _ => None,
        }
    }

    pub fn target(self, grab: Grab, px: f32, py: f32) -> Option<Target> {
        let (region, along) = match self {
            Layout::Side { x0, y0, w, .. } => ((x0, y0 + HEAD_H, w, i32::MAX / 2), py),
            Layout::Top { x0, x1, .. } => ((x0, 0, x1 - x0, TITLE_H as i32 - 1), px),
        };
        if !inside(region, px, py) {
            return None;
        }
        let mut owner = None;
        self.each(&mut |k, r| {
            let far = if matches!(self, Layout::Side { .. }) { r.1 + r.3 } else { r.0 + r.2 };
            if along < far as f32 && self.shown(r) {
                owner = Some((k, r));
            }
            owner.is_some()
        });
        let Some((k, r)) = owner else {
            return matches!(grab, Grab::Win(_)).then_some(Target::End);
        };
        let after = |r: Rect| if matches!(self, Layout::Side { .. }) { py > (r.1 + r.3 / 2) as f32 } else { px > (r.0 + r.2 / 2) as f32 };
        let entry = self.entry(k);
        match (grab, entry) {
            (Grab::Win(_), Entry::Head(g)) => Some(Target::Into(g)),
            (Grab::Win(w), Entry::Row { win, .. } | Entry::Pane { win, .. }) => {
                (win != w).then(|| Target::Near { win, after: after(self.block(win).unwrap_or(r)) })
            }
            (Grab::Group(h), Entry::Head(g)) => (g != h).then(|| Target::Beside { group: g, after: after(r) }),
            (Grab::Group(h), Entry::Row { win, .. } | Entry::Pane { win, .. }) => match self.group_at(k) {
                Some(g) => (g != h).then(|| Target::Beside { group: g, after: after(self.block(win).unwrap_or(r)) }),
                None => {
                    let last = self.last_group()?;
                    (last != h).then_some(Target::Beside { group: last, after: true })
                }
            },
        }
    }

    fn last_group(self) -> Option<usize> {
        let entries = match self {
            Layout::Side { entries, .. } | Layout::Top { entries, .. } => entries,
        };
        entries.iter().rev().find_map(|e| if let Entry::Head(g) = e { Some(*g) } else { None })
    }

    pub fn mark(self, to: Target) -> Option<Mark> {
        let side = matches!(self, Layout::Side { .. });
        let line = |r: Rect, after: bool| -> Mark {
            Mark::Line(match (side, after) {
                (true, false) => (r.0, r.1 - MARK, r.2, MARK),
                (true, true) => (r.0, r.1 + r.3, r.2, MARK),
                (false, false) => (r.0 - MARK, r.1, MARK, r.3),
                (false, true) => (r.0 + r.2, r.1, MARK, r.3),
            })
        };
        match to {
            Target::Near { win, after } => Some(line(self.block(win)?, after)),
            Target::Into(g) => {
                let mut found = None;
                self.each(&mut |k, r| {
                    if self.entry(k) == Entry::Head(g) {
                        found = Some(Mark::Ring(r, g));
                    }
                    found.is_some()
                });
                found
            }
            Target::Beside { group, after } => {
                let b = self.group_block(group)?;
                let b = if let Layout::Side { x0, w, .. } = self { (x0 + PAD, b.1, w - 2 * PAD, b.3) } else { b };
                Some(line(b, after))
            }
            Target::End => {
                let mut last: Option<Rect> = None;
                self.each(&mut |_, r| {
                    last = Some(r);
                    false
                });
                match self {
                    Layout::Side { x0, y0, w, .. } => {
                        let y = last.map_or(y0 + HEAD_H + SLOT_PAD, |r| r.1 + r.3 + GAP);
                        Some(Mark::Line((x0 + PAD, y + 3, w - 2 * PAD, MARK)))
                    }
                    Layout::Top { .. } => {
                        let n = self.new_box();
                        Some(Mark::Line((n.0 - TAB_GAP + 1, n.1, MARK, n.3)))
                    }
                }
            }
        }
    }

    fn containers(self, f: &mut dyn FnMut(usize, Rect)) {
        self.top_walk(&mut |p| {
            if let Placed::Group(g, r) = p {
                f(g, r);
            }
            false
        });
    }
}

pub fn ghost_at((rx, ry, rw, rh): Rect, (w, h): (i32, i32), at: (f32, f32), off: (f32, f32)) -> (i32, i32) {
    let x = (at.0 - off.0).round() as i32;
    let y = (at.1 - off.1).round() as i32;
    (x.clamp(rx, (rx + rw - w).max(rx)), y.clamp(ry, (ry + rh - h).max(ry)))
}

fn close_box((x, y, w, h): Rect) -> Rect {
    (x + w - 5 - CLOSE, y + (h - CLOSE) / 2, CLOSE, CLOSE)
}

fn pane_close_box((x, y, w, h): Rect) -> Rect {
    (x + w - PANE_RIGHT - CLOSE, y + (h - CLOSE) / 2, CLOSE, CLOSE)
}

fn plus(p: &mut Paint, b: Rect, hot: bool) {
    if hot {
        p.rrect(b.0, b.1, b.2, b.3, 8.0, WHITE, 0.07);
    }
    let c = palette::unit(if hot { palette::FG } else { palette::DIM });
    let (cx, cy) = (b.0 as f32 + b.2 as f32 / 2.0, b.1 as f32 + b.3 as f32 / 2.0);
    p.shape(b.0, b.1, b.0 + b.2, b.1 + b.3, c, 1.0, &|px, py| {
        let d = seg(px, py, (cx - 4.5, cy), (cx + 4.5, cy)).min(seg(px, py, (cx, cy - 4.5), (cx, cy + 4.5)));
        (1.2 - d).clamp(0.0, 1.0)
    });
}

fn group_button(p: &mut Paint, b: Rect, hot: bool) {
    if hot {
        p.rrect(b.0, b.1, b.2, b.3, 8.0, WHITE, 0.07);
    }
    let c = palette::unit(if hot { palette::FG } else { palette::DIM });
    icons::paint(p, Icon::Group, b.0 as f32 + b.2 as f32 / 2.0, b.1 as f32 + b.3 as f32 / 2.0, 14.0, 1.5, c, 1.0);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grouping {
    No,
    Bar(u8),
    Tint(u8),
}

#[derive(Clone, Copy)]
struct Ink {
    over: bool,
    cross_hot: bool,
    group: Grouping,
    bcw: i32,
    phase: f32,
    fade: f32,
}

fn spinner(p: &mut Paint, cx: f32, cy: f32, d: f32, c: [f32; 3], track: f32, phase: f32) {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
    let thick = 1.6;
    let r = d / 2.0 - thick / 2.0;
    let mid = -FRAC_PI_2 + phase * TAU;
    let o = d / 2.0 + 1.0;
    p.shape((cx - o) as i32, (cy - o) as i32, (cx + o) as i32 + 1, (cy + o) as i32 + 1, c, 1.0, &|px, py| {
        let (dx, dy) = (px - cx, py - cy);
        let ring = (thick / 2.0 + 0.5 - (dx.hypot(dy) - r).abs()).clamp(0.0, 1.0);
        if ring <= 0.0 {
            return 0.0;
        }
        let a = (dy.atan2(dx) - mid + PI).rem_euclid(TAU) - PI;
        let arc = ((FRAC_PI_4 - a.abs()) * r + 0.5).clamp(0.0, 1.0);
        ring * (track + (1.0 - track) * arc)
    });
}

fn status_icon(p: &mut Paint, cx: f32, cy: f32, st: Status, idle: [f32; 3], phase: f32) {
    match st {
        Status::Idle => {
            let (x, y) = (cx as i32, cy as i32);
            p.shape(x - 8, y - 8, x + 9, y + 9, idle, 1.0, &|px, py| {
                let d = seg(px, py, (cx - 4.5, cy - 3.5), (cx - 1.0, cy)).min(seg(px, py, (cx - 1.0, cy), (cx - 4.5, cy + 3.5))).min(seg(px, py, (cx + 1.0, cy + 3.5), (cx + 5.0, cy + 3.5)));
                (1.1 - d).clamp(0.0, 1.0)
            });
        }
        Status::Running => spinner(p, cx, cy, 11.0, palette::unit(palette::ACCENT), 0.28, phase),
        Status::Agent(a, s) => icons::agent(p, a, s, cx, cy, 14.0, 1.0),
        Status::Remote => p.disc(cx, cy, 4.0, palette::unit(palette::CYAN), 1.0),
        Status::Failed => p.disc(cx, cy, 3.5, palette::unit(palette::RED), 1.0),
    }
}

fn badge_w(panes: usize, cw: i32) -> i32 {
    if panes < 2 { 0 } else { digits(panes) * cw + 10 }
}

fn badge_box(b: Rect, w: i32) -> Rect {
    (close_box(b).0 - 7 - w, b.1 + (b.3 - 16) / 2, w, 16)
}

fn row_bg(it: &Item, over: bool, group: Grouping) -> ([f32; 3], f32) {
    match (it.selected, group) {
        (true, Grouping::Tint(g)) => (group_color(g), 0.16),
        (true, _) => (WHITE, 0.075),
        (false, _) if over => (WHITE, 0.045),
        _ => (WHITE, 0.0),
    }
}

fn row_shapes(p: &mut Paint, b: Rect, it: &Item, k: Ink) {
    let (x, y, rw, rh) = b;
    let Ink { over, cross_hot, group, bcw, phase, fade } = k;
    p.fade = fade;
    let (bg_c, bg) = row_bg(it, over, group);
    if bg > 0.0 {
        if let Grouping::Bar(_) = group {
            let (fx, fy, fw, fh) = ((x - 8) as f32, y as f32, (rw + 8) as f32, rh as f32);
            p.shape(x, y, x + rw, y + rh, bg_c, bg, &|px, py| (0.5 - crate::render::chrome::rounded_rect(px - fx, py - fy, fw, fh, 8.0)).clamp(0.0, 1.0));
        } else {
            p.rrect(x, y, rw, rh, 8.0, bg_c, bg);
        }
    }
    if let Grouping::Bar(g) = group {
        for yy in y..y + rh {
            for xx in x..x + 2 {
                p.put(xx, yy, group_color(g), 0.5);
            }
        }
    }
    let ic = palette::unit(if it.selected || over { palette::DIM } else { palette::FAINT });
    status_icon(p, (x + 9) as f32 + 6.5, y as f32 + rh as f32 / 2.0, it.status, ic, phase);
    let bw = badge_w(it.badge, bcw);
    if bw > 0 {
        let bb = badge_box(b, bw);
        p.rrect(bb.0, bb.1, bb.2, bb.3, 5.0, WHITE, 0.07);
    }
    if it.unread && !it.selected {
        let tail = (if bw > 0 { badge_box(b, bw).0 } else { close_box(b).0 } - 7) as f32 - 3.0;
        p.disc(tail, y as f32 + rh as f32 / 2.0, 3.0, palette::unit(palette::CYAN), 1.0);
    }
    if over {
        cross(p, close_box(b), cross_hot);
    }
    p.fade = 1.0;
}

fn cross(p: &mut Paint, c: Rect, hot: bool) {
    if hot {
        p.rrect(c.0, c.1, c.2, c.3, 5.0, WHITE, 0.12);
    }
    let (cx, cy) = (c.0 as f32 + c.2 as f32 / 2.0, c.1 as f32 + c.3 as f32 / 2.0);
    let col = palette::unit(if hot { palette::FG } else { palette::DIM });
    p.shape(c.0, c.1, c.0 + c.2, c.1 + c.3, col, 1.0, &|px, py| {
        let d = seg(px, py, (cx - 3.0, cy - 3.0), (cx + 3.0, cy + 3.0)).min(seg(px, py, (cx + 3.0, cy - 3.0), (cx - 3.0, cy + 3.0)));
        (1.0 - d).clamp(0.0, 1.0)
    });
}

fn pane_shapes(p: &mut Paint, b: Rect, it: &PaneItem, over: bool, cross_hot: bool, group: Option<u8>, phase: f32) {
    let (x, y, rw, rh) = b;
    let bg = if it.active { 0.07 } else if over { 0.045 } else { 0.0 };
    if bg > 0.0 {
        p.rrect(x, y, rw, rh, 7.0, WHITE, bg);
    }
    if let Some(g) = group {
        for yy in y..y + rh {
            for xx in x - 16..x - 14 {
                p.put(xx, yy, group_color(g), 0.5);
            }
        }
    }
    status_icon(p, (x + 8) as f32 + 6.5, y as f32 + rh as f32 / 2.0, it.status, palette::unit(palette::FAINT), phase);
    if over {
        let c = pane_close_box(b);
        if cross_hot {
            p.rrect(c.0, c.1, c.2, c.3, 5.0, WHITE, 0.12);
        }
        let (cx, cy) = (c.0 as f32 + c.2 as f32 / 2.0, c.1 as f32 + c.3 as f32 / 2.0);
        let col = palette::unit(if cross_hot { palette::FG } else { palette::DIM });
        p.shape(c.0, c.1, c.0 + c.2, c.1 + c.3, col, 1.0, &|px, py| {
            let d = seg(px, py, (cx - 3.0, cy - 3.0), (cx + 3.0, cy + 3.0)).min(seg(px, py, (cx + 3.0, cy - 3.0), (cx - 3.0, cy + 3.0)));
            (1.0 - d).clamp(0.0, 1.0)
        });
    }
}

fn group_dot(p: &mut Paint, cx: f32, cy: f32, g: &GroupItem, phase: f32) {
    let c = group_color(g.color);
    if g.busy {
        spinner(p, cx, cy, 10.0, c, 0.30, phase);
    } else {
        p.disc(cx, cy, 3.5, c, 1.0);
    }
}

fn head_shapes(p: &mut Paint, b: Rect, g: &GroupItem, over: bool, phase: f32, fade: f32) {
    let (x, y, w, h) = b;
    let c = group_color(g.color);
    p.fade = fade;
    if over {
        p.rrect(x, y, w, h, 7.0, c, 0.14);
    }
    group_dot(p, (x + 6) as f32 + 3.5, y as f32 + h as f32 / 2.0, g, phase);
    let (cx, cy) = ((x + w - 8) as f32 - 4.0, y as f32 + h as f32 / 2.0);
    let col = palette::unit(palette::FAINT);
    p.shape(x + w - 18, y + 3, x + w - 2, y + h - 3, col, 1.0, &|px, py| {
        let d = if g.collapsed {
            seg(px, py, (cx - 1.5, cy - 3.5), (cx + 2.0, cy)).min(seg(px, py, (cx + 2.0, cy), (cx - 1.5, cy + 3.5)))
        } else {
            seg(px, py, (cx - 3.5, cy - 1.5), (cx, cy + 2.0)).min(seg(px, py, (cx, cy + 2.0), (cx + 3.5, cy - 1.5)))
        };
        (1.0 - d).clamp(0.0, 1.0)
    });
    p.fade = 1.0;
}

fn chip_shapes(p: &mut Paint, b: Rect, g: &GroupItem, over: bool, phase: f32, fade: f32) {
    let (x, y, w, h) = b;
    p.fade = fade;
    if over {
        p.rrect(x, y, w, h, 8.0, group_color(g.color), 0.14);
    }
    group_dot(p, (x + CHIP_PAD) as f32 + CHIP_DOT as f32 / 2.0, y as f32 + h as f32 / 2.0, g, phase);
    p.fade = 1.0;
}

fn row_text(soft: &Soft, fb: &mut [u32], b: Rect, it: &Item, over: bool, fade: f32, scratch: &mut Vec<u8>) {
    let (x, y, rw, rh) = b;
    let bw = badge_w(it.badge, badge_cw(soft));
    let dot = if it.unread && !it.selected { 6 + 7 } else { 0 };
    let room = (rw - 9 - 13 - 7 - 5 - if over { CLOSE + 6 } else { 18 } - if bw > 0 { bw + 7 } else { 0 } - dot).max(0);
    let c = if it.selected || over { palette::FG } else { palette::DIM };
    soft.ui_cut_text(fb, x + 9 + 13 + 7, y + rh / 2, it.title, room, TITLE_PX, c, fade, 400, scratch);
    if bw > 0 {
        let bb = badge_box(b, bw);
        let mut buf = [0u8; 20];
        let n = dec(it.badge, &mut buf);
        let nx = bb.0 + (bb.2 - soft.ui_width(n, BADGE_PX)) / 2;
        soft.ui_text(fb, nx, bb.1 + bb.3 / 2, n, BADGE_PX, palette::DIM, fade, 400, scratch);
    }
}

fn pane_text(soft: &Soft, fb: &mut [u32], b: Rect, it: &PaneItem, over: bool, scratch: &mut Vec<u8>) {
    let (x, y, rw, rh) = b;
    let room = (rw - 8 - 13 - 7 - PANE_RIGHT - CLOSE - 7).max(0);
    let c = if it.active || over { palette::FG } else { palette::DIM };
    soft.ui_cut_text(fb, x + 8 + 13 + 7, y + rh / 2, it.title, room, PANE_PX, c, 1.0, 400, scratch);
}

fn head_text(soft: &Soft, fb: &mut [u32], b: Rect, g: &GroupItem, over: bool, fade: f32, scratch: &mut Vec<u8>) {
    let (x, y, w, h) = b;
    let mut buf = [0u8; 20];
    let count = dec(g.count, &mut buf);
    let count_w = soft.ui_width(count, COUNT_PX);
    let room = (w - 6 - 7 - 6 - 8 - count_w - 22).max(0);
    let cy = y + h / 2;
    let fg = if over { palette::FG } else { palette::DIM };
    soft.ui_cut_text(fb, x + 6 + 7 + 6, cy, &g.name, room, GROUP_PX, fg, fade, crate::render::font::MEDIUM, scratch);
    soft.ui_text(fb, x + w - 22 - count_w, cy, count, COUNT_PX, palette::FAINT, fade, 400, scratch);
}

fn chip_text(soft: &Soft, fb: &mut [u32], b: Rect, g: &GroupItem, over: bool, fade: f32, scratch: &mut Vec<u8>) {
    let (x, y, _, h) = b;
    let mut buf = [0u8; 20];
    let count = dec(g.count, &mut buf);
    let count_w = soft.ui_width(count, COUNT_PX);
    let cy = y + h / 2;
    let nx = x + CHIP_PAD + CHIP_DOT + CHIP_GAP;
    let fg = if over { palette::FG } else { palette::DIM };
    let name_w = soft.ui_cut_text(fb, nx, cy, &g.name, g.label_w - count_w, TITLE_PX, fg, fade, crate::render::font::MEDIUM, scratch);
    soft.ui_text(fb, nx + name_w + CHIP_GAP, cy, count, COUNT_PX, palette::FAINT, fade, 400, scratch);
}

fn badge_cw(soft: &Soft) -> i32 {
    soft.ui_width("0", BADGE_PX).max(1)
}

fn over_row(hover: Option<Part>, i: usize) -> bool {
    matches!(hover, Some(Part::Row(j) | Part::Close(j)) if j == i)
}

fn over_pane(hover: Option<Part>, win: usize, idx: usize) -> bool {
    matches!(hover, Some(Part::Pane(w, i) | Part::ClosePane(w, i)) if (w, i) == (win, idx))
}

#[derive(Clone, Copy, Debug)]
pub struct Dragging {
    pub grab: Grab,
    pub target: Option<Target>,
    pub at: (i32, i32),
}

#[derive(Clone, Copy)]
pub struct Look {
    pub hover: Option<Part>,
    pub drag: Option<Dragging>,
    pub phase: f32,
}

fn is_grab(e: Entry, drag: Option<Dragging>) -> bool {
    match (drag.map(|d| d.grab), e) {
        (Some(Grab::Win(w)), Entry::Row { win, .. }) => w == win,
        (Some(Grab::Group(g)), Entry::Head(h)) => g == h,
        _ => false,
    }
}

fn paint_mark(p: &mut Paint, m: Mark, groups: &[GroupItem], r: f32) {
    match m {
        Mark::Line((x, y, w, h)) => p.shape(x, y, x + w, y + h, palette::unit(palette::ACCENT), 1.0, &|_, _| 1.0),
        Mark::Ring((x, y, w, h), g) => {
            let c = groups.get(g).map_or(palette::unit(palette::ACCENT), |g| group_color(g.color));
            let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
            let t = MARK as f32;
            p.shape(x - MARK - 1, y - MARK - 1, x + w + MARK + 1, y + h + MARK + 1, c, 1.0, &|px, py| {
                let d = crate::render::chrome::rounded_rect(px - fx, py - fy, fw, fh, r);
                (d + 0.5).clamp(0.0, 1.0) * (t + 0.5 - d).clamp(0.0, 1.0)
            });
        }
    }
}

fn ghost_backing(p: &mut Paint, (x, y, w, h): Rect) {
    p.rrect(x, y, w, h, 8.0, palette::unit(palette::BG), 0.96);
}

#[allow(clippy::too_many_arguments)]
pub fn paint_spin(soft: &Soft, fb: &mut [u32], lay: Layout, bottom: i32, entries: &[Entry], groups: &[GroupItem], items: &Items, look: Look) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < fw * fh {
        return;
    }
    let panel = matches!(lay, Layout::Side { .. });
    for (k, e) in entries.iter().enumerate() {
        let b = lay.rect(k);
        if (panel && b.1 + b.3 > bottom) || !lay.shown(b) {
            continue;
        }
        let mid = b.1 as f32 + b.3 as f32 / 2.0;
        let tint = match *e {
            _ if panel => None,
            Entry::Head(g) => Some(group_color(groups[g].color)),
            Entry::Row { grouped: true, .. } => Some(group_color(group_of(entries, k, groups))),
            _ => None,
        };
        let (cx, lit, d) = match *e {
            Entry::Row { win, grouped } if items.win(win).status == Status::Running => {
                let g = match (grouped, panel) {
                    (false, _) => Grouping::No,
                    (true, true) => Grouping::Bar(group_of(entries, k, groups)),
                    (true, false) => Grouping::Tint(group_of(entries, k, groups)),
                };
                ((b.0 + 9) as f32 + 6.5, row_bg(&items.win(win), over_row(look.hover, win), g), 11.0)
            }
            Entry::Pane { win, idx, .. } if items.pane(win, idx).status == Status::Running => {
                let it = items.pane(win, idx);
                ((b.0 + 8) as f32 + 6.5, (WHITE, if it.active { 0.07 } else if over_pane(look.hover, win, idx) { 0.045 } else { 0.0 }), 11.0)
            }
            Entry::Head(g) if groups[g].busy => {
                let cx = if panel { (b.0 + 6) as f32 + 3.5 } else { (b.0 + CHIP_PAD) as f32 + CHIP_DOT as f32 / 2.0 };
                (cx, (group_color(groups[g].color), if look.hover == Some(Part::Head(g)) { 0.14 } else { 0.0 }), 10.0)
            }
            _ => continue,
        };
        let (x, y) = (cx as i32 - 7, mid as i32 - 7);
        soft.clear_rect(fb, ((ox as i32 + x) as usize, (oy as i32 + y) as usize, (ox as i32 + x + 15) as usize, (oy as i32 + y + 15) as usize));
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        if let Some(c) = tint {
            p.shape(x, y, x + 15, y + 15, c, 0.06, &|_, _| 1.0);
        }
        if lit.1 > 0.0 {
            p.shape(x, y, x + 15, y + 15, lit.0, lit.1, &|_, _| 1.0);
        }
        match *e {
            Entry::Head(g) => group_dot(&mut p, cx, mid, &groups[g], look.phase),
            _ => spinner(&mut p, cx, mid, d, palette::unit(palette::ACCENT), 0.28, look.phase),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_drag(soft: &Soft, fb: &mut [u32], lay: Layout, entries: &[Entry], groups: &[GroupItem], items: &Items, look: Look, scratch: &mut Vec<u8>) {
    let Some(d) = look.drag else { return };
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    let panel = matches!(lay, Layout::Side { .. });
    let bcw = badge_cw(soft);
    let ghost = lay.grab_box(d.grab).map(|r| (d.at.0, d.at.1, r.2, r.3));
    if let Some(gb) = ghost {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        ghost_backing(&mut p, gb);
        match d.grab {
            Grab::Win(win) => {
                let k = entries.iter().position(|e| matches!(e, Entry::Row { win: w, .. } if *w == win)).unwrap_or(0);
                let group = match entries.get(k) {
                    Some(Entry::Row { grouped: true, .. }) if panel => Grouping::Bar(group_of(entries, k, groups)),
                    Some(Entry::Row { grouped: true, .. }) => Grouping::Tint(group_of(entries, k, groups)),
                    _ => Grouping::No,
                };
                row_shapes(&mut p, gb, &items.win(win), Ink { over: false, cross_hot: false, group, bcw, phase: look.phase, fade: DRAGGED });
            }
            Grab::Group(g) if panel => head_shapes(&mut p, gb, &groups[g], false, look.phase, DRAGGED),
            Grab::Group(g) => chip_shapes(&mut p, gb, &groups[g], false, look.phase, DRAGGED),
        }
        match d.grab {
            Grab::Win(win) => row_text(soft, fb, gb, &items.win(win), false, DRAGGED, scratch),
            Grab::Group(g) if panel => head_text(soft, fb, gb, &groups[g], false, DRAGGED, scratch),
            Grab::Group(g) => chip_text(soft, fb, gb, &groups[g], false, DRAGGED, scratch),
        }
    }
    if let Some(m) = d.target.and_then(|t| lay.mark(t)) {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        paint_mark(&mut p, m, groups, if panel { 7.0 } else { 8.0 });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint(soft: &Soft, fb: &mut [u32], (x0, y0, w, h): Rect, grid_on_right: bool, title: &str, entries: &[Entry], groups: &[GroupItem], items: &Items, look: Look, scratch: &mut Vec<u8>) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < fw * fh {
        return;
    }
    let lay = Layout::Side { x0, y0, w, entries };
    let bottom = y0 + h;
    let bcw = badge_cw(soft);
    let hover = if look.drag.is_some() { None } else { look.hover };
    let ink = |over, cross_hot, group, fade| Ink { over, cross_hot, group, bcw, phase: look.phase, fade };
    let fade_of = |e: Entry| if is_grab(e, look.drag) { DRAGGED } else { 1.0 };
    {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        let hx = if grid_on_right { x0 + w - 1 } else { x0 };
        for y in y0..bottom {
            p.put(hx, y, WHITE, 0.07);
        }
        plus(&mut p, lay.new_box(), hover == Some(Part::New));
        if let Some(b) = lay.group_box() {
            group_button(&mut p, b, hover == Some(Part::NewGroup));
        }
        for (k, e) in entries.iter().enumerate() {
            let b = lay.rect(k);
            if b.1 + b.3 > bottom {
                break;
            }
            match *e {
                Entry::Head(g) => head_shapes(&mut p, b, &groups[g], hover == Some(Part::Head(g)), look.phase, fade_of(*e)),
                Entry::Row { win, grouped } => {
                    let group = if grouped { Grouping::Bar(group_of(entries, k, groups)) } else { Grouping::No };
                    row_shapes(&mut p, b, &items.win(win), ink(over_row(hover, win), hover == Some(Part::Close(win)), group, fade_of(*e)));
                }
                Entry::Pane { win, idx, grouped } => {
                    pane_shapes(&mut p, b, &items.pane(win, idx), over_pane(hover, win, idx), hover == Some(Part::ClosePane(win, idx)), grouped.then_some(group_of(entries, k, groups)), look.phase)
                }
            }
        }
    }
    let room = lay.new_box().0 - (x0 + 16) - 8;
    soft.ui_cut_text(fb, x0 + 16, y0 + HEAD_TOP + BTN / 2, title, room, HEAD_PX, palette::FAINT, 1.0, 400, scratch);
    for (k, e) in entries.iter().enumerate() {
        let b = lay.rect(k);
        if b.1 + b.3 > bottom {
            break;
        }
        match *e {
            Entry::Head(g) => head_text(soft, fb, b, &groups[g], hover == Some(Part::Head(g)), fade_of(*e), scratch),
            Entry::Row { win, .. } => row_text(soft, fb, b, &items.win(win), over_row(hover, win), fade_of(*e), scratch),
            Entry::Pane { win, idx, .. } => pane_text(soft, fb, b, &items.pane(win, idx), over_pane(hover, win, idx), scratch),
        }
    }
    paint_drag(soft, fb, lay, entries, groups, items, look, scratch);
}

fn group_of(entries: &[Entry], k: usize, groups: &[GroupItem]) -> u8 {
    entries[..k].iter().rev().find_map(|e| if let Entry::Head(g) = e { Some(groups[*g].color) } else { None }).unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
pub fn paint_top(soft: &Soft, fb: &mut [u32], (x0, x1): (i32, i32), first: usize, entries: &[Entry], groups: &[GroupItem], items: &Items, look: Look, scratch: &mut Vec<u8>) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < fw * fh {
        return;
    }
    let lay = Layout::Top { x0, x1, entries, groups, first };
    let bcw = badge_cw(soft);
    let hover = if look.drag.is_some() { None } else { look.hover };
    let ink = |over, cross_hot, group, fade| Ink { over, cross_hot, group, bcw, phase: look.phase, fade };
    let fade_of = |e: Entry| if is_grab(e, look.drag) { DRAGGED } else { 1.0 };
    {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        lay.containers(&mut |g, r| {
            if lay.shown(r) {
                p.rrect(r.0, r.1, r.2, r.3, 11.0, group_color(groups[g].color), 0.06);
            }
        });
        for (k, e) in entries.iter().enumerate() {
            let b = lay.rect(k);
            if !lay.shown(b) {
                continue;
            }
            match *e {
                Entry::Head(g) => chip_shapes(&mut p, b, &groups[g], hover == Some(Part::Head(g)), look.phase, fade_of(*e)),
                Entry::Row { win, grouped } => {
                    let group = if grouped { Grouping::Tint(group_of(entries, k, groups)) } else { Grouping::No };
                    row_shapes(&mut p, b, &items.win(win), ink(over_row(hover, win), hover == Some(Part::Close(win)), group, fade_of(*e)));
                }
                Entry::Pane { .. } => {}
            }
        }
        plus(&mut p, lay.new_box(), hover == Some(Part::New));
    }
    for (k, e) in entries.iter().enumerate() {
        let b = lay.rect(k);
        if !lay.shown(b) {
            continue;
        }
        match *e {
            Entry::Head(g) => chip_text(soft, fb, b, &groups[g], hover == Some(Part::Head(g)), fade_of(*e), scratch),
            Entry::Row { win, .. } => row_text(soft, fb, b, &items.win(win), over_row(hover, win), fade_of(*e), scratch),
            Entry::Pane { .. } => {}
        }
    }
    paint_drag(soft, fb, lay, entries, groups, items, look, scratch);
}

pub struct Edit<'a> {
    pub text: &'a str,
    pub caret: usize,
    pub sel: Option<(usize, usize)>,
}

const EDIT_H: i32 = 22;
pub const EDIT_PAD: i32 = 7;

fn edit_box((x, y, w, h): Rect) -> Rect {
    let left = 9 + 13 + 7;
    (x + left, y + (h - EDIT_H) / 2, (w - left - 5 - CLOSE - 7).max(2 * EDIT_PAD), EDIT_H)
}

pub fn edit_first(caret: usize, room: i32, width: impl Fn(usize, usize) -> i32) -> usize {
    (0..=caret).find(|&k| width(k, caret) <= room).unwrap_or(caret)
}

pub fn edit_scroll(soft: &Soft, text: &str, caret: usize, field_w: i32) -> i32 {
    let at = |k: usize| text.char_indices().nth(k).map_or(text.len(), |(i, _)| i);
    let first = edit_first(caret, field_w - EDIT_PAD - 2, |a, z| soft.ui_width(&text[at(a)..at(z)], TITLE_PX));
    soft.ui_width(&text[..at(first)], TITLE_PX)
}

impl Layout<'_> {
    pub fn edit_rect(self, win: usize) -> Option<Rect> {
        let k = self.entries().iter().position(|e| matches!(e, Entry::Row { win: w, .. } if *w == win))?;
        let r = self.rect(k);
        self.shown(r).then(|| edit_box(r))
    }
}

pub fn paint_rename(soft: &Soft, fb: &mut [u32], lay: Layout, win: usize, ed: &Edit, hover: Option<Part>, scratch: &mut Vec<u8>) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    let Some(b) = lay.edit_rect(win) else { return };
    if fb.len() < fw * fh {
        return;
    }
    let at = |k: usize| ed.text.char_indices().nth(k).map_or(ed.text.len(), |(i, _)| i);
    let width = |a: usize, z: usize| soft.ui_width(&ed.text[at(a)..at(z)], TITLE_PX);
    let room = b.2 - EDIT_PAD - 2;
    let first = edit_first(ed.caret, room, width);
    let cy = b.1 + b.3 / 2;
    let ch = (TITLE_PX * 1.3).round() as i32;
    let x_of = |k: usize| b.0 + EDIT_PAD + width(first, k.max(first));
    {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        p.rrect(b.0, b.1, b.2, b.3, 6.0, [0.0; 3], 0.45);
        p.outline(b.0, b.1, b.2, b.3, 6.0, WHITE, 0.25);
        if let Some((a, z)) = ed.sel {
            let (xa, xz) = (x_of(a), x_of(z).min(b.0 + b.2 - 2));
            if xz > xa {
                p.rrect(xa, cy - ch / 2, xz - xa, ch, 2.0, palette::unit(palette::ACCENT), 0.30);
            }
        }
        let x = x_of(ed.caret);
        p.shape(x, cy - ch / 2, x + 1, cy - ch / 2 + ch, palette::unit(palette::FG), 1.0, &|_, _| 1.0);
        if !over_row(hover, win)
            && let Some(k) = lay.entries().iter().position(|e| matches!(e, Entry::Row { win: w, .. } if *w == win))
        {
            cross(&mut p, close_box(lay.rect(k)), false);
        }
    }
    let shown = &ed.text[at(first)..];
    soft.ui_cut_text(fb, b.0 + EDIT_PAD, cy, shown, room, TITLE_PX, palette::FG, 1.0, 400, scratch);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<Entry> {
        (0..n).map(|win| Entry::Row { win, grouped: false }).collect()
    }

    #[test]
    fn rows_and_the_plus_are_found_where_they_are_drawn() {
        let e = rows(3);
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let n = lay.rect(1);
        assert_eq!(lay.hit((n.0 + 10) as f32, (n.1 + 5) as f32), Some(Part::Row(1)));
        let c = close_box(n);
        assert_eq!(lay.hit((c.0 + 3) as f32, (c.1 + 3) as f32), Some(Part::Close(1)));
        let b = lay.new_box();
        assert_eq!(lay.hit((b.0 + 3) as f32, (b.1 + 3) as f32), Some(Part::New));
        let g = lay.group_box().unwrap();
        assert_eq!(lay.hit((g.0 + 3) as f32, (g.1 + 3) as f32), Some(Part::NewGroup));
        assert_eq!((g.0 - (b.0 + b.2), g.1, g.2, g.3), (2, b.1, b.2, b.3));
        assert_eq!(g.0 + g.2, 220 - 6, "6 px from the panel's edge");
        assert!(Layout::Top { x0: 118, x1: 900, entries: &e, groups: &[], first: 0 }.group_box().is_none());
        assert_eq!(lay.hit(2.0, (n.1 + 5) as f32), None);
        let few = rows(1);
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &few };
        assert_eq!(lay.hit((n.0 + 10) as f32, (n.1 + 5) as f32), None);
    }

    #[test]
    fn groups_list_their_windows_after_the_header_and_the_rest_last() {
        let wg = [Some(0), Some(1), Some(0), None, Some(1)];
        let e = entries(&wg, &[false, true], &[1; 5], None);
        assert_eq!(
            e,
            [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Row { win: 2, grouped: true }, Entry::Head(1), Entry::Row { win: 3, grouped: false }]
        );
        assert_eq!(entries(&[None, None], &[], &[1, 1], None), rows(2));
        assert_eq!(entries(&[], &[false], &[], None), [Entry::Head(0)], "an empty group still has its header");
    }

    #[test]
    fn a_window_with_several_panes_is_followed_by_a_row_for_each() {
        let e = entries(&[Some(0), None, None], &[false], &[3, 2, 1], None);
        assert_eq!(
            e,
            [
                Entry::Head(0),
                Entry::Row { win: 0, grouped: true },
                Entry::Pane { win: 0, idx: 0, grouped: true },
                Entry::Pane { win: 0, idx: 1, grouped: true },
                Entry::Pane { win: 0, idx: 2, grouped: true },
                Entry::Row { win: 1, grouped: false },
                Entry::Pane { win: 1, idx: 0, grouped: false },
                Entry::Pane { win: 1, idx: 1, grouped: false },
                Entry::Row { win: 2, grouped: false },
            ]
        );
        assert_eq!(entries(&[Some(0), None], &[true], &[4, 1], None), [Entry::Head(0), Entry::Row { win: 1, grouped: false }]);
        assert_eq!(
            entries(&[Some(0), Some(0), None], &[true], &[2, 1, 1], Some(0)),
            [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Pane { win: 0, idx: 0, grouped: true }, Entry::Pane { win: 0, idx: 1, grouped: true }, Entry::Row { win: 2, grouped: false }]
        );
    }

    #[test]
    fn pane_rows_are_indented_and_spaced_like_the_reference_and_found_where_drawn() {
        let e = entries(&[Some(0), None], &[false], &[2, 2], None);
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let (win, p0, p1, free, q0) = (lay.rect(1), lay.rect(2), lay.rect(3), lay.rect(4), lay.rect(5));
        assert_eq!((p0.3, p1.3), (PANE_H, PANE_H));
        assert_eq!(p0.1, win.1 + ROW_H + GAP);
        assert_eq!(p1.1, p0.1 + PANE_H + GAP);
        assert_eq!(p0.0, PAD + PANE_IND_GROUPED);
        assert_eq!(p0.0 - win.0, 16);
        assert_eq!(q0.0, PAD + PANE_IND);
        assert_eq!(free.1, p1.1 + PANE_H + GAP);
        assert_eq!(lay.hit((p0.0 + 30) as f32, (p0.1 + 5) as f32), Some(Part::Pane(0, 0)));
        assert_eq!(lay.hit((p1.0 + 30) as f32, (p1.1 + 5) as f32), Some(Part::Pane(0, 1)));
        let c = pane_close_box(q0);
        assert_eq!(lay.hit((c.0 + 3) as f32, (c.1 + 3) as f32), Some(Part::ClosePane(1, 0)));
        assert_eq!(lay.hit((free.0 + 30) as f32, (free.1 + 5) as f32), Some(Part::Row(1)));
    }

    #[test]
    fn a_groups_header_windows_and_the_windows_in_none_are_spaced_like_the_reference() {
        let wg = [Some(0), Some(0), None];
        let e = entries(&wg, &[false], &[1, 1, 1], None);
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let (head, a, b, free) = (lay.rect(0), lay.rect(1), lay.rect(2), lay.rect(3));
        assert_eq!(head.1, 42 + HEAD_H + SLOT_PAD + GROUP_GAP);
        assert_eq!((head.1 - 42, a.1 - 42), (92 - 40, 119 - 40));
        assert_eq!((head.3, a.3), (GROUP_H, ROW_H));
        assert_eq!(a.1, head.1 + GROUP_H + GAP);
        assert_eq!(b.1, a.1 + ROW_H + GAP);
        assert_eq!(free.1, b.1 + ROW_H + GAP, "a window in none follows the group with the gap between rows");
        let none = rows(1);
        let bare = Layout::Side { x0: 0, y0: 42, w: 220, entries: &none };
        assert_eq!(bare.rect(0).1, 42 + 38 + 4);
        assert_eq!(bare.new_box().1, 42 + 10);
        assert_eq!(bare.group_box().map(|g| (g.1, g.3)), Some((42 + 10, 24)));
        assert_eq!((a.0 - head.0, a.2 - head.2), (INDENT, -INDENT));
        assert_eq!(free.0, head.0);
        assert_eq!(lay.hit((head.0 + 30) as f32, (head.1 + 5) as f32), Some(Part::Head(0)));
        assert_eq!(lay.hit((a.0 + 30) as f32, (a.1 + 5) as f32), Some(Part::Row(0)));
    }

    fn group(name: &str, count: usize) -> GroupItem {
        let label_w = label_w(name.chars().count() as i32 * 8, digits(count) * 8);
        GroupItem { id: 0, name: name.into(), color: 1, collapsed: false, count, busy: false, label_w }
    }

    #[test]
    fn tabs_share_the_bar_and_shrink_down_to_a_least_width() {
        let e = rows(3);
        let wide = Layout::Top { x0: 118, x1: 900, entries: &e, groups: &[], first: 0 };
        assert_eq!(wide.rect(0).2, TAB_W);
        let (a, b) = (wide.rect(0), wide.rect(1));
        assert_eq!(b.0, a.0 + a.2 + TAB_GAP);
        let plus = wide.new_box();
        assert_eq!(plus.0, wide.rect(2).0 + wide.rect(2).2 + TAB_GAP);
        assert!(plus.0 + plus.2 <= 900);
        let e8 = rows(8);
        let tight = Layout::Top { x0: 118, x1: 700, entries: &e8, groups: &[], first: 0 };
        assert!(tight.rect(0).2 < TAB_W && tight.rect(0).2 >= TAB_MIN);
        assert!(a.1 >= 0 && a.1 + a.3 < TITLE_H as i32);
        assert_eq!(wide.hit((a.0 + 20) as f32, (a.1 + 10) as f32), Some(Part::Row(0)));
        assert_eq!(wide.hit((a.0 + 20) as f32, 1.0), None);
    }

    #[test]
    fn tabs_past_the_bar_scroll_into_reach_a_tab_at_a_time() {
        let e = rows(9);
        let at = |first| Layout::Top { x0: 76, x1: 824, entries: &e, groups: &[], first };
        let click = |lay: Layout, k: usize| {
            let r = lay.rect(k);
            lay.hit((r.0 + 10) as f32, (r.1 + 10) as f32)
        };
        let lay = at(0);
        assert_eq!(lay.rect(0).0, 76);
        assert_eq!((click(lay, 6), click(lay, 7), lay.shown(lay.rect(8))), (Some(Part::Row(6)), None, false), "the last two are out of reach");
        let first = lay.scroll(1);
        assert_eq!(first, 1);
        let lay = at(first);
        assert_eq!(lay.rect(0), (0, 0, 0, 0));
        assert_eq!((lay.rect(1).0, lay.rect(1).2), (76, lay.rect(2).2), "the widths do not change with the scroll");
        assert_eq!((click(lay, 7), click(lay, 8)), (Some(Part::Row(7)), None));
        assert_eq!(lay.hit((lay.rect(0).0 + 10) as f32, 10.0), None, "nothing is left where it was");
        let end = lay.scroll(50);
        assert_eq!(end, 2);
        assert_eq!(click(at(end), 8), Some(Part::Row(8)));
        assert_eq!((at(end).scroll(1), at(end).scroll(-1), at(0).scroll(-3)), (2, 1, 0));
        assert_eq!(lay.new_box().0, 824 - TAB_NEW);
        let few = rows(2);
        let one = Layout::Top { x0: 76, x1: 824, entries: &few, groups: &[], first: 1 };
        assert_eq!(one.new_box().0, one.rect(1).0 + one.rect(1).2 + TAB_GAP);
        assert_eq!((at(0).reveal(3), at(0).reveal(8), at(2).reveal(8), at(2).reveal(0), at(2).reveal(5)), (0, 2, 2, 0, 2));
        assert_eq!(at(99).reveal(4), 4);
    }

    #[test]
    fn the_tabs_scroll_a_group_with_its_windows_at_a_time() {
        let wg = [Some(0), Some(0), Some(0), None, None, None, None, None, None];
        let e = entries(&wg, &[false], &[1; 9], None);
        let g = [group("docs", 3)];
        let at = |first| Layout::Top { x0: 76, x1: 700, entries: &e, groups: &g, first };
        assert_eq!(e[0], Entry::Head(0));
        assert_eq!(at(0).scroll(1), 4);
        assert_eq!(unit_start(&e, 2), 0);
        assert_eq!(unit_next(&e, 2), 4);
        assert_eq!(at(2).scroll(-1), 0, "back from inside the group is its start");
        assert_eq!(at(5).scroll(-1), 4);
        assert_eq!(at(4).scroll(-1), 0);
        let lay = at(4);
        assert_eq!((lay.rect(0), lay.rect(1), lay.rect(3)), ((0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0)));
        assert_eq!(lay.rect(4).0, 76);
        assert!(lay.hit(80.0, 10.0).is_some());
        let mut containers = 0;
        lay.containers(&mut |_, _| containers += 1);
        assert_eq!(containers, 0);
        let mut containers = 0;
        at(0).containers(&mut |_, _| containers += 1);
        assert_eq!(containers, 1);
        assert_eq!(at(5).reveal(2), 0);
    }

    #[test]
    fn the_rename_field_sits_where_the_title_was_and_stops_before_the_cross() {
        let e = entries(&[Some(0), None], &[false], &[1, 1], None);
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let (row, f) = (lay.rect(2), lay.edit_rect(1).unwrap());
        assert_eq!((f.0 - row.0, f.3), (9 + 13 + 7, 22), "after the icon, 22 px tall as the reference's input");
        assert_eq!(f.1 - row.1, (ROW_H - 22) / 2, "centred in the row");
        assert!(f.0 + f.2 <= close_box(row).0, "it ends before the cross");
        assert_eq!(f.2, 220 - 2 * PAD - 29 - 30, "the reference's flex: 1 between the icon and the cross");
        let folded = entries(&[Some(0), None], &[true], &[1, 1], None);
        assert!(Layout::Side { x0: 0, y0: 42, w: 220, entries: &folded }.edit_rect(0).is_none());
        let tabs = rows(2);
        let top = Layout::Top { x0: 118, x1: 900, entries: &tabs, groups: &[], first: 0 };
        assert!(top.edit_rect(1).is_some() && top.edit_rect(2).is_none());
        let t = top.rect(1);
        assert_eq!(top.edit_rect(1).unwrap().0, t.0 + 29);
    }

    #[test]
    fn the_rename_text_scrolls_just_far_enough_to_keep_the_caret_in_view() {
        let w8 = |a: usize, z: usize| (z - a) as i32 * 8;
        assert_eq!(edit_first(0, 111, w8), 0);
        assert_eq!(edit_first(13, 111, w8), 0, "thirteen characters fit with the caret after them: no scroll yet");
        assert_eq!(edit_first(14, 111, w8), 1, "one more: scrolled by one");
        assert_eq!(edit_first(20, 111, w8), 7);
        for caret in 0..60 {
            let first = edit_first(caret, 111, w8);
            assert!(caret >= first && w8(first, caret) <= 111, "{caret}");
            assert!(first == 0 || w8(first - 1, caret) > 111, "{caret}: scrolled too far");
        }
        let w = |a: usize, z: usize| (a..z).map(|i| if i % 2 == 0 { 12 } else { 4 }).sum::<i32>();
        assert_eq!(edit_first(10, 40, w), 5);
        assert_eq!(edit_first(3, 0, w), 3, "a field with no room shows from the caret");
    }

    #[test]
    fn a_folded_group_at_the_top_shows_only_the_window_on_screen_if_it_is_its_own() {
        let wg = [Some(0), Some(0), Some(1), None];
        let open = top_entries(&wg, &[false, true], 3);
        assert_eq!(open, [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Row { win: 1, grouped: true }, Entry::Head(1), Entry::Row { win: 3, grouped: false }]);
        let wg = [Some(0), Some(0), None];
        assert_eq!(top_entries(&wg, &[true], 1), [Entry::Head(0), Entry::Row { win: 1, grouped: true }, Entry::Row { win: 2, grouped: false }]);
        assert_eq!(top_entries(&wg, &[true], 2), [Entry::Head(0), Entry::Row { win: 2, grouped: false }]);
        assert_eq!(top_entries(&[None, None], &[], 0), rows(2));
    }

    #[test]
    fn a_group_at_the_top_is_a_container_with_a_chip_and_its_tabs_like_the_reference() {
        let wg = [Some(0), Some(0), None];
        let e = top_entries(&wg, &[false], 0);
        let groups = [group("arcton", 3)];
        let lay = Layout::Top { x0: 118, x1: 900, entries: &e, groups: &groups, first: 0 };
        let (chip, a, b, loose) = (lay.rect(0), lay.rect(1), lay.rect(2), lay.rect(3));
        assert_eq!((chip.2, chip.3), (CHIP_FIXED + 7 * 8, CHIP_H));
        let mut boxes = Vec::new();
        lay.containers(&mut |g, r| boxes.push((g, r)));
        let (g, c) = boxes[0];
        assert_eq!(g, 0);
        assert_eq!((c.0 + GROUP_PAD, c.1 + GROUP_PAD, c.3), (chip.0, a.1, TAB_H + 2 * GROUP_PAD));
        assert_eq!(a.0, chip.0 + chip.2 + GROUP_INNER);
        assert_eq!(b.0, a.0 + a.2 + GROUP_INNER);
        assert_eq!(c.0 + c.2, b.0 + b.2 + GROUP_PAD);
        assert_eq!(chip.1 + chip.3 / 2, a.1 + a.3 / 2);
        assert_eq!(loose.0, c.0 + c.2 + TAB_GAP);
        assert_eq!(lay.hit((chip.0 + 20) as f32, (chip.1 + 5) as f32), Some(Part::Head(0)));
        assert_eq!(lay.hit((a.0 + 20) as f32, (a.1 + 5) as f32), Some(Part::Row(0)));
        assert_eq!(lay.hit((b.0 + 20) as f32, (b.1 + 5) as f32), Some(Part::Row(1)));
        assert_eq!(lay.hit((loose.0 + 20) as f32, (loose.1 + 5) as f32), Some(Part::Row(2)));
        assert_eq!(lay.hit((c.0 + 1) as f32, (c.1 + 1) as f32), None);
        assert_eq!(lay.new_box().0, loose.0 + loose.2 + TAB_GAP);
    }

    #[test]
    fn the_tabs_make_room_for_the_chips_and_the_containers() {
        let wg = [Some(0), Some(0), Some(1), None];
        let e = top_entries(&wg, &[false, false], 0);
        let groups = [group("arcton", 3), group("docs", 1)];
        for x1 in [500, 700, 900, 1400] {
            let lay = Layout::Top { x0: 118, x1, entries: &e, groups: &groups, first: 0 };
            let plus = lay.new_box();
            let last = lay.rect(e.len() - 1);
            assert!(plus.0 + plus.2 <= x1, "{x1}: the + fits");
            if last.0 + last.2 + TAB_GAP <= plus.0 {
                assert_eq!(plus.0, last.0 + last.2 + TAB_GAP, "{x1}");
            }
            let w = lay.rect(1).2;
            assert!((TAB_MIN..=TAB_W).contains(&w), "{x1}");
            assert_eq!([lay.rect(2).2, lay.rect(4).2, lay.rect(5).2], [w; 3], "{x1}");
        }
        let narrow = Layout::Top { x0: 118, x1: 500, entries: &e, groups: &groups, first: 0 };
        let roomy = Layout::Top { x0: 118, x1: 1400, entries: &e, groups: &groups, first: 0 };
        assert!(narrow.rect(1).2 < roomy.rect(1).2);
        assert_eq!(roomy.rect(1).2, TAB_W);
    }

    #[test]
    fn what_does_not_fit_the_bar_is_left_out_and_the_plus_stays_in_reach() {
        let e = rows(20);
        let lay = Layout::Top { x0: 118, x1: 600, entries: &e, groups: &[], first: 0 };
        let plus = lay.new_box();
        assert_eq!(plus.0 + plus.2, 600, "the + is pinned to the end of the bar");
        let seen = (0..e.len()).filter(|&k| lay.shown(lay.rect(k))).count();
        assert!(seen > 0 && seen < 20);
        let off = lay.rect(19);
        assert_eq!(lay.hit((off.0 + 10) as f32, (off.1 + 5) as f32), None);
        assert_eq!(lay.hit((plus.0 + 5) as f32, (plus.1 + 5) as f32), Some(Part::New));
        let last = lay.rect(seen - 1);
        assert!(last.0 + last.2 + TAB_GAP <= plus.0);
    }

    #[test]
    fn long_names_make_the_chip_at_most_180_px() {
        let long = group("a very very long group name indeed", 12);
        assert_eq!(chip_w(&long), CHIP_MAX, "a long name takes all a chip has room for, and no more");
        assert_eq!(chip_w(&group("x", 1)), CHIP_FIXED + 2 * 8);
        assert_eq!(label_w(50, CHIP_MAX), CHIP_MAX);
    }

    #[test]
    fn a_status_is_the_busiest_of_the_panes() {
        use Status::*;
        assert_eq!(Status::of([]), Idle);
        assert_eq!(Status::of([Idle, Idle]), Idle);
        assert_eq!(Status::of([Idle, Failed]), Failed);
        assert_eq!(Status::of([Failed, Running, Idle]), Running, "a command running says more than a failed one");
        assert_eq!(Status::of([Running]), Running);
        let (waits, works) = (Agent(crate::base::agent::Agent::Claude, State::Waiting), Agent(crate::base::agent::Agent::Claude, State::Working));
        assert_eq!(Status::of([Failed, works, Idle]), works, "an agent says more than a failure");
        assert_eq!(Status::of([works, Running]), Running, "a command running says more than an agent at work");
        assert_eq!(Status::of([Running, waits, works]), waits, "an agent waiting for the user says the most");
        let other = Agent(crate::base::agent::Agent::Codex, State::Unknown);
        assert_eq!(Status::of([other, works]), other, "the first of equals");
    }

    #[test]
    fn the_spinner_turns_once_in_800_ms() {
        assert_eq!(spin_phase(0), 0.0);
        assert_eq!(spin_phase(400), 0.5);
        assert_eq!(spin_phase(800), 0.0);
        assert!((spin_phase(1_000_200) - 0.25).abs() < 1e-6);
    }

    fn panel() -> Vec<Entry> {
        entries(&[Some(0), Some(0), Some(1), None, None], &[false, true], &[1, 2, 1, 1, 1], None)
    }

    #[test]
    fn a_window_over_a_row_goes_before_or_after_it_by_the_half_the_pointer_is_in() {
        let e = panel();
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let r3 = lay.rect(6);
        let (x, up) = ((r3.0 + 20) as f32, (r3.1 + 3) as f32);
        assert_eq!(lay.target(Grab::Win(4), x, up), Some(Target::Near { win: 3, after: false }));
        assert_eq!(lay.target(Grab::Win(4), x, (r3.1 + r3.3 - 3) as f32), Some(Target::Near { win: 3, after: true }));
        assert_eq!(lay.target(Grab::Win(3), x, up), None);
        let (row1, p0, p1) = (lay.rect(2), lay.rect(3), lay.rect(4));
        assert_eq!(lay.target(Grab::Win(4), x, (p0.1 + 2) as f32), Some(Target::Near { win: 1, after: false }));
        assert_eq!(lay.target(Grab::Win(4), x, (p1.1 + p1.3 - 2) as f32), Some(Target::Near { win: 1, after: true }));
        assert_eq!(lay.target(Grab::Win(4), x, (row1.1 + 2) as f32), Some(Target::Near { win: 1, after: false }));
        let gap = (r3.1 + r3.3) as f32;
        assert_eq!(lay.target(Grab::Win(0), x, gap + 0.5), Some(Target::Near { win: 4, after: false }));
    }

    #[test]
    fn a_window_over_a_header_goes_into_the_group_and_on_the_empty_part_out_of_all() {
        let e = panel();
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let (h0, h1) = (lay.rect(0), lay.rect(5));
        assert_eq!(lay.target(Grab::Win(3), (h0.0 + 30) as f32, (h0.1 + 5) as f32), Some(Target::Into(0)));
        assert_eq!(lay.target(Grab::Win(3), (h1.0 + 30) as f32, (h1.1 + 5) as f32), Some(Target::Into(1)));
        let last = lay.rect(7);
        assert_eq!(lay.target(Grab::Win(0), 30.0, (last.1 + last.3 + 40) as f32), Some(Target::End));
        assert_eq!(lay.target(Grab::Win(0), 300.0, (h0.1 + 5) as f32), None);
        assert_eq!(lay.target(Grab::Win(0), 30.0, 50.0), None);
        assert_eq!(lay.target(Grab::Group(0), 30.0, (last.1 + last.3 + 40) as f32), None);
    }

    #[test]
    fn a_group_over_another_goes_before_or_after_it_and_over_a_loose_window_after_the_last() {
        let e = panel();
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let (h0, row0, h1, loose) = (lay.rect(0), lay.rect(1), lay.rect(5), lay.rect(6));
        let x = (h1.0 + 30) as f32;
        assert_eq!(lay.target(Grab::Group(0), x, (h1.1 + 2) as f32), Some(Target::Beside { group: 1, after: false }));
        assert_eq!(lay.target(Grab::Group(0), x, (h1.1 + h1.3 - 2) as f32), Some(Target::Beside { group: 1, after: true }));
        assert_eq!(lay.target(Grab::Group(1), (row0.0 + 30) as f32, (row0.1 + 2) as f32), Some(Target::Beside { group: 0, after: false }));
        assert_eq!(lay.target(Grab::Group(1), (row0.0 + 30) as f32, (row0.1 + row0.3 - 2) as f32), Some(Target::Beside { group: 0, after: true }));
        assert_eq!(lay.target(Grab::Group(0), (h0.0 + 30) as f32, (h0.1 + 5) as f32), None);
        assert_eq!(lay.target(Grab::Group(0), (loose.0 + 30) as f32, (loose.1 + 5) as f32), Some(Target::Beside { group: 1, after: true }));
        assert_eq!(lay.target(Grab::Group(1), (loose.0 + 30) as f32, (loose.1 + 5) as f32), None);
    }

    #[test]
    fn at_the_top_a_window_goes_by_the_half_of_the_tab_and_into_a_chip() {
        let wg = [Some(0), Some(0), None, None];
        let e = top_entries(&wg, &[false], 0);
        let groups = [group("arcton", 2)];
        let lay = Layout::Top { x0: 118, x1: 900, entries: &e, groups: &groups, first: 0 };
        let (chip, a, loose) = (lay.rect(0), lay.rect(1), lay.rect(4));
        let y = (a.1 + 10) as f32;
        assert_eq!(lay.target(Grab::Win(3), (chip.0 + 10) as f32, y), Some(Target::Into(0)));
        assert_eq!(lay.target(Grab::Win(3), (a.0 + 10) as f32, y), Some(Target::Near { win: 0, after: false }));
        assert_eq!(lay.target(Grab::Win(3), (a.0 + a.2 - 10) as f32, y), Some(Target::Near { win: 0, after: true }));
        assert_eq!(lay.target(Grab::Win(0), (a.0 + 10) as f32, y), None, "over itself");
        assert_eq!(lay.target(Grab::Win(0), (loose.0 + 10) as f32, y), Some(Target::Near { win: 3, after: false }));
        let plus = lay.new_box();
        assert_eq!(lay.target(Grab::Win(0), (plus.0 + 5) as f32, y), Some(Target::End));
        assert_eq!(lay.target(Grab::Win(0), 890.0, y), Some(Target::End));
        assert_eq!(lay.target(Grab::Group(0), (loose.0 + 10) as f32, y), None);
        assert_eq!(lay.target(Grab::Win(3), (a.0 + 10) as f32, 60.0), None, "below the bar");
        assert_eq!(lay.target(Grab::Win(3), 50.0, y), None, "left of the tabs");
        assert_eq!(lay.target(Grab::Win(3), 920.0, y), None, "past the bar");
    }

    #[test]
    fn marks_sit_on_the_edge_the_drop_would_use() {
        let e = panel();
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let (row, loose, h1) = (lay.rect(6), lay.rect(7), lay.rect(5));
        assert_eq!(lay.mark(Target::Near { win: 3, after: false }), Some(Mark::Line((row.0, row.1 - MARK, row.2, MARK))));
        assert_eq!(lay.mark(Target::Near { win: 3, after: true }), Some(Mark::Line((row.0, row.1 + row.3, row.2, MARK))));
        let (w1, p1) = (lay.rect(2), lay.rect(4));
        assert_eq!(lay.mark(Target::Near { win: 1, after: true }), Some(Mark::Line((w1.0, p1.1 + p1.3, w1.2, MARK))));
        assert_eq!(lay.mark(Target::Into(1)), Some(Mark::Ring(h1, 1)));
        let h0 = lay.rect(0);
        assert_eq!(lay.mark(Target::Beside { group: 0, after: false }), Some(Mark::Line((h0.0, h0.1 - MARK, h0.2, MARK))));
        assert_eq!(lay.mark(Target::Beside { group: 0, after: true }), Some(Mark::Line((h0.0, p1.1 + p1.3, h0.2, MARK))));
        let Some(Mark::Line((_, y, _, _))) = lay.mark(Target::End) else { panic!() };
        assert!(y > loose.1 + loose.3);
        let wg = [Some(0), None];
        let te = top_entries(&wg, &[false], 0);
        let groups = [group("g", 1)];
        let top = Layout::Top { x0: 118, x1: 900, entries: &te, groups: &groups, first: 0 };
        let (chip, tab, free) = (top.rect(0), top.rect(1), top.rect(2));
        assert_eq!(top.mark(Target::Near { win: 1, after: false }), Some(Mark::Line((free.0 - MARK, free.1, MARK, free.3))));
        assert_eq!(top.mark(Target::Near { win: 0, after: true }), Some(Mark::Line((tab.0 + tab.2, tab.1, MARK, tab.3))));
        assert_eq!(top.mark(Target::Into(0)), Some(Mark::Ring(chip, 0)));
        let mut c = (0, (0, 0, 0, 0));
        top.containers(&mut |g, r| c = (g, r));
        assert_eq!(top.mark(Target::Beside { group: 0, after: false }), Some(Mark::Line((c.1.0 - MARK, c.1.1, MARK, c.1.3))));
        assert_eq!(top.mark(Target::Near { win: 9, after: true }), None);
    }

    #[test]
    fn a_drag_from_a_press_to_a_drop_does_what_its_mark_promised() {
        let wg = [Some(0), Some(0), None, None];
        let e = entries(&wg, &[false], &[1; 4], None);
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        let head = lay.rect(0);
        let to = lay.target(Grab::Win(3), (head.0 + 30) as f32, (head.1 + 5) as f32).unwrap();
        assert_eq!(lay.mark(to), Some(Mark::Ring(head, 0)));
        let a = crate::workspace::dnd::arrange(&wg, 1, Grab::Win(3), to).unwrap();
        assert_eq!((a.order.as_slice(), a.group.as_slice()), (&[3, 0, 1, 2][..], &[Some(0), Some(0), Some(0), None][..]));
        let wg2 = a.group;
        let e2 = entries(&wg2, &[false], &[1; 4], None);
        assert_eq!(e2, [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Row { win: 1, grouped: true }, Entry::Row { win: 2, grouped: true }, Entry::Row { win: 3, grouped: false }]);

        let te = top_entries(&wg, &[false], 0);
        let groups = [group("g", 2)];
        let top = Layout::Top { x0: 118, x1: 900, entries: &te, groups: &groups, first: 0 };
        let tab = top.rect(2);
        let to = top.target(Grab::Win(3), (tab.0 + 5) as f32, (tab.1 + 5) as f32).unwrap();
        assert_eq!(to, Target::Near { win: 1, after: false });
        assert_eq!(top.mark(to), Some(Mark::Line((tab.0 - MARK, tab.1, MARK, tab.3))));
        let a = crate::workspace::dnd::arrange(&wg, 1, Grab::Win(3), to).unwrap();
        assert_eq!((a.order.as_slice(), a.group.as_slice()), (&[0, 3, 1, 2][..], &[Some(0), Some(0), Some(0), None][..]));
    }

    #[test]
    fn the_ghost_follows_the_pointer_inside_the_list() {
        let region = (10, 40, 200, 300);
        assert_eq!(ghost_at(region, (100, 30), (100.0, 100.0), (20.0, 5.0)), (80, 95));
        assert_eq!(ghost_at(region, (100, 30), (0.0, 0.0), (20.0, 5.0)), (10, 40));
        assert_eq!(ghost_at(region, (100, 30), (500.0, 900.0), (20.0, 5.0)), (110, 310));
        assert_eq!(ghost_at((10, 40, 100, 30), (100, 30), (50.0, 90.0), (0.0, 0.0)), (10, 40));
    }

    #[test]
    fn what_is_grabbed_is_found_by_its_box() {
        let e = panel();
        let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
        assert_eq!(lay.grab_box(Grab::Win(3)), Some(lay.rect(6)));
        assert_eq!(lay.grab_box(Grab::Group(1)), Some(lay.rect(5)));
        assert_eq!(lay.grab_box(Grab::Win(2)), None);
        assert_eq!(lay.grab_box(Grab::Group(7)), None);
    }

    #[test]
    fn counts_are_written_without_a_string() {
        for n in [0, 1, 9, 10, 99, 100, 12345, usize::MAX] {
            assert_eq!(dec(n, &mut [0; 20]), n.to_string());
            assert_eq!(digits(n), n.to_string().len() as i32);
        }
    }

    #[test]
    fn the_items_are_read_back_as_they_were_pushed() {
        let mut it = Items::default();
        for round in 0..2 {
            it.clear();
            it.push_win("one", true, false, 2, Status::Running);
            it.push_pane(true, Status::Running, |t| t.push_str("Pane 1"));
            it.push_pane(false, Status::Idle, |t| t.push_str("Pane 2 \u{b7} vim"));
            it.push_win("two", false, true, 0, Status::Idle);
            it.push_win("three", false, false, 3, Status::Failed);
            it.push_pane(false, Status::Failed, |t| t.push_str("Pane 1"));
            assert_eq!(it.len(), 3, "round {round}");
            let one = it.win(0);
            assert_eq!((one.title, one.selected, one.unread, one.badge, one.status), ("one", true, false, 2, Status::Running));
            assert_eq!((it.pane(0, 1).title, it.pane(0, 1).active, it.pane(0, 1).status), ("Pane 2 \u{b7} vim", false, Status::Idle));
            assert_eq!(it.win(1).title, "two");
            assert_eq!((it.pane(2, 0).title, it.pane(2, 0).status), ("Pane 1", Status::Failed), "a pane belongs to the window before it");
        }
    }
}
