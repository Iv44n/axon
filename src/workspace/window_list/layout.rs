use super::*;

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

pub fn measure(groups: &mut [GroupItem], soft: &Soft) {
    let mut buf = [0u8; 20];
    for g in groups {
        let count = soft.ui_width(dec(g.count, &mut buf), COUNT_PX);
        g.label_w = label_w(soft.ui_width(&g.name, TITLE_PX), count);
    }
}

pub(super) fn label_w(name_w: i32, count_w: i32) -> i32 {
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

pub fn top_entries(win_group: &[Option<usize>], collapsed: &[bool], active: usize) -> Vec<Entry> {
    entries(win_group, collapsed, &[], Some(active))
}

pub(super) fn digits(n: usize) -> i32 {
    n.checked_ilog10().map_or(1, |l| l as i32 + 1)
}

pub(super) fn chip_w(g: &GroupItem) -> i32 {
    CHIP_FIXED + g.label_w
}

#[derive(Clone, Copy)]
pub(super) enum Placed {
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

pub(super) fn unit_start(entries: &[Entry], i: usize) -> usize {
    let mut i = i.min(entries.len());
    while i > 0 && i < entries.len() && matches!(entries[i], Entry::Row { grouped: true, .. } | Entry::Pane { .. }) {
        i -= 1;
    }
    i
}

pub(super) fn unit_next(entries: &[Entry], i: usize) -> usize {
    let mut j = unit_start(entries, i) + 1;
    while j < entries.len() && matches!(entries[j], Entry::Row { grouped: true, .. } | Entry::Pane { .. }) {
        j += 1;
    }
    j.min(entries.len())
}

impl<'a> Layout<'a> {
    pub(super) fn each(self, f: &mut dyn FnMut(usize, Rect) -> bool) {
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

    pub(super) fn top_walk(self, f: &mut dyn FnMut(Placed) -> bool) -> i32 {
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

    pub(super) fn rect(self, k: usize) -> Rect {
        let mut found = (0, 0, 0, 0);
        self.each(&mut |i, r| {
            if i == k {
                found = r;
            }
            i == k
        });
        found
    }

    pub(super) fn entries(self) -> &'a [Entry] {
        match self {
            Layout::Side { entries, .. } | Layout::Top { entries, .. } => entries,
        }
    }

    pub(super) fn entry(self, k: usize) -> Entry {
        match self {
            Layout::Side { entries, .. } | Layout::Top { entries, .. } => entries[k],
        }
    }

    pub(super) fn group_box(self) -> Option<Rect> {
        match self {
            Layout::Side { x0, y0, w, .. } => Some((x0 + w - 6 - BTN, y0 + HEAD_TOP, BTN, BTN)),
            Layout::Top { .. } => None,
        }
    }

    pub(super) fn new_box(self) -> Rect {
        match self {
            Layout::Side { x0, y0, w, .. } => (x0 + w - 6 - 2 * BTN - 2, y0 + HEAD_TOP, BTN, BTN),
            Layout::Top { x0, x1, .. } => {
                let end = self.top_walk(&mut |_| false);
                let at = if end + TAB_NEW <= x1 { end } else { (x1 - TAB_NEW).max(x0) };
                (at, (TITLE_H as i32 - 1 - TAB_H) / 2, TAB_NEW, TAB_H)
            }
        }
    }

    pub(super) fn shown(self, r: Rect) -> bool {
        match self {
            Layout::Side { .. } => true,
            Layout::Top { .. } => r.2 > 0 && r.0 + r.2 + TAB_GAP <= self.new_box().0,
        }
    }

    pub(super) fn from(self, first: usize) -> Layout<'a> {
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

    pub(super) fn block(self, win: usize) -> Option<Rect> {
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

    pub(super) fn group_block(self, g: usize) -> Option<Rect> {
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

    pub(super) fn group_at(self, k: usize) -> Option<usize> {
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

    pub(super) fn last_group(self) -> Option<usize> {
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

    pub(super) fn containers(self, f: &mut dyn FnMut(usize, Rect)) {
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

pub(super) fn close_box((x, y, w, h): Rect) -> Rect {
    (x + w - 5 - CLOSE, y + (h - CLOSE) / 2, CLOSE, CLOSE)
}

pub(super) fn pane_close_box((x, y, w, h): Rect) -> Rect {
    (x + w - PANE_RIGHT - CLOSE, y + (h - CLOSE) / 2, CLOSE, CLOSE)
}

impl Layout<'_> {
    pub fn edit_rect(self, win: usize) -> Option<Rect> {
        let k = self.entries().iter().position(|e| matches!(e, Entry::Row { win: w, .. } if *w == win))?;
        let r = self.rect(k);
        self.shown(r).then(|| edit_box(r))
    }
}
