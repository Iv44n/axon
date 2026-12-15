use super::*;

pub(super) const CLOSE: i32 = 28;

pub(super) const TABS_Y: i32 = 48;

pub(super) const TABS_H: i32 = 34;

pub(super) const TAB_H: i32 = 28;

pub(super) const TAB_PAD: i32 = 16;

pub(super) const BODY_Y: i32 = 88;

pub(super) const BODY_TOP: i32 = 4;

pub(super) const BODY_BOTTOM: i32 = 8;

pub(super) const FOOT_H: i32 = 59;

pub(super) const BTN_H: i32 = 34;

pub(super) const EDGE: i32 = 18;

pub(super) const ROW_X: i32 = 8;

pub(super) const ROW_PAD: i32 = 10;

pub(super) const ROW_MIN: i32 = 40;

pub(super) const LABEL_W: i32 = 112;

pub(super) const LABEL_SLACK: i32 = 6;

pub(super) const COL_GAP: i32 = 10;

pub(super) const PX: f32 = 13.0;

pub(super) const PX_TITLE: f32 = 15.0;

pub(super) const PX_NOTE: f32 = 12.0;

pub(super) const PX_KBD: f32 = 10.5;

pub(super) const PX_CODE: f32 = 11.5;

pub(super) const NOTE_LINE: f32 = 20.4;

pub(super) const RADIO_H: i32 = 30;

pub(super) const RADIO_GAP: i32 = 6;

pub(super) const RADIO_LINE_GAP: i32 = 2;

pub(super) const RADIO_EXTRA: i32 = 8 + 14 + 8 + 8;

pub(super) const SWITCH: (i32, i32) = (38, 22);

pub(super) const ARROW: i32 = 30;

pub(super) const PICKER_GAP: i32 = 6;

pub(super) const VALUE_W: i32 = 58;

pub(super) const VALUE_GAP: i32 = 14;

pub(super) const VALUE_H: i32 = 26;

pub(super) const THUMB_R: i32 = 7;

pub(super) const CHIP_H: i32 = 34;

pub(super) const CHIP_GAP: i32 = 6;

pub(super) const CHIP_COLS: i32 = 2;

pub(super) const CHIPS_PAD: i32 = 10;

pub(super) const NOTE_MARGIN_TOP: i32 = 8;

pub(super) const NOTE_MARGIN_BOTTOM: i32 = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Close,
    Tab(Page),
    Slider(Row, f32),
    Value(Row),
    Arrow(i32),
    Toggle(Row),
    Choice(Row, usize),
    Chip(Chip),
    Row(Row),
    Defaults,
    Panel,
    Outside,
}

impl Hit {
    pub(super) fn row(self) -> Option<Row> {
        match self {
            Hit::Slider(r, _) | Hit::Value(r) | Hit::Toggle(r) | Hit::Choice(r, _) | Hit::Row(r) => Some(r),
            Hit::Arrow(_) => Some(Row::Family),
            Hit::Chip(_) => Some(Row::Chips),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mark {
    Text,
    Code,
    Key,
}

pub(super) struct Tok<'a> {
    pub(super) text: &'a str,
    pub(super) mark: Mark,
    pub(super) space: bool,
    pub(super) brk: bool,
}

pub(super) fn tokens(s: &str) -> Vec<Tok<'_>> {
    fn flush<'a>(s: &'a str, out: &mut Vec<Tok<'a>>, start: &mut Option<usize>, end: usize, (space, brk): (&mut bool, &mut bool)) {
        if let Some(a) = start.take() {
            out.push(Tok { text: &s[a..end], mark: Mark::Text, space: *space, brk: *brk });
            *space = false;
            *brk = false;
        }
    }
    let mut out = Vec::new();
    let (mut start, mut space, mut brk) = (None, false, false);
    let mut span: Option<(usize, Mark)> = None;
    for (i, c) in s.char_indices() {
        match (c, span) {
            ('`', None) | ('[', None) => {
                flush(s, &mut out, &mut start, i, (&mut space, &mut brk));
                span = Some((i + 1, if c == '`' { Mark::Code } else { Mark::Key }));
            }
            ('`', Some((a, Mark::Code))) | (']', Some((a, Mark::Key))) => {
                let mark = span.map_or(Mark::Text, |(_, k)| k);
                out.push(Tok { text: &s[a..i], mark, space, brk });
                (space, brk, span) = (false, false, None);
            }
            (_, Some(_)) => {}
            ('\n', None) => {
                flush(s, &mut out, &mut start, i, (&mut space, &mut brk));
                brk = true;
            }
            (' ', None) => {
                flush(s, &mut out, &mut start, i, (&mut space, &mut brk));
                space = true;
            }
            (_, None) => {
                start.get_or_insert(i);
            }
        }
    }
    flush(s, &mut out, &mut start, s.len(), (&mut space, &mut brk));
    out
}

pub(super) fn flow(s: &str, max_w: i32, width: &dyn Fn(&str, Mark) -> i32, mut put: impl FnMut(&str, Mark, i32, i32)) -> i32 {
    let space_w = width(" ", Mark::Text);
    let (mut x, mut line) = (0, 0);
    for t in tokens(s) {
        let w = width(t.text, t.mark);
        if t.brk {
            line += 1;
            x = 0;
        } else if x > 0 {
            let gap = if t.space { space_w } else { 0 };
            if x + gap + w > max_w {
                line += 1;
                x = 0;
            } else {
                x += gap;
            }
        }
        put(t.text, t.mark, x, line);
        x += w;
    }
    line + 1
}

pub(super) struct Lay {
    pub(super) n: usize,
    pub(super) top: [i32; MAX_ROWS],
    pub(super) h: [i32; MAX_ROWS],
    pub(super) note: Option<(i32, i32)>,
    pub(super) end: i32,
}

impl Settings {
    pub(super) fn x0(&self) -> i32 {
        if self.hairline_left { 1 } else { 0 }
    }

    pub(super) fn cw(&self) -> i32 {
        self.rect.2 - 1
    }

    pub(super) fn ctrl_x(&self) -> i32 {
        self.x0() + ROW_X + ROW_PAD + LABEL_W + COL_GAP
    }

    pub(super) fn ctrl_w(&self) -> i32 {
        (self.cw() - 2 * ROW_X - 2 * ROW_PAD - LABEL_W - COL_GAP).max(60)
    }

    pub(super) fn foot_top(&self) -> i32 {
        (self.rect.3 - FOOT_H).max(BODY_Y)
    }

    pub(super) fn viewport_h(&self) -> i32 {
        self.foot_top() - BODY_Y
    }

    pub(super) fn inert(&self, row: Row) -> bool {
        match row {
            Row::Clock | Row::Chips => !self.draft.input.inline,
            Row::Side | Row::SideW => self.draft.windows.tabs == TabsPos::Top,
            _ => false,
        }
    }

    pub(super) fn radio_at(&self, row: Row, n: usize) -> (i32, i32, i32) {
        let (labels, count) = options(row);
        let (mut x, mut line) = (0, 0);
        let mut at = (0, 0);
        for (i, label) in labels[..count].iter().enumerate() {
            let w = self.width(label, PX) + RADIO_EXTRA;
            if x > 0 && x + w > self.ctrl_w() {
                x = 0;
                line += 1;
            }
            if i == n {
                at = (x, line);
            }
            x += w + RADIO_GAP;
        }
        (at.0, at.1, line + 1)
    }

    pub(super) fn radio_w(&self, row: Row, n: usize) -> i32 {
        self.width(options(row).0[n], PX) + RADIO_EXTRA
    }

    pub(super) fn chips_h() -> i32 {
        let lines = (Chip::COUNT as i32 + CHIP_COLS - 1) / CHIP_COLS;
        lines * CHIP_H + (lines - 1) * CHIP_GAP
    }

    pub(super) fn label_lines<'a>(&self, s: &'a str) -> ([&'a str; 3], usize) {
        let mut out = [""; 3];
        let (mut n, mut start, mut end) = (0, 0, 0);
        for (i, c) in s.char_indices().chain([(s.len(), ' ')]) {
            if c != ' ' {
                continue;
            }
            if end > start && self.width(&s[start..i], PX) > LABEL_W + LABEL_SLACK && n < 2 {
                out[n] = &s[start..end];
                (n, start) = (n + 1, end + 1);
            }
            end = i;
        }
        out[n] = &s[start..];
        (out, n + 1)
    }

    pub(super) fn label_h(lines: usize) -> i32 {
        if lines <= 1 { 0 } else { (lines as f32 * 18.2).round() as i32 + 8 }
    }

    pub(super) fn row_h(&self, row: Row) -> i32 {
        let own = match row.kind() {
            Kind::Radios => {
                let lines = self.radio_at(row, 0).2;
                (lines * RADIO_H + (lines - 1) * RADIO_LINE_GAP + 8).max(ROW_MIN)
            }
            Kind::Chips => 2 * CHIPS_PAD + Settings::chips_h(),
            _ => ROW_MIN,
        };
        own.max(Settings::label_h(self.label_lines(row.label()).1))
    }

    pub(super) fn note_w(&self) -> i32 {
        self.cw() - 2 * (ROW_X + ROW_PAD) - 24
    }

    pub(super) fn mark_width(&self, s: &str, mark: Mark) -> i32 {
        match mark {
            Mark::Text => self.width(s, PX_NOTE),
            Mark::Code => self.width(s, PX_CODE) + 10,
            Mark::Key if s == "←" || s == "→" => 10 + 12,
            Mark::Key => self.width(s, PX_KBD) + 12,
        }
    }

    pub(super) fn note_lines(&self, note: Str) -> i32 {
        flow(tr(note), self.note_w(), &|s, mark| self.mark_width(s, mark), |_, _, _, _| {})
    }

    pub(super) fn lay(&self, page: Page) -> Lay {
        let mut l = Lay { n: rows(page).len(), top: [0; MAX_ROWS], h: [0; MAX_ROWS], note: None, end: 0 };
        let mut y = 0;
        for (i, &row) in rows(page).iter().enumerate() {
            (l.top[i], l.h[i]) = (y, self.row_h(row));
            y += l.h[i];
        }
        if let Some(note) = page.note() {
            let h = 20 + (self.note_lines(note) as f32 * NOTE_LINE).round() as i32;
            l.note = Some((y + NOTE_MARGIN_TOP, h));
            y += NOTE_MARGIN_TOP + h + NOTE_MARGIN_BOTTOM;
        }
        l.end = y;
        l
    }

    pub(super) fn max_scroll(&self) -> i32 {
        (BODY_TOP + self.lay(self.page).end + BODY_BOTTOM - self.viewport_h()).max(0)
    }

    pub(super) fn body_y(&self, cy: i32) -> i32 {
        BODY_Y + BODY_TOP + cy - self.scroll
    }

    pub(super) fn close_rect(&self) -> Rect {
        (self.x0() + self.cw() - 8 - CLOSE, 10, CLOSE, CLOSE)
    }

    pub(super) fn tab_w(&self, page: Page) -> i32 {
        self.width(page.label(), PX) + 2 * TAB_PAD
    }

    pub(super) fn tabs_w(&self) -> i32 {
        Page::ALL.iter().map(|&p| self.tab_w(p)).sum::<i32>() + 6
    }

    pub(super) fn tab_rect(&self, page: Page) -> Rect {
        let before: i32 = Page::ALL[..page.index()].iter().map(|&p| self.tab_w(p)).sum();
        (self.x0() + EDGE + 3 + before, TABS_Y + 3, self.tab_w(page), TAB_H)
    }

    pub(super) fn button_rect(&self) -> Rect {
        (self.x0() + EDGE, self.foot_top() + 1 + 10, self.width(tr(Str::Reset), PX) + 32, BTN_H)
    }

    pub(super) fn slot_rect(&self, i: usize) -> Rect {
        let (col, line) = (i as i32 % CHIP_COLS, i as i32 / CHIP_COLS);
        let w = (self.ctrl_w() - (CHIP_COLS - 1) * CHIP_GAP) / CHIP_COLS;
        let top = self.lay(Page::Input).top[Row::Chips.index()] + CHIPS_PAD;
        (self.ctrl_x() + col * (w + CHIP_GAP), top + line * (CHIP_H + CHIP_GAP), w, CHIP_H)
    }

    pub(super) fn track(&self) -> (i32, i32) {
        (self.ctrl_x(), (self.ctrl_w() - VALUE_W - VALUE_GAP).max(3 * THUMB_R))
    }

    pub(super) fn value_rect(&self, cy: i32) -> Rect {
        let (tx, tw) = self.track();
        (tx + tw + VALUE_GAP, cy - VALUE_H / 2, VALUE_W, VALUE_H)
    }

    pub(super) fn along(&self, lx: f32) -> f32 {
        let (tx, tw) = self.track();
        ((lx - tx as f32 - THUMB_R as f32) / (tw - 2 * THUMB_R) as f32).clamp(0.0, 1.0)
    }

    pub fn hit(&self, x: f32, y: f32) -> Hit {
        let (bx, by, bw, bh) = self.rect;
        let (lx, ly) = (x.floor() as i32 - bx, y.floor() as i32 - by);
        if lx < 0 || ly < 0 || lx >= bw || ly >= bh {
            return Hit::Outside;
        }
        if point_in(lx, ly, self.close_rect()) {
            return Hit::Close;
        }
        if let Some(page) = Page::ALL.into_iter().find(|&p| point_in(lx, ly, self.tab_rect(p))) {
            return Hit::Tab(page);
        }
        if point_in(lx, ly, self.button_rect()) {
            return Hit::Defaults;
        }
        if ly < BODY_Y || ly >= self.foot_top() {
            return Hit::Panel;
        }
        let cy = ly - BODY_Y - BODY_TOP + self.scroll;
        let lay = self.lay(self.page);
        for (i, &row) in rows(self.page).iter().enumerate() {
            if cy < lay.top[i] || cy >= lay.top[i] + lay.h[i] {
                continue;
            }
            if self.inert(row) || lx < self.x0() + ROW_X || lx >= self.x0() + self.cw() - ROW_X {
                return Hit::Panel;
            }
            return self.hit_row(row, lx, cy, (lay.top[i], lay.h[i]));
        }
        Hit::Panel
    }

    pub(super) fn hit_row(&self, row: Row, lx: i32, cy: i32, (top, h): (i32, i32)) -> Hit {
        let mid = top + h / 2;
        let (cx, cw) = (self.ctrl_x(), self.ctrl_w());
        match row.kind() {
            Kind::Picker => {
                if (cy - mid).abs() < ARROW / 2 {
                    if (cx..cx + ARROW).contains(&lx) {
                        return Hit::Arrow(-1);
                    }
                    if (cx + cw - ARROW..cx + cw).contains(&lx) {
                        return Hit::Arrow(1);
                    }
                }
            }
            Kind::Switch => {
                if point_in(lx, cy, (cx, mid - SWITCH.1 / 2, SWITCH.0, SWITCH.1)) {
                    return Hit::Toggle(row);
                }
            }
            Kind::Slider => {
                let (tx, tw) = self.track();
                if (cy - mid).abs() < 10 && (tx - 4..tx + tw + 4).contains(&lx) {
                    return Hit::Slider(row, self.along(lx as f32));
                }
                if point_in(lx, cy, self.value_rect(mid)) {
                    return Hit::Value(row);
                }
            }
            Kind::Radios => {
                let count = options(row).1;
                let lines = self.radio_at(row, 0).2;
                let block = lines * RADIO_H + (lines - 1) * RADIO_LINE_GAP;
                let y0 = top + (h - block) / 2;
                for n in 0..count {
                    let (x, line, _) = self.radio_at(row, n);
                    if point_in(lx, cy, (cx + x, y0 + line * (RADIO_H + RADIO_LINE_GAP), self.radio_w(row, n), RADIO_H)) {
                        return Hit::Choice(row, n);
                    }
                }
            }
            Kind::Chips => {
                let slots = self.slots();
                if let Some(i) = (0..Chip::COUNT).find(|&i| point_in(lx, cy, self.slot_rect(i))) {
                    return Hit::Chip(slots[i]);
                }
            }
        }
        Hit::Row(row)
    }

    pub(super) fn content_at(&self, x: f32, y: f32) -> (i32, i32) {
        (x.floor() as i32 - self.rect.0, y.floor() as i32 - self.rect.1 - BODY_Y - BODY_TOP + self.scroll)
    }
}
