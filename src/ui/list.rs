use crate::{
    render::icons::{self, Icon},
    term::input::sym,
    base::geom::Rect,
    ui::overlay::{Cap, Ink, KBD_GAP, PX, PX_HEAD, PX_SMALL, Text, accent, dim, faint, fg, kbd, kbd_row},
    render::paint::{Paint, WHITE},
    base::palette::group_color,
    platform::Key,
};

pub const MAX_QUERY: usize = 40;
pub const MAX_ALL: usize = 70;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Span {
    start: u32,
    len: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Dot(u8),
    Icon(Icon),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Entry<'a> {
    pub label: &'a str,
    pub desc: &'a str,
    pub keywords: &'a str,
    pub keys: &'a str,
    pub group: &'a str,
    pub mark: Mark,
    pub id: u32,
}

#[derive(Clone, Copy, Debug)]
struct Item {
    label: Span,
    desc: Span,
    keywords: Span,
    keys: Span,
    group: u8,
    mark: Mark,
    id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub pad: i32,
    pub head: i32,
    pub item: i32,
    pub item2: i32,
}

pub const PALETTE: Metrics = Metrics { pad: 6, head: 28, item: 40, item2: 51 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Head(u8),
    Item(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub row: Row,
    pub top: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Ignored,
    Same,
    Moved,
    Chose(usize),
}

pub struct List {
    pool: String,
    items: Vec<Item>,
    groups: Vec<Span>,
    shown: Vec<u32>,
    hit_at: Vec<(u32, u32)>,
    hits: Vec<u16>,
    query: String,
    q: Vec<char>,
    t: Vec<char>,
    scored: Vec<(i32, u32)>,
    sel: usize,
    scroll: i32,
    pub view: i32,
    pub metrics: Metrics,
    pub max_query: usize,
    pub max_all: usize,
}

pub fn fold(c: char) -> char {
    let l = c.to_lowercase().next().unwrap_or(c);
    match l {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

pub fn score(q: &[char], t: &[char], hits: Option<&mut Vec<u16>>) -> Option<i32> {
    if q.is_empty() {
        return None;
    }
    if let Some(i) = t.windows(q.len()).position(|w| w == q) {
        if let Some(h) = hits {
            h.extend((i..i + q.len()).map(|p| p as u16));
        }
        return Some(100 - i.min(60) as i32);
    }
    let mut at = 0;
    let mut found = Vec::new();
    for (i, c) in t.iter().enumerate() {
        if at < q.len() && *c == q[at] {
            found.push(i as u16);
            at += 1;
        }
    }
    if at < q.len() {
        return None;
    }
    if let Some(h) = hits {
        h.extend(found);
    }
    Some(20)
}

impl Default for List {
    fn default() -> List {
        List::new(PALETTE)
    }
}

impl List {
    pub fn new(metrics: Metrics) -> List {
        List {
            pool: String::new(),
            items: Vec::new(),
            groups: Vec::new(),
            shown: Vec::new(),
            hit_at: Vec::new(),
            hits: Vec::new(),
            query: String::new(),
            q: Vec::new(),
            t: Vec::new(),
            scored: Vec::new(),
            sel: 0,
            scroll: 0,
            view: 0,
            metrics,
            max_query: MAX_QUERY,
            max_all: MAX_ALL,
        }
    }

    fn span(&mut self, s: &str) -> Span {
        let start = self.pool.len() as u32;
        self.pool.push_str(s);
        Span { start, len: s.len() as u32 }
    }

    fn get(&self, s: Span) -> &str {
        &self.pool[s.start as usize..(s.start + s.len) as usize]
    }

    pub fn push(&mut self, e: Entry) -> usize {
        let group = match (0..self.groups.len()).find(|&g| self.get(self.groups[g]) == e.group) {
            Some(g) => g,
            None => {
                let s = self.span(e.group);
                self.groups.push(s);
                self.groups.len() - 1
            }
        };
        let item = Item { label: self.span(e.label), desc: self.span(e.desc), keywords: self.span(e.keywords), keys: self.span(e.keys), group: group as u8, mark: e.mark, id: e.id };
        self.items.push(item);
        self.items.len() - 1
    }

    #[cfg(test)]
    pub fn total(&self) -> usize {
        self.items.len()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn index(&self, n: usize) -> Option<usize> {
        self.shown.get(n).map(|&i| i as usize)
    }

    pub fn id(&self, entry: usize) -> u32 {
        self.items[entry].id
    }

    pub fn label(&self, entry: usize) -> &str {
        self.get(self.items[entry].label)
    }

    pub fn desc(&self, entry: usize) -> &str {
        self.get(self.items[entry].desc)
    }

    pub fn keys(&self, entry: usize) -> &str {
        self.get(self.items[entry].keys)
    }

    pub fn group(&self, entry: usize) -> &str {
        self.get(self.groups[self.items[entry].group as usize])
    }

    pub fn mark(&self, entry: usize) -> Mark {
        self.items[entry].mark
    }

    pub fn hits(&self, n: usize) -> &[u16] {
        self.hit_at.get(n).map_or(&[], |&(a, b)| &self.hits[a as usize..b as usize])
    }

    pub fn label_hits(&self, n: usize) -> impl Iterator<Item = usize> + Clone + '_ {
        let len = self.index(n).map_or(0, |e| self.label(e).chars().count());
        self.hits(n).iter().map(|&p| p as usize).take_while(move |&p| p < len)
    }

    pub fn desc_hits(&self, n: usize) -> impl Iterator<Item = usize> + Clone + '_ {
        let (from, len) = self.index(n).map_or((0, 0), |e| (self.label(e).chars().count() + 1, self.desc(e).chars().count()));
        self.hits(n).iter().map(|&p| p as usize).filter(move |&p| p >= from && p < from + len).map(move |p| p - from)
    }

    pub fn filter(&mut self, query: &str) {
        self.shown.clear();
        self.hit_at.clear();
        self.hits.clear();
        self.query.clear();
        self.query.push_str(query.trim());
        self.q.clear();
        self.q.extend(self.query.chars().map(fold));
        (self.sel, self.scroll) = (0, 0);
        if self.q.is_empty() {
            let n = self.items.len().min(self.max_all);
            self.shown.extend(0..n as u32);
            self.hit_at.resize(n, (0, 0));
            return;
        }
        let mut scored = std::mem::take(&mut self.scored);
        scored.clear();
        for i in 0..self.items.len() {
            self.searchable(i);
            if let Some(s) = score(&self.q, &self.t, None) {
                scored.push((s, i as u32));
            }
        }
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        scored.truncate(self.max_query);
        for &(_, i) in &scored {
            self.searchable(i as usize);
            let from = self.hits.len() as u32;
            let mut hits = std::mem::take(&mut self.hits);
            score(&self.q, &self.t, Some(&mut hits));
            self.hits = hits;
            self.hit_at.push((from, self.hits.len() as u32));
            self.shown.push(i);
        }
        self.scored = scored;
    }

    fn searchable(&mut self, i: usize) {
        let it = self.items[i];
        let mut t = std::mem::take(&mut self.t);
        t.clear();
        let (l, d, k) = (self.get(it.label), self.get(it.desc), self.get(it.keywords));
        t.extend(l.chars().map(fold).chain([' ']).chain(d.chars().map(fold)).chain([' ']).chain(k.chars().map(fold)));
        self.t = t;
    }

    fn row_h(&self, it: &Item) -> i32 {
        if it.desc.len > 0 { self.metrics.item2 } else { self.metrics.item }
    }

    pub fn rows(&self) -> Rows<'_> {
        Rows { l: self, k: 0, head_done: false, y: self.metrics.pad }
    }

    pub fn content_h(&self) -> i32 {
        self.rows().last().map_or(2 * self.metrics.pad, |r| r.top + r.h + self.metrics.pad)
    }

    fn max_scroll(&self) -> i32 {
        (self.content_h() - self.view).max(0)
    }

    pub fn scroll(&self) -> i32 {
        self.scroll
    }

    #[cfg(test)]
    pub fn overflows(&self) -> bool {
        self.content_h() > self.view
    }

    #[cfg(test)]
    pub fn thumb(&self) -> Option<(i32, i32)> {
        self.thumb_in(self.view)
    }

    pub fn thumb_in(&self, view: i32) -> Option<(i32, i32)> {
        let content = self.content_h();
        if content <= view || view <= 0 {
            return None;
        }
        let h = (view as i64 * view as i64 / content as i64).max(20).min(view as i64) as i32;
        let travel = view - h;
        let scroll = self.scroll.min(content - view);
        let top = (scroll as i64 * travel as i64 / (content - view).max(1) as i64) as i32;
        Some((top, h))
    }

    pub fn selected(&self) -> usize {
        self.sel
    }

    pub fn chosen(&self) -> Option<usize> {
        self.index(self.sel)
    }

    fn place_of(&self, n: usize) -> Option<Placed> {
        self.rows().find(|r| r.row == Row::Item(n))
    }

    fn reveal(&mut self) {
        let Some(r) = self.place_of(self.sel).filter(|_| self.view > 0) else { return };
        if self.sel == 0 {
            self.scroll = 0;
        } else if r.top < self.scroll {
            self.scroll = r.top;
        } else if r.top + r.h + self.metrics.pad > self.scroll + self.view && self.sel + 1 == self.shown.len() {
            self.scroll = r.top + r.h + self.metrics.pad - self.view;
        } else if r.top + r.h > self.scroll + self.view {
            self.scroll = r.top + r.h - self.view;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll());
    }

    pub fn select(&mut self, n: usize) -> bool {
        let n = n.min(self.shown.len().saturating_sub(1));
        let moved = n != self.sel;
        self.sel = n;
        self.reveal();
        moved
    }

    fn page(&self) -> usize {
        ((self.view / self.metrics.item.max(1)) as usize).saturating_sub(1).max(1)
    }

    pub fn key(&mut self, k: &Key) -> Nav {
        let n = self.shown.len();
        let to = match k.sym {
            _ if k.mods.alt => return Nav::Ignored,
            sym::UP | sym::KP_UP if n > 0 => (self.sel + n - 1) % n,
            sym::DOWN | sym::KP_DOWN if n > 0 => (self.sel + 1) % n,
            sym::PAGE_UP | sym::KP_PAGE_UP if n > 0 => self.sel.saturating_sub(self.page()),
            sym::PAGE_DOWN | sym::KP_PAGE_DOWN if n > 0 => (self.sel + self.page()).min(n - 1),
            sym::HOME | sym::KP_HOME if n > 0 => 0,
            sym::END | sym::KP_END if n > 0 => n - 1,
            sym::RETURN | sym::KP_ENTER => return self.chosen().map_or(Nav::Same, Nav::Chose),
            sym::UP | sym::DOWN | sym::PAGE_UP | sym::PAGE_DOWN | sym::HOME | sym::END | sym::KP_UP | sym::KP_DOWN | sym::KP_PAGE_UP | sym::KP_PAGE_DOWN | sym::KP_HOME | sym::KP_END => return Nav::Same,
            _ => return Nav::Ignored,
        };
        if self.select(to) { Nav::Moved } else { Nav::Same }
    }

    pub fn scroll_by(&mut self, dy: f32) -> bool {
        let to = (self.scroll + dy.round() as i32).clamp(0, self.max_scroll());
        std::mem::replace(&mut self.scroll, to) != to
    }

    pub fn row_at(&self, y: i32) -> Option<usize> {
        let y = y + self.scroll;
        self.rows().find_map(|r| match r.row {
            Row::Item(n) if y >= r.top && y < r.top + r.h => Some(n),
            _ => None,
        })
    }

    pub fn hover(&mut self, y: i32) -> bool {
        match self.row_at(y) {
            Some(n) if n != self.sel => {
                self.sel = n;
                true
            }
            _ => false,
        }
    }
}

pub struct Rows<'a> {
    l: &'a List,
    k: usize,
    head_done: bool,
    y: i32,
}

impl Iterator for Rows<'_> {
    type Item = Placed;

    fn next(&mut self) -> Option<Placed> {
        let l = self.l;
        let it = l.items.get(*l.shown.get(self.k)? as usize)?;
        let new_group = self.k == 0 || l.items[l.shown[self.k - 1] as usize].group != it.group;
        let (row, h) = if self.query_is_empty() && new_group && !self.head_done {
            self.head_done = true;
            (Row::Head(it.group), l.metrics.head)
        } else {
            self.head_done = false;
            self.k += 1;
            (Row::Item(self.k - 1), l.row_h(it))
        };
        let p = Placed { row, top: self.y, h };
        self.y += h;
        Some(p)
    }
}

impl Rows<'_> {
    fn query_is_empty(&self) -> bool {
        self.l.q.is_empty()
    }
}

pub fn clipped<'a>(p: &'a mut Paint, y0: i32, y1: i32) -> Paint<'a> {
    let (w, h) = (p.w, p.h as i32);
    let (f0, f1) = ((y0 + p.oy).clamp(0, h), (y1 + p.oy).clamp(0, h));
    let (a, b) = ((f0 as usize * w).min(p.fb.len()), (f1.max(f0) as usize * w).min(p.fb.len()));
    Paint { fb: &mut p.fb[a..b], w, h: (f1 - f0).max(0) as usize, ox: p.ox, oy: p.oy - f0, fade: p.fade }
}

pub const FOOT_H: i32 = 35;

pub type Hint<'a> = (&'a [Cap<'a>], &'a str);

pub fn paint_footer(p: &mut Paint, t: &Text, (x, y, w, _): Rect, hints: &[Hint]) {
    p.shape((x, y, x + w, y + 1), WHITE, 0.07, &|_, _| 1.0);
    let cy = y + 1 + (FOOT_H - 1) / 2;
    let mut at = x + 16;
    for (caps, label) in hints {
        for &c in caps.iter() {
            at += kbd(p, t, at, cy, c, 1.0) + KBD_GAP;
        }
        t.draw(p, at, cy, label, Ink::new(PX_SMALL, faint()));
        at += t.width(label, PX_SMALL) + 16;
    }
}

fn highlighted(p: &mut Paint, t: &Text, x: i32, cy: i32, s: &str, ink: Ink, hits: impl Iterator<Item = usize> + Clone) -> i32 {
    if hits.clone().next().is_none() {
        t.draw(p, x, cy, s, ink);
        return t.width(s, ink.px);
    }
    let mut at = x;
    let (mut from, mut lit) = (0, false);
    let flush = |p: &mut Paint, run: &str, lit: bool, at: &mut i32| {
        if !run.is_empty() {
            t.draw(p, *at, cy, run, if lit { Ink { c: accent(), ..ink } } else { ink });
            *at += t.width(run, ink.px);
        }
    };
    for (i, (b, _)) in s.char_indices().enumerate() {
        let on = hits.clone().any(|h| h == i);
        if on != lit {
            flush(p, &s[from..b], lit, &mut at);
            (from, lit) = (b, on);
        }
    }
    flush(p, &s[from..], lit, &mut at);
    at - x
}

pub fn paint(p: &mut Paint, t: &Text, l: &List, r: Rect, empty: &str) {
    let (x, y, w, h) = r;
    if l.is_empty() {
        let msg = format!("{empty} «{}».", l.query());
        let msg = t.fit(&msg, PX, w - 32);
        let mw = t.width(&msg, PX);
        t.draw(p, x + (w - mw) / 2, y + 6 + 28 + 9, &msg, Ink::new(PX, dim()));
        return;
    }
    let overflow = l.content_h() > h;
    let bar = if overflow { 10 } else { 0 };
    let scroll = l.scroll().min((l.content_h() - h).max(0));
    let mut p = clipped(p, y, y + h);
    let p = &mut p;
    let pad = l.metrics.pad;
    for r in l.rows() {
        let top = y - scroll + r.top;
        if top + r.h <= y || top >= y + h {
            continue;
        }
        let rx = x + pad;
        let rw = w - 2 * pad - bar;
        match r.row {
            Row::Head(g) => {
                let name = l.group_name(g);
                t.draw(p, rx + 10, top + 4 + (r.h - 4) / 2, name, Ink::new(PX_HEAD, faint()));
            }
            Row::Item(n) => paint_item(p, t, l, n, (rx, top, rw, r.h)),
        }
    }
    if let Some((ty, th)) = l.thumb_in(h) {
        p.rrect((x + w - 8, y + ty, 5, th), 2.5, WHITE, 0.16);
    }
}

fn paint_item(p: &mut Paint, t: &Text, l: &List, n: usize, (x, y, w, h): Rect) {
    let Some(e) = l.index(n) else { return };
    let cy = y + h / 2;
    if n == l.selected() {
        p.rrect((x, y, w, h), 9.0, WHITE, 0.09);
    }
    let (bx, by) = (x + 10, cy - 12);
    p.rrect((bx, by, 24, 24), 7.0, WHITE, 0.05);
    match l.mark(e) {
        Mark::None => {}
        Mark::Icon(i) => icons::paint(p, i, (bx as f32 + 12.0, cy as f32), 13.0, 1.5, dim(), 1.0),
        Mark::Dot(c) => p.disc(bx as f32 + 12.0, cy as f32, 4.5, group_color(c), 1.0),
    }
    let tx = bx + 24 + 11;
    let mut right = x + w - 10;
    let keys = l.keys(e);
    if !keys.is_empty() {
        right = kbd_row(p, t, right, cy, keys, 1.0);
    }
    if !l.query().is_empty() {
        let g = l.group(e);
        let gw = t.width(g, PX_HEAD);
        right -= if keys.is_empty() { 0 } else { 6 };
        t.draw(p, right - gw, cy, g, Ink::new(PX_HEAD, faint()));
        right -= gw + 11;
    } else {
        right -= 11;
    }
    let room = (right - tx).max(0);
    let desc = l.desc(e);
    let label = t.fit(l.label(e), PX, room);
    if desc.is_empty() {
        highlighted(p, t, tx, cy, &label, Ink::new(PX, fg()).medium(), l.label_hits(n));
    } else {
        highlighted(p, t, tx, y + 8 + 9, &label, Ink::new(PX, fg()).medium(), l.label_hits(n));
        highlighted(p, t, tx, y + 8 + 18 + 1 + 8, &t.fit(desc, PX_SMALL, room), Ink::new(PX_SMALL, dim()), l.desc_hits(n));
    }
}

impl List {
    pub fn group_name(&self, g: u8) -> &str {
        self.get(self.groups[g as usize])
    }
}

#[cfg(test)]
mod tests;
