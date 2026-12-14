use crate::{
    render::icons::{self, Icon},
    term::input::sym,
    base::geom::Rect,
    ui::overlay::{Ink, PX, PX_INPUT, Text, accent, dim, faint, fg, ring},
    render::paint::{Paint, WHITE},
    platform::Key,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Ignored,
    Same,
    Moved,
    Changed,
    Paste,
    Copy(String),
    Cut(String),
}

#[derive(Clone, Debug, Default)]
pub struct Field {
    text: String,
    caret: usize,
    anchor: usize,
    max: usize,
    placeholder: std::borrow::Cow<'static, str>,
    accept: Option<fn(char) -> bool>,
    dragging: bool,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Field {
    pub fn new(max: usize, placeholder: &'static str) -> Field {
        Field { max, placeholder: placeholder.into(), ..Field::default() }
    }

    pub fn with_placeholder(mut self, s: String) -> Field {
        self.placeholder = s.into();
        self
    }

    #[cfg(test)]
    pub fn only(mut self, accept: fn(char) -> bool) -> Field {
        self.accept = Some(accept);
        self
    }

    #[cfg(test)]
    pub fn number(self) -> Field {
        self.only(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
    }

    #[cfg(test)]
    pub fn with_text(mut self, s: &str) -> Field {
        self.set(s);
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    pub fn set(&mut self, s: &str) {
        self.text.clear();
        self.caret = 0;
        self.anchor = 0;
        self.insert(s);
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte(&self, ci: usize) -> usize {
        self.text.char_indices().nth(ci).map_or(self.text.len(), |(b, _)| b)
    }

    pub fn before(&self, ci: usize) -> &str {
        &self.text[..self.byte(ci)]
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.caret != self.anchor).then(|| (self.caret.min(self.anchor), self.caret.max(self.anchor)))
    }

    pub fn selected(&self) -> &str {
        match self.selection() {
            Some((a, b)) => &self.text[self.byte(a)..self.byte(b)],
            None => "",
        }
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.len());
    }

    pub fn select_word(&mut self) {
        let cs: Vec<char> = self.text.chars().collect();
        let at = self.caret.min(cs.len());
        let kind = |i: usize| cs.get(i).map(|&c| is_word(c));
        let want = kind(at).or_else(|| at.checked_sub(1).and_then(kind));
        let Some(want) = want else { return };
        let (mut a, mut b) = (at, at);
        while a > 0 && kind(a - 1) == Some(want) {
            a -= 1;
        }
        while b < cs.len() && kind(b) == Some(want) {
            b += 1;
        }
        (self.anchor, self.caret) = (a, b);
    }

    fn go(&mut self, to: usize, extend: bool) -> Edit {
        let before = (self.caret, self.anchor);
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
        if (self.caret, self.anchor) == before { Edit::Same } else { Edit::Moved }
    }

    fn word_left(&self, from: usize) -> usize {
        let cs: Vec<char> = self.text.chars().collect();
        let mut i = from.min(cs.len());
        while i > 0 && !is_word(cs[i - 1]) {
            i -= 1;
        }
        while i > 0 && is_word(cs[i - 1]) {
            i -= 1;
        }
        i
    }

    fn word_right(&self, from: usize) -> usize {
        let cs: Vec<char> = self.text.chars().collect();
        let mut i = from.min(cs.len());
        while i < cs.len() && !is_word(cs[i]) {
            i += 1;
        }
        while i < cs.len() && is_word(cs[i]) {
            i += 1;
        }
        i
    }

    fn cut(&mut self, a: usize, b: usize) {
        let (ba, bb) = (self.byte(a), self.byte(b));
        self.text.replace_range(ba..bb, "");
        self.caret = a;
        self.anchor = a;
    }

    fn delete_selection(&mut self) -> bool {
        match self.selection() {
            Some((a, b)) => {
                self.cut(a, b);
                true
            }
            None => false,
        }
    }

    pub fn insert(&mut self, s: &str) -> bool {
        let before = self.text.clone();
        let mut clean = String::with_capacity(s.len());
        let mut last_break = false;
        for c in s.chars() {
            let brk = c == '\n' || c == '\r';
            if brk {
                if !last_break {
                    clean.push(' ');
                }
            } else if !c.is_control() && self.accept.is_none_or(|ok| ok(c)) {
                clean.push(c);
            }
            last_break = brk;
        }
        self.delete_selection();
        let room = if self.max == 0 { usize::MAX } else { self.max.saturating_sub(self.len()) };
        let take: String = clean.chars().take(room).collect();
        let at = self.byte(self.caret);
        self.text.insert_str(at, &take);
        self.caret += take.chars().count();
        self.anchor = self.caret;
        self.text != before
    }

    pub fn key(&mut self, k: &Key) -> Edit {
        let (ctrl, alt, shift) = (k.mods.ctrl, k.mods.alt, k.mods.shift);
        let n = self.len();
        let letter = char::from_u32(k.sym).map(|c| c.to_ascii_lowercase());
        match k.sym {
            sym::LEFT | sym::KP_LEFT if !alt => {
                if let (Some((a, _)), false, false) = (self.selection(), shift, ctrl) {
                    return self.go(a, false);
                }
                self.go(if ctrl { self.word_left(self.caret) } else { self.caret.saturating_sub(1) }, shift)
            }
            sym::RIGHT | sym::KP_RIGHT if !alt => {
                if let (Some((_, b)), false, false) = (self.selection(), shift, ctrl) {
                    return self.go(b, false);
                }
                self.go(if ctrl { self.word_right(self.caret) } else { (self.caret + 1).min(n) }, shift)
            }
            sym::HOME | sym::KP_HOME => self.go(0, shift),
            sym::END | sym::KP_END => self.go(n, shift),
            sym::BACKSPACE if !alt => {
                if self.delete_selection() {
                    return Edit::Changed;
                }
                let from = if ctrl { self.word_left(self.caret) } else { self.caret.saturating_sub(1) };
                if from == self.caret {
                    return Edit::Same;
                }
                self.cut(from, self.caret);
                Edit::Changed
            }
            sym::DELETE | sym::KP_DELETE if !alt => {
                if self.delete_selection() {
                    return Edit::Changed;
                }
                let to = if ctrl { self.word_right(self.caret) } else { (self.caret + 1).min(n) };
                if to == self.caret {
                    return Edit::Same;
                }
                self.cut(self.caret, to);
                Edit::Changed
            }
            sym::INSERT if shift && !ctrl => Edit::Paste,
            _ if ctrl && !alt => match letter {
                Some('a') => {
                    let before = (self.caret, self.anchor);
                    self.select_all();
                    if (self.caret, self.anchor) == before { Edit::Same } else { Edit::Moved }
                }
                Some('v') => Edit::Paste,
                Some('c') if self.selection().is_some() => Edit::Copy(self.selected().to_string()),
                Some('x') if self.selection().is_some() => {
                    let text = self.selected().to_string();
                    self.delete_selection();
                    Edit::Cut(text)
                }
                Some('c' | 'x') => Edit::Same,
                _ => Edit::Ignored,
            },
            _ if !ctrl && !alt && !k.text.is_empty() && !k.text.chars().any(char::is_control) => {
                if self.insert(&k.text) { Edit::Changed } else { Edit::Same }
            }
            _ => Edit::Ignored,
        }
    }

    pub fn index_at(&self, x: i32, width: &dyn Fn(&str) -> i32) -> usize {
        let mut acc = 0;
        for (i, c) in self.text.chars().enumerate() {
            let next = acc + width(c.encode_utf8(&mut [0; 4]));
            if x < (acc + next + 1) / 2 {
                return i;
            }
            acc = next;
        }
        self.len()
    }

    pub fn press(&mut self, x: i32, width: &dyn Fn(&str) -> i32, clicks: u8, extend: bool) {
        let at = self.index_at(x, width);
        self.dragging = true;
        match clicks {
            0 | 1 => {
                self.go(at, extend);
            }
            2 => {
                self.go(at, false);
                self.select_word();
            }
            _ => self.select_all(),
        }
    }

    pub fn drag(&mut self, x: i32, width: &dyn Fn(&str) -> i32) -> bool {
        if !self.dragging {
            return false;
        }
        let at = self.index_at(x, width);
        self.go(at, true) == Edit::Moved
    }

    pub fn release(&mut self) {
        self.dragging = false;
    }

    pub fn dragging(&self) -> bool {
        self.dragging
    }

    pub fn view(&self, inner: i32, width: &dyn Fn(&str) -> i32) -> View {
        let at = |ci: usize| width(self.before(ci));
        let caret = at(self.caret);
        let scroll = (caret + 2 - inner).max(0);
        View { scroll, caret: caret - scroll, sel: self.selection().map(|(a, b)| (at(a) - scroll, at(b) - scroll)) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub scroll: i32,
    pub caret: i32,
    pub sel: Option<(i32, i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Box,
    Search,
    Find,
    Row,
}

pub const H_BOX: i32 = 36;
pub const H_SEARCH: i32 = 30;
pub const H_ROW: i32 = 49;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub tx: i32,
    pub inner: i32,
    pub px: f32,
    pub cy: i32,
}

pub fn place((x, y, w, h): Rect, look: Look) -> Place {
    match look {
        Look::Box => Place { tx: x + 1 + 12, inner: w - 2 - 24, px: PX, cy: y + h / 2 },
        Look::Search | Look::Find => Place { tx: x + 1 + 10 + 14 + 8, inner: w - 2 - 10 - 14 - 8 - 10, px: PX, cy: y + h / 2 },
        Look::Row => Place { tx: x + 16 + 16 + 10, inner: w - 16 - 16 - 10 - 16, px: PX_INPUT, cy: y + (h - 1) / 2 },
    }
}

impl Field {
    pub fn press_at(&mut self, x: f32, r: Rect, look: Look, t: &Text, clicks: u8, extend: bool) {
        let pl = place(r, look);
        let width = |s: &str| t.width(s, pl.px);
        let shift = self.view(pl.inner, &width).scroll;
        self.press(x as i32 - pl.tx + shift, &width, clicks, extend);
    }

    pub fn drag_at(&mut self, x: f32, r: Rect, look: Look, t: &Text) -> bool {
        let pl = place(r, look);
        let width = |s: &str| t.width(s, pl.px);
        let shift = self.view(pl.inner, &width).scroll;
        self.drag(x as i32 - pl.tx + shift, &width)
    }
}

pub fn paint(p: &mut Paint, t: &Text, f: &Field, r: Rect, look: Look, focused: bool) {
    let (x, y, w, h) = r;
    let pl = place(r, look);
    let line = 0.07;
    match look {
        Look::Box => {
            p.rrect((x, y, w, h), 9.0, [0.0; 3], 0.35);
            if focused {
                ring(p, r, 9.0, 3.0, accent(), 0.16);
                p.outline((x, y, w, h), 9.0, accent(), 0.60);
            } else {
                p.outline((x, y, w, h), 9.0, WHITE, line);
            }
        }
        Look::Search | Look::Find => {
            p.rrect((x, y, w, h), 9.0, [0.0; 3], 0.30);
            let (c, a) = match (look, focused) {
                (Look::Search, true) => (accent(), 0.60),
                (Look::Find, true) => (WHITE, 0.25),
                _ => (WHITE, line),
            };
            p.outline((x, y, w, h), 9.0, c, a);
            icons::paint(p, Icon::Search, ((x + 1 + 10) as f32 + 7.0, pl.cy as f32), 14.0, 1.6, if focused { fg() } else { dim() }, 1.0);
        }
        Look::Row => {
            icons::paint(p, Icon::Search, ((x + 16) as f32 + 8.0, pl.cy as f32), 16.0, 1.6, dim(), 1.0);
            p.shape((x, y + h - 1, x + w, y + h), WHITE, line, &|_, _| 1.0);
        }
    }
    let width = |s: &str| t.width(s, pl.px);
    let v = f.view(pl.inner, &width);
    let (x0, x1) = (pl.tx, pl.tx + pl.inner);
    let ch = (pl.px * 1.25).round() as i32;
    if let Some((a, b)) = v.sel.filter(|_| focused) {
        let (a, b) = (a.max(0), b.min(pl.inner));
        if b > a {
            p.rrect((pl.tx + a, pl.cy - ch / 2, b - a, ch), 2.0, accent(), 0.30);
        }
    }
    if f.is_empty() {
        t.draw(p, pl.tx, pl.cy, f.placeholder(), Ink::new(pl.px, faint()).clip(x0, x1));
    } else {
        t.draw(p, pl.tx - v.scroll, pl.cy, f.text(), Ink::new(pl.px, fg()).clip(x0, x1));
    }
    if focused {
        let cx = pl.tx + v.caret;
        p.shape((cx, pl.cy - ch / 2, cx + 1, pl.cy - ch / 2 + ch), fg(), 1.0, &|_, _| 1.0);
    }
}

#[cfg(test)]
mod tests;
