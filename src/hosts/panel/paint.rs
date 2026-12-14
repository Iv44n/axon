use super::*;

pub(super) trait WithText {
    fn with_text_of(self, s: &str) -> Self;
}

impl WithText for Field {
    fn with_text_of(mut self, s: &str) -> Field {
        self.set(s);
        self
    }
}

impl Hosts {
    pub fn draw(&self, fb: &mut [u32], w: usize, h: usize, (ox, oy): (usize, usize), hosts: &[Host]) {
        let (_, _, bw, bh) = self.rect;
        if fb.len() < w * h || bw <= 0 || bh <= 0 {
            return;
        }
        let fade = self.fade.value();
        let (px0, py0) = (ox as i32 + self.rect.0, oy as i32 + self.rect.1);
        let x0 = self.x0();
        let (buttons, foot_top) = self.buttons(hosts);

        {
            let mut p = Paint { fb: &mut *fb, w, h, ox: px0, oy: py0, fade };
            let hx = if self.hairline_left { 0 } else { bw - 1 };
            p.shape((hx, 0, hx + 1, bh), WHITE, 0.07, &|_, _| 1.0);
            let mut tx = x0 + 10;
            if self.view != View::List {
                self.square(&mut p, self.back_rect(), Icon::Back, self.hover == Hit::Back);
                tx += SQ + 2;
            }
            let title: Cow<str> = match self.view {
                View::List => tr(Str::HostsTitle).into(),
                View::Edit if self.editing.is_none() => tr(Str::HostsNew).into(),
                View::Edit => {
                    let a = self.form[Fld::Alias as usize].text().trim();
                    if a.is_empty() { tr(Str::HostsServer).into() } else { a.to_string().into() }
                }
                View::Import => tr(Str::HostsImportTitle).into(),
                View::Export => tr(Str::HostsExportTitle).into(),
            };
            let room = self.close_rect().0 - 12 - tx;
            let title = self.text.fit(&title, PX_TITLE, room);
            self.text.draw(&mut p, tx, 10 + SQ / 2, &title, Ink::new(PX_TITLE, fg()).bold());
            self.square(&mut p, self.close_rect(), Icon::Cross, self.hover == Hit::Close);
        }

        let (r0, r1) = ((py0 + HEAD_H).max(0) as usize, ((py0 + foot_top).max(0) as usize).min(h));
        if r0 < r1 {
            match self.view {
                View::List => {
                    {
                        let mut p = Paint { fb: &mut fb[r0 * w..r1 * w], w, h: r1 - r0, ox: px0, oy: py0 - r0 as i32, fade };
                        let on = self.focused && self.focus == Focus::Search;
                        field::paint(&mut p, &self.text, &self.query, self.search_rect(), Look::Find, on);
                        if !self.shown.is_empty() {
                            self.draw_tip(&mut p, self.list_bottom(hosts) + 8 + TIP_H / 2);
                        } else {
                            self.draw_empty(&mut p, hosts);
                        }
                    }
                    let (l0, l1) = ((py0 + LIST_Y).max(0) as usize, ((py0 + self.list_bottom(hosts)).max(0) as usize).min(h));
                    if l0 < l1 {
                        let mut p = Paint { fb: &mut fb[l0 * w..l1 * w], w, h: l1 - l0, ox: px0, oy: py0 - l0 as i32, fade };
                        self.draw_rows(&mut p, hosts);
                    }
                }
                _ => {
                    let mut p = Paint { fb: &mut fb[r0 * w..r1 * w], w, h: r1 - r0, ox: px0, oy: py0 - r0 as i32, fade };
                    self.draw_blocks(&mut p, hosts, (HEAD_H, foot_top));
                }
            }
        }

        let mut p = Paint { fb: &mut *fb, w, h, ox: px0, oy: py0, fade };
        p.shape((x0, foot_top, x0 + self.cw(), foot_top + 1), WHITE, 0.07, &|_, _| 1.0);
        for b in &buttons {
            self.draw_button(&mut p, b);
        }
    }

    pub(super) fn square(&self, p: &mut Paint, (x, y, w, h): Rect, icon: Icon, lit: bool) {
        if lit {
            p.rrect((x, y, w, h), 8.0, WHITE, 0.07);
        }
        icons::paint(p, icon, (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0), 16.0, 1.5, if lit { fg() } else { dim() }, 1.0);
    }

    pub(super) fn draw_button(&self, p: &mut Paint, b: &Button) {
        let (x, y, w, h) = b.rect;
        let lit = self.hover == Hit::Btn(b.b) && !b.off;
        let keep = p.fade;
        if b.off {
            p.fade *= 0.4;
        }
        let ink = if b.primary {
            p.rrect((x, y, w, h), 9.0, [if lit { 1.0 } else { 0.957 }; 3], 1.0);
            [0.067, 0.067, 0.075]
        } else if b.danger {
            if lit {
                p.rrect((x, y, w, h), 9.0, palette::unit(palette::RED), 0.14);
            } else {
                p.rrect((x, y, w, h), 9.0, WHITE, 0.07);
            }
            RED
        } else {
            p.rrect((x, y, w, h), 9.0, WHITE, if lit { 0.12 } else { 0.07 });
            fg()
        };
        let label = self.text.fit(&b.label, PX, w - 8);
        self.text.draw(p, x + (w - self.text.width(&label, PX)) / 2, y + h / 2, &label, Ink::new(PX, ink).medium());
        p.fade = keep;
        if self.focused && self.ring && self.focus == Focus::Btn(b.b) {
            p.outline((x - 2, y - 2, w + 4, h + 4), 11.0, accent(), 0.7);
            p.outline((x - 3, y - 3, w + 6, h + 6), 12.0, accent(), 0.7);
        }
    }

    pub(super) fn draw_tip(&self, p: &mut Paint, cy: i32) {
        let ink = Ink::new(PX_SMALL, faint());
        let mut x = self.x0() + PAD + 8;
        let text = |p: &mut Paint, x: &mut i32, s: &str| {
            self.text.draw(p, *x, cy, s, ink);
            *x += self.text.width(s, PX_SMALL);
        };
        let key = |p: &mut Paint, x: &mut i32, c: Cap| {
            *x += kbd(p, &self.text, *x, cy, c, 1.0) + 2;
        };
        key(p, &mut x, Cap::Icon(Icon::Up));
        key(p, &mut x, Cap::Icon(Icon::Down));
        text(p, &mut x, &format!(" {} \u{b7} ", tr(Str::HostsChoose)));
        key(p, &mut x, Cap::Icon(Icon::Enter));
        text(p, &mut x, &format!(" {} \u{b7} ", tr(Str::HostsConnect)));
        key(p, &mut x, Cap::Text("Ctrl"));
        key(p, &mut x, Cap::Icon(Icon::Enter));
        text(p, &mut x, &format!(" {}", tr(Str::HostsNewWindow)));
    }

    pub(super) fn draw_empty(&self, p: &mut Paint, hosts: &[Host]) {
        let x = self.x0() + PAD + 8;
        let max = self.cw() - 2 * PAD - 16;
        let mut lines = Vec::new();
        if hosts.is_empty() {
            lines.extend(self.wrap(tr(Str::HostsEmpty), PX, max));
            lines.extend(self.wrap(tr(Str::HostsEmptyHint), PX, max));
        } else {
            lines.extend(self.wrap(&tr(Str::HostsNoMatch).replace("{}", self.query.text()), PX, max));
        }
        for (i, l) in lines.iter().enumerate() {
            self.text.draw(p, x, LIST_Y + 16 + 9 + i as i32 * 18, l, Ink::new(PX, faint()));
        }
    }

    pub(super) fn draw_rows(&self, p: &mut Paint, hosts: &[Host]) {
        let now = ssh::now();
        let green = palette::unit(palette::GREEN);
        for (i, &hi) in self.shown.iter().enumerate() {
            let (x, y, w, h) = self.row_rect(i);
            if y + h < LIST_Y || y > self.list_bottom(hosts) {
                continue;
            }
            let Some(host) = hosts.get(hi) else { continue };
            let over = matches!(self.hover, Hit::Row(r) | Hit::Tool(r, _) if r == i);
            if i == self.sel {
                p.rrect((x, y, w, h), 8.0, WHITE, 0.08);
            } else if over {
                p.rrect((x, y, w, h), 8.0, WHITE, 0.05);
            }
            let cy = y + h / 2;
            let (dx, dy) = (x as f32 + 10.0 + 3.5, cy as f32);
            let live = self.is_live(hi);
            if live {
                p.disc(dx, dy, 8.0, green, 0.10);
                p.disc(dx, dy, 6.0, green, 0.18);
                p.disc(dx, dy, 3.5, green, 1.0);
            } else {
                p.ring(dx, dy, 2.75, 1.5, faint(), 1.0);
            }
            let acts = self.acts(i);
            let meta = if live { tr(Str::HostsLive).to_string() } else { ago(host.last, now) };
            let meta_w = self.text.width(&meta, PX_SMALL);
            let tx = x + 10 + 7 + 10;
            let right = x + w - 8 - meta_w - 10 - if acts { 56 } else { 0 };
            let alias = self.text.fit(&host.alias, PX, right - tx);
            self.text.draw(p, tx, y + 7 + 9, &alias, Ink::new(PX, fg()).medium());
            let target = host.target(&self.local);
            let target = self.text.fit(&target, PX_SMALL, right - tx);
            self.text.draw(p, tx, y + 7 + 18 + 1 + 8, &target, Ink::new(PX_SMALL, dim()));
            if acts {
                for t in [Tool::Window, Tool::Edit] {
                    let (bx, by, bw2, bh2) = self.tool_rect(i, t);
                    let lit = self.hover == Hit::Tool(i, t);
                    if lit {
                        p.rrect((bx, by, bw2, bh2), 6.0, WHITE, 0.10);
                    }
                    let icon = if t == Tool::Window { Icon::Open } else { Icon::Pencil };
                    icons::paint(p, icon, (bx as f32 + bw2 as f32 / 2.0, by as f32 + bh2 as f32 / 2.0), 13.0, 1.5, if lit { fg() } else { dim() }, 1.0);
                }
            } else if !meta.is_empty() {
                self.text.draw(p, x + w - 8 - meta_w, cy, &meta, Ink::new(PX_SMALL, if live { green } else { faint() }));
            }
        }
    }

    pub(super) fn draw_blocks(&self, p: &mut Paint, hosts: &[Host], (top, bottom): (i32, i32)) {
        let (blocks, _) = self.blocks(hosts);
        let dy = HEAD_H + BODY_TOP - self.scroll;
        for b in &blocks {
            match b {
                Block::Field { f, x, y, w } => {
                    let label = match f {
                        Fld::Paste => tr(Str::HostsPaste),
                        Fld::Alias => tr(Str::HostsAlias),
                        Fld::Address => tr(Str::HostsAddress),
                        Fld::User => tr(Str::HostsUser),
                        Fld::Port => tr(Str::HostsPort),
                        Fld::Key => tr(Str::HostsKey),
                        Fld::Cmd => tr(Str::HostsCmd),
                    };
                    let y = dy + y;
                    let label = self.text.fit(label, PX_HINT, *w);
                    self.text.draw(p, *x, y + FIELD_PAD + LABEL_H / 2, &label, Ink::new(PX_HINT, dim()));
                    let on = self.focused && self.focus == Focus::Field(*f);
                    field::paint(p, &self.text, &self.form[*f as usize], (*x, y + FIELD_PAD + LABEL_H + LABEL_GAP, *w, H_BOX), Look::Box, on);
                }
                Block::Lines { x, y, px, line, tone: t, lines, bold } => {
                    for (i, l) in lines.iter().enumerate() {
                        let cy = dy + y + i as i32 * line + line / 2;
                        if cy < top - line || cy > bottom + line {
                            continue;
                        }
                        let ink = Ink::new(*px, tone(*t));
                        if i == 0 && *bold > 0 && l.len() >= *bold && l.is_char_boundary(*bold) {
                            let (a, rest) = l.split_at(*bold);
                            self.text.draw(p, *x, cy, a, ink.medium());
                            self.text.draw(p, x + self.text.width(a, *px), cy, rest, ink);
                        } else {
                            self.text.draw(p, *x, cy, l, ink);
                        }
                    }
                }
                Block::Code { x, y, w, h, lines, first } => {
                    let y = dy + y;
                    p.rrect((*x, y, *w, *h), 9.0, [0.0; 3], 0.35);
                    p.outline((*x, y, *w, *h), 9.0, WHITE, 0.07);
                    for (i, l) in lines.iter().enumerate() {
                        let cy = y + 1 + 10 + i as i32 * MONO_LINE + MONO_LINE / 2;
                        let lx = x + 1 + 12;
                        if i == 0 && l.starts_with('$') {
                            self.mono_text(p, (lx, cy), "$", accent(), true, (*x, x + w));
                            self.mono_text(p, (lx + self.mono_w() * 18 / 10, cy), l[1..].trim_start(), fg(), false, (*x, x + w));
                        } else {
                            self.mono_text(p, (lx, cy), l, if i < *first { fg() } else { dim() }, false, (*x, x + w));
                        }
                    }
                }
                Block::Area { x, y, w, h, export } => {
                    let y = dy + y;
                    p.rrect((*x, y, *w, *h), 10.0, [0.0; 3], 0.35);
                    p.outline((*x, y, *w, *h), 10.0, WHITE, 0.07);
                    let text = if *export { &self.export_text } else { &self.import_text };
                    let clip = (x + 1 + 12, x + w - 1 - 12);
                    for (i, l) in text.lines().take(AREA_MAX).enumerate() {
                        let cy = y + 1 + 10 + i as i32 * MONO_LINE + MONO_LINE / 2;
                        if cy < top - MONO_LINE || cy > bottom + MONO_LINE {
                            continue;
                        }
                        self.mono_text(p, (clip.0, cy), l, fg(), false, clip);
                    }
                }
            }
        }
    }

    pub(super) fn mono_text(&self, p: &mut Paint, (x, cy): (i32, i32), s: &str, c: [f32; 3], bold: bool, clip: (i32, i32)) {
        let m = self.mono.grid();
        let (cw, ch) = (m.cell_w as i32, m.cell_h as i32);
        let mut buf = self.scratch.borrow_mut();
        let mut gx = x;
        for c0 in s.chars() {
            if gx >= clip.1 {
                break;
            }
            if c0 != ' ' {
                self.mono.raster_into(&mut buf, &m, c0, bold, false);
                let gy = cy - ch / 2;
                for yy in 0..ch {
                    for xx in 0..cw {
                        let i = ((yy * cw + xx) * 3) as usize;
                        let Some(px) = buf.get(i..i + 3) else { continue };
                        let cov = (px[0] as u32 + px[1] as u32 + px[2] as u32) / 3;
                        if cov != 0 && gx + xx >= clip.0 && gx + xx < clip.1 {
                            p.put(gx + xx, gy + yy, c, cov as f32 / 255.0);
                        }
                    }
                }
            }
            gx += cw;
        }
    }
}
