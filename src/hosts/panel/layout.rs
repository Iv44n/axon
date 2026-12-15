use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Fg,
    Dim,
    Faint,
    Err,
    Warn,
}

pub(super) fn tone(t: Tone) -> [f32; 3] {
    match t {
        Tone::Fg => fg(),
        Tone::Dim => dim(),
        Tone::Faint => faint(),
        Tone::Err => RED,
        Tone::Warn => palette::unit(palette::YELLOW),
    }
}

pub(super) enum Block {
    Field { f: Fld, x: i32, y: i32, w: i32 },
    Lines { x: i32, y: i32, px: f32, line: i32, tone: Tone, lines: Vec<String>, bold: usize },
    Code { x: i32, y: i32, w: i32, h: i32, lines: Vec<String>, first: usize },
    Area { x: i32, y: i32, w: i32, h: i32, export: bool },
}

impl Block {
    pub(super) fn bottom(&self) -> i32 {
        match self {
            Block::Field { y, .. } => y + FIELD_H,
            Block::Lines { y, line, lines, .. } => y + line * lines.len() as i32,
            Block::Code { y, h, .. } | Block::Area { y, h, .. } => y + h,
        }
    }
}

pub(super) struct Button {
    pub(super) b: Btn,
    pub(super) label: Cow<'static, str>,
    pub(super) primary: bool,
    pub(super) danger: bool,
    pub(super) off: bool,
    pub(super) rect: Rect,
}

impl Hosts {
    pub(super) fn x0(&self) -> i32 {
        if self.hairline_left { 1 } else { 0 }
    }

    pub(super) fn cw(&self) -> i32 {
        self.rect.2 - 1
    }

    pub(super) fn close_rect(&self) -> Rect {
        (self.x0() + self.cw() - 8 - SQ, 10, SQ, SQ)
    }

    pub(super) fn back_rect(&self) -> Rect {
        (self.x0() + 10, 10, SQ, SQ)
    }

    pub(super) fn buttons(&self, hosts: &[Host]) -> (Vec<Button>, i32) {
        let mk = |b, label: Cow<'static, str>, primary, danger, off| Button { b, label, primary, danger, off, rect: (0, 0, 0, 0) };
        let mut v: Vec<Button> = match self.view {
            View::List => vec![mk(Btn::More, tr(Str::HostsMore).into(), false, false, false), mk(Btn::Add, tr(Str::HostsAdd).into(), true, false, false)],
            View::Edit => {
                let mut v = Vec::new();
                if self.editing.is_some() {
                    v.push(mk(Btn::Delete, tr(Str::HostsDelete).into(), false, true, false));
                    v.push(mk(Btn::Duplicate, tr(Str::HostsDuplicate).into(), false, false, false));
                }
                v.push(mk(Btn::Cancel, tr(Str::HostsCancel).into(), false, false, false));
                v.push(mk(Btn::Save, tr(Str::HostsSave).into(), true, false, !self.check(hosts).errors.is_empty()));
                v
            }
            View::Import => {
                let n = self.fresh(hosts).count();
                let label: Cow<'static, str> = if n > 0 { tr(Str::HostsImportN).replace("{}", &n.to_string()).into() } else { tr(Str::HostsImport).into() };
                vec![mk(Btn::Cancel, tr(Str::HostsCancel).into(), false, false, false), mk(Btn::Import, label, true, false, n == 0)]
            }
            View::Export => vec![mk(Btn::Back, tr(Str::HostsBack).into(), false, false, false), mk(Btn::Copy, tr(Str::HostsCopy).into(), true, false, false)],
        };
        let (side, top, bottom) = if self.narrow { (12, 10, 12) } else { (18, 10, 14) };
        let avail = self.cw() - 2 * side;
        let widths: Vec<i32> = v.iter().map(|b| self.text.width(&b.label, PX) + 2 * BTN_PAD).collect();
        let mut rows: Vec<std::ops::Range<usize>> = Vec::new();
        if self.narrow {
            let mut i = 0;
            while i < v.len() {
                rows.push(i..(i + 2).min(v.len()));
                i += 2;
            }
        } else {
            let mut start = 0;
            let mut w = 0;
            for (i, &bw) in widths.iter().enumerate() {
                if i > start && w + BTN_GAP + bw > avail {
                    rows.push(start..i);
                    start = i;
                    w = 0;
                }
                w += if i > start { BTN_GAP } else { 0 } + bw;
            }
            rows.push(start..v.len());
        }
        let foot_h = 1 + top + rows.len() as i32 * BTN_H + (rows.len() as i32 - 1).max(0) * BTN_GAP + bottom;
        let foot_top = self.rect.3 - foot_h;
        let left = self.x0() + side;
        for (r, range) in rows.iter().enumerate() {
            let y = foot_top + 1 + top + r as i32 * (BTN_H + BTN_GAP);
            if self.narrow {
                let n = range.len() as i32;
                let bw = (avail - (n - 1) * BTN_GAP) / n;
                for (k, i) in range.clone().enumerate() {
                    v[i].rect = (left + k as i32 * (bw + BTN_GAP), y, bw, BTN_H);
                }
                continue;
            }
            let total: i32 = range.clone().map(|i| widths[i]).sum::<i32>() + (range.len() as i32 - 1) * BTN_GAP;
            let mut x = left + avail - total;
            for i in range.clone() {
                if v[i].danger && i == range.start {
                    v[i].rect = (left, y, widths[i], BTN_H);
                    continue;
                }
                v[i].rect = (x, y, widths[i], BTN_H);
                x += widths[i] + BTN_GAP;
            }
            if v[range.start].danger && range.len() > 1 {
                let rest: i32 = (range.start + 1..range.end).map(|i| widths[i]).sum::<i32>() + (range.len() as i32 - 2) * BTN_GAP;
                let mut x = left + avail - rest;
                for i in range.start + 1..range.end {
                    v[i].rect.0 = x;
                    x += widths[i] + BTN_GAP;
                }
            }
        }
        (v, foot_top)
    }

    pub(super) fn foot_top(&self, hosts: &[Host]) -> i32 {
        self.buttons(hosts).1
    }

    pub(super) fn search_rect(&self) -> Rect {
        (self.x0() + PAD + 2, SEARCH_Y, self.cw() - 2 * PAD - 4, SEARCH_H)
    }

    pub(super) fn list_bottom(&self, hosts: &[Host]) -> i32 {
        let ft = self.foot_top(hosts) - BODY_BOTTOM;
        if self.shown.is_empty() { ft } else { ft - TIP_H - 8 }
    }

    pub(super) fn row_rect(&self, i: usize) -> Rect {
        (self.x0() + PAD, LIST_Y + i as i32 * ROW_H - self.scroll, self.cw() - 2 * PAD, ROW_H)
    }

    pub(super) fn tool_rect(&self, i: usize, t: Tool) -> Rect {
        let (x, y, w, h) = self.row_rect(i);
        let right = x + w - 6;
        let cy = y + h / 2 - TOOL_H / 2;
        match t {
            Tool::Edit => (right - TOOL_W, cy, TOOL_W, TOOL_H),
            Tool::Window => (right - 2 * TOOL_W - 1, cy, TOOL_W, TOOL_H),
        }
    }

    pub(super) fn acts(&self, i: usize) -> bool {
        i == self.sel || matches!(self.hover, Hit::Row(r) | Hit::Tool(r, _) if r == i)
    }

    pub(super) fn wrap(&self, s: &str, px: f32, max: i32) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = String::new();
        for word in s.split(' ') {
            let try_line = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if self.text.width(&try_line, px) <= max || line.is_empty() && self.text.width(word, px) <= max {
                line = try_line;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            let mut piece = String::new();
            for c in word.chars() {
                piece.push(c);
                if self.text.width(&piece, px) > max && piece.chars().count() > 1 {
                    piece.pop();
                    out.push(std::mem::take(&mut piece));
                    piece.push(c);
                }
            }
            line = piece;
        }
        if !line.is_empty() || out.is_empty() {
            out.push(line);
        }
        out
    }

    pub(super) fn chop(s: &str, cols: usize) -> Vec<String> {
        let cols = cols.max(1);
        let chars: Vec<char> = s.chars().collect();
        if chars.is_empty() {
            return vec![String::new()];
        }
        chars.chunks(cols).map(|c| c.iter().collect()).collect()
    }

    pub(super) fn mono_w(&self) -> i32 {
        (self.mono.cell_w as i32).max(1)
    }

    pub(super) fn blocks(&self, hosts: &[Host]) -> (Vec<Block>, i32) {
        let x = self.x0() + PAD;
        let w = self.cw() - 2 * PAD;
        let mut v = Vec::new();
        let mut y = 0;
        let lines = |v: &mut Vec<Block>, y: &mut i32, (mt, mx, mb): (i32, i32, i32), px: f32, line: i32, tone: Tone, s: &str, bold: usize| {
            let ls = self.wrap(s, px, w - 2 * mx);
            let b = Block::Lines { x: x + mx, y: *y + mt, px, line, tone, lines: ls, bold };
            *y = b.bottom() + mb;
            v.push(b);
        };
        match self.view {
            View::List => {}
            View::Edit => {
                let fw = w - 2 * PAD;
                if self.editing.is_none() {
                    v.push(Block::Field { f: Fld::Paste, x: x + PAD, y, w: fw });
                    let (s, t) = match &self.note {
                        Note::Hint => (tr(Str::HostsPasteHint).to_string(), Tone::Faint),
                        Note::Read(r) => (tr(Str::HostsPasteRead).replace("{}", r), Tone::Faint),
                        Note::Bad => (tr(Str::HostsPasteBad).to_string(), Tone::Err),
                    };
                    y += FIELD_H - FIELD_PAD + LABEL_GAP;
                    lines(&mut v, &mut y, (2, 2 * PAD, 10 + FIELD_PAD), PX_SMALL, HINT_LINE, t, &s, 0);
                }
                for f in [Fld::Alias, Fld::Address] {
                    v.push(Block::Field { f, x: x + PAD, y, w: fw });
                    y += FIELD_H;
                }
                let col1 = w - PORT_W - 8;
                v.push(Block::Field { f: Fld::User, x: x + PAD, y, w: col1 - 2 * PAD });
                v.push(Block::Field { f: Fld::Port, x: x + col1 + 8 + PAD, y, w: PORT_W - 2 * PAD });
                y += FIELD_H;
                for f in [Fld::Key, Fld::Cmd] {
                    v.push(Block::Field { f, x: x + PAD, y, w: fw });
                    y += FIELD_H;
                }
                let form = self.form();
                let alias = form.alias.trim();
                let h = ssh::Form { hostname: if form.hostname.trim().is_empty() { "\u{2026}".into() } else { form.hostname.clone() }, ..form.clone() }.host();
                let mut second = h.target(&self.local);
                if !h.identity.is_empty() {
                    second.push_str(" \u{b7} ");
                    second.push_str(&h.identity);
                }
                if !h.cmd.is_empty() {
                    second.push_str(" \u{b7} ");
                    second.push_str(&h.cmd);
                }
                let cols = ((w - 2 * PAD - 2 - 24) / self.mono_w()) as usize;
                let mut ls = Self::chop(&format!("$ ssh {}", if alias.is_empty() { "alias" } else { alias }), cols);
                let first = ls.len();
                ls.extend(Self::chop(&second, cols));
                let ch = 2 + 20 + MONO_LINE * ls.len() as i32;
                v.push(Block::Code { x: x + PAD, y: y + 4, w: w - 2 * PAD, h: ch, lines: ls, first });
                y += 4 + ch + 8;
                let c = self.check(hosts);
                let errors = if self.touched { c.errors.as_slice() } else { &[] };
                for (p, t) in errors.iter().map(|p| (p, Tone::Err)).chain(c.warnings.iter().map(|p| (p, Tone::Warn))) {
                    lines(&mut v, &mut y, (2, PAD, 6), PX_HINT, MSG_LINE, t, &problem_text(p), 0);
                }
            }
            View::Import => {
                lines(&mut v, &mut y, (2, PAD, 10), PX_SMALL, HINT_LINE, Tone::Faint, tr(Str::HostsImportHint), 0);
                if let Some(e) = &self.import_err {
                    lines(&mut v, &mut y, (2, PAD, 6), PX_HINT, MSG_LINE, Tone::Err, &tr(Str::HostsImportFailed).replace("{}", e), 0);
                } else if self.import_text.trim().is_empty() {
                    lines(&mut v, &mut y, (2, PAD, 6), PX_HINT, MSG_LINE, Tone::Dim, tr(Str::HostsImportNone), 0);
                } else {
                    let n = self.import_text.lines().count().min(AREA_MAX) as i32;
                    let h = (20 + 2 + n * MONO_LINE).max(200);
                    v.push(Block::Area { x, y, w, h, export: false });
                    y += h;
                    let ok = self.found.iter().filter(|f| !f.bad).count();
                    let fresh = self.fresh(hosts).count();
                    let mut sum = count(self.found.len(), Str::HostsFoundOne, Str::HostsFoundMany);
                    sum.push_str(" \u{b7} ");
                    sum.push_str(&count(fresh, Str::HostsNewOne, Str::HostsNewMany));
                    if ok > fresh {
                        sum.push_str(" \u{b7} ");
                        sum.push_str(&count(ok - fresh, Str::HostsExistsOne, Str::HostsExistsMany));
                    }
                    lines(&mut v, &mut y, (10, PAD, 6), PX, 18, Tone::Fg, &sum, 0);
                    for i in &self.issues {
                        let head = tr(Str::HostsLine).replace("{}", &i.line.to_string());
                        let s = format!("{head} \u{b7} {}", issue_text(i));
                        let t = if i.level == Level::Error { Tone::Err } else { Tone::Warn };
                        lines(&mut v, &mut y, (2, PAD, 6), PX_HINT, MSG_LINE, t, &s, head.len());
                    }
                }
            }
            View::Export => {
                lines(&mut v, &mut y, (2, PAD, 10), PX_SMALL, HINT_LINE, Tone::Faint, &tr(Str::HostsExportHint).replace("{}", &self.export_path), 0);
                let n = self.export_text.lines().count().min(AREA_MAX) as i32;
                let h = (20 + 2 + n * MONO_LINE).max(300);
                v.push(Block::Area { x, y, w, h, export: true });
                y += h;
                lines(&mut v, &mut y, (2, PAD, 10), PX_SMALL, HINT_LINE, Tone::Faint, &count(hosts.len(), Str::HostsCountOne, Str::HostsCountMany), 0);
            }
        }
        (v, y)
    }

    pub(super) fn field_rect(&self, f: Fld, hosts: &[Host]) -> Option<Rect> {
        let (blocks, _) = self.blocks(hosts);
        let top = HEAD_H + BODY_TOP - self.scroll;
        blocks.iter().find_map(|b| match *b {
            Block::Field { f: g, x, y, w } if g == f => Some((x, top + y + FIELD_PAD + LABEL_H + LABEL_GAP, w, H_BOX)),
            _ => None,
        })
    }

    pub(super) fn max_scroll(&self, hosts: &[Host]) -> i32 {
        if self.view == View::List {
            let view = self.list_bottom(hosts) - LIST_Y;
            return (self.shown.len() as i32 * ROW_H - view).max(0);
        }
        let view = self.foot_top(hosts) - HEAD_H;
        (BODY_TOP + self.blocks(hosts).1 + BODY_BOTTOM - view).max(0)
    }

    pub(super) fn reveal_sel(&mut self, hosts: &[Host]) {
        let (top, h) = (self.sel as i32 * ROW_H, ROW_H);
        let view = self.list_bottom(hosts) - LIST_Y;
        if top < self.scroll {
            self.scroll = top;
        } else if top + h > self.scroll + view {
            self.scroll = top + h - view;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll(hosts));
    }

    pub(super) fn reveal_focus(&mut self, hosts: &[Host]) {
        let Focus::Field(f) = self.focus else { return };
        let Some((_, y, _, h)) = self.field_rect(f, hosts) else { return };
        let (top, bottom) = (HEAD_H, self.foot_top(hosts));
        let (y0, y1) = (y - FIELD_PAD - LABEL_H - LABEL_GAP, y + h + FIELD_PAD);
        if y0 < top {
            self.scroll -= top - y0;
        } else if y1 > bottom {
            self.scroll += y1 - bottom;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll(hosts));
    }

    pub fn hit(&self, x: f32, y: f32, hosts: &[Host]) -> Hit {
        let (lx, ly) = (x as i32 - self.rect.0, y as i32 - self.rect.1);
        if lx < 0 || ly < 0 || lx >= self.rect.2 || ly >= self.rect.3 {
            return Hit::Outside;
        }
        if point_in(lx, ly, self.close_rect()) {
            return Hit::Close;
        }
        if self.view != View::List && point_in(lx, ly, self.back_rect()) {
            return Hit::Back;
        }
        let (buttons, foot_top) = self.buttons(hosts);
        if ly >= foot_top {
            return buttons.iter().find(|b| point_in(lx, ly, b.rect)).map_or(Hit::Panel, |b| Hit::Btn(b.b));
        }
        if ly < HEAD_H {
            return Hit::Panel;
        }
        match self.view {
            View::List => {
                if point_in(lx, ly, self.search_rect()) {
                    return Hit::Search;
                }
                if ly < LIST_Y || ly >= self.list_bottom(hosts) {
                    return Hit::Panel;
                }
                for i in 0..self.shown.len() {
                    let r = self.row_rect(i);
                    if !point_in(lx, ly, r) {
                        continue;
                    }
                    for t in [Tool::Window, Tool::Edit] {
                        if self.acts(i) && point_in(lx, ly, self.tool_rect(i, t)) {
                            return Hit::Tool(i, t);
                        }
                    }
                    return Hit::Row(i);
                }
                Hit::Panel
            }
            View::Edit => FIELDS.into_iter().find(|&f| self.field_rect(f, hosts).is_some_and(|r| point_in(lx, ly, r))).map_or(Hit::Panel, Hit::Field),
            View::Import | View::Export => Hit::Panel,
        }
    }
}
