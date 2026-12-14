use super::*;

impl Settings {
    pub(super) fn marker(&self) -> (f32, f32) {
        let r = self.tab_rect(self.page);
        let t = ease(self.ind_t);
        (mix(self.ind_from.0, r.0 as f32, t), mix(self.ind_from.1, r.2 as f32, t))
    }

    pub(super) fn lit(&self, is: &dyn Fn(Hit) -> bool) -> f32 {
        match (is(self.hover), is(self.prev)) {
            (true, true) => 1.0,
            (true, false) => ease(self.mix),
            (false, true) => 1.0 - ease(self.mix),
            _ => 0.0,
        }
    }

    pub fn draw(&self, fb: &mut [u32], w: usize, h: usize, (ox, oy): (usize, usize)) {
        let (_, _, bw, bh) = self.rect;
        if fb.len() < w * h || bw <= 0 || bh <= 0 {
            return;
        }
        let fade = ease(self.fade);
        let (px0, py0) = (ox as i32 + self.rect.0, oy as i32 + self.rect.1);
        let fg = palette::unit(palette::FG);
        let dim = palette::unit(palette::DIM);
        let accent = palette::unit(palette::ACCENT);
        let x0 = self.x0();

        {
            let mut p = Paint { fb: &mut *fb, w, h, ox: px0, oy: py0, fade };
            let hx = if self.hairline_left { 0 } else { bw - 1 };
            p.shape((hx, 0, hx + 1, bh), WHITE, 0.07, &|_, _| 1.0);

            self.text(&mut p, x0 + EDGE, 10 + CLOSE / 2, tr(Str::SettingsTitle), Ink::new(PX_TITLE, fg).bold());
            let (cx, cy, cwid, chei) = self.close_rect();
            let lit = self.lit(&|h| h == Hit::Close);
            if lit > 0.0 {
                p.rrect((cx, cy, cwid, chei), 8.0, WHITE, 0.07 * lit);
            }
            let col = mix3(dim, fg, lit);
            let (mx, my) = (cx as f32 + cwid as f32 / 2.0, cy as f32 + chei as f32 / 2.0);
            p.shape((cx, cy, cx + cwid, cy + chei), col, 1.0, &|px, py| {
                let d = seg(px, py, (mx - 4.0, my - 4.0), (mx + 4.0, my + 4.0)).min(seg(px, py, (mx + 4.0, my - 4.0), (mx - 4.0, my + 4.0)));
                (1.1 - d).clamp(0.0, 1.0)
            });

            p.rrect((x0 + EDGE, TABS_Y, self.tabs_w(), TABS_H), 10.0, WHITE, 0.05);
            let (mxp, mwp) = self.marker();
            p.rrect((mxp.round() as i32, TABS_Y + 3, mwp.round() as i32, TAB_H), 8.0, WHITE, 0.10);
            for page in Page::ALL {
                let (x, y, tw, th) = self.tab_rect(page);
                let (on, lit) = (page == self.page, self.lit(&|h| h == Hit::Tab(page)));
                let label = page.label();
                let c = if on { fg } else { mix3(dim, fg, lit) };
                self.text(&mut p, x + (tw - self.width(label, PX)) / 2, y + th / 2, label, Ink::new(PX, c).medium());
                if on && self.focus && self.tabs_focus {
                    p.outline((x - 3, y - 3, tw + 6, th + 6), 11.0, accent, 0.7);
                    p.outline((x - 4, y - 4, tw + 8, th + 8), 12.0, accent, 0.7);
                }
            }
        }

        let (r0, r1) = ((py0 + BODY_Y).max(0) as usize, ((py0 + self.foot_top()).max(0) as usize).min(h));
        if r0 < r1 {
            let mut p = Paint { fb: &mut fb[r0 * w..r1 * w], w, h: r1 - r0, ox: px0, oy: -BODY_Y, fade };
            self.draw_body(&mut p, fg, dim, accent);
        }

        {
            let mut p = Paint { fb: &mut *fb, w, h, ox: px0, oy: py0, fade };
            let ft = self.foot_top();
            p.shape((x0, ft, x0 + self.cw(), ft + 1), WHITE, 0.07, &|_, _| 1.0);
            let (bx, by, bwid, bhei) = self.button_rect();
            let lit = self.lit(&|h| h == Hit::Defaults);
            p.rrect((bx, by, bwid, bhei), 9.0, WHITE, mix(0.07, 0.12, lit));
            let label = tr(Str::Reset);
            self.text(&mut p, bx + (bwid - self.width(label, PX)) / 2, by + bhei / 2, label, Ink::new(PX, fg).medium());
            if let Some(n) = &self.notice {
                let room = self.cw() - (bx + bwid - x0) - EDGE - 12;
                let mut shown = n.clone();
                while self.width(&shown, PX_NOTE) > room && shown.chars().count() > 1 {
                    shown = shown.chars().take(shown.chars().count() - 2).chain(['\u{2026}']).collect();
                }
                self.text(&mut p, bx + bwid + 12, by + bhei / 2, &shown, Ink::new(PX_NOTE, accent));
            }
        }
    }

    pub(super) fn draw_body(&self, p: &mut Paint, fg: [f32; 3], dim: [f32; 3], accent: [f32; 3]) {
        const OFF: [f32; 3] = [0.173, 0.173, 0.192];
        const RING: [f32; 3] = [0.353, 0.353, 0.384];
        const THUMB: [f32; 3] = [0.957, 0.957, 0.961];
        let x0 = self.x0();
        let lay = self.lay(self.page);
        let (cx, cwid) = (self.ctrl_x(), self.ctrl_w());
        for (i, &row) in rows(self.page).iter().enumerate() {
            let (top, h) = (self.body_y(lay.top[i]), lay.h[i]);
            if top + h < BODY_Y || top > self.foot_top() {
                continue;
            }
            let mid = top + h / 2;
            let inert = self.inert(row);
            let hovered = if inert { 0.0 } else { self.lit(&|hh| hh.row() == Some(row)) };
            let selected = self.focus && !self.tabs_focus && i == self.sel && !inert;
            let a = if selected { 0.07 } else { 0.04 * hovered };
            if a > 0.0 {
                p.rrect((x0 + ROW_X, top, self.cw() - 2 * ROW_X, h), 10.0, WHITE, a);
            }
            let live = if inert { 0.38 } else { 1.0 };
            let glow = if selected { 1.0f32.max(hovered) } else { hovered };
            let (lines, n) = self.label_lines(row.label());
            let first = if row.kind() == Kind::Chips { top + CHIPS_PAD + 9 } else { mid - ((n as f32 - 1.0) * 9.1).round() as i32 };
            for (k, line) in lines[..n].iter().enumerate() {
                let y = first + (k as f32 * 18.2).round() as i32;
                self.text(p, x0 + ROW_X + ROW_PAD, y, line, Ink::new(PX, mix3(dim, fg, glow)).alpha(live));
            }
            match row.kind() {
                Kind::Picker => {
                    let right = cx + cwid - ARROW;
                    for (x, dir) in [(cx, -1), (right, 1)] {
                        let lit = self.lit(&|hh| hh == Hit::Arrow(dir));
                        p.rrect((x, mid - ARROW / 2, ARROW, ARROW), 8.0, WHITE, mix(0.06, 0.12, lit));
                        p.chevron(x + ARROW / 2, mid, dir, fg, mix(0.80, 1.0, lit));
                    }
                    let (nx, nw) = (cx + ARROW + PICKER_GAP, cwid - 2 * ARROW - 2 * PICKER_GAP);
                    p.rrect((nx, mid - ARROW / 2, nw, ARROW), 8.0, WHITE, 0.04);
                    let label = self.family_label();
                    let mut shown = label.to_string();
                    while self.width(&shown, PX) > nw - 16 && shown.chars().count() > 1 {
                        shown = label.chars().take(shown.chars().count().saturating_sub(2)).chain(['\u{2026}']).collect();
                    }
                    self.text(p, nx + (nw - self.width(&shown, PX)) / 2, mid, &shown, Ink::new(PX, fg));
                }
                Kind::Switch => {
                    let on = match row {
                        Row::Blur => self.draft.blur,
                        Row::Bold => self.draft.font.bold,
                        Row::Autosuggest => self.draft.input.autosuggest,
                        _ => self.draft.windows.side,
                    };
                    let (sw, sh) = SWITCH;
                    p.rrect((cx, mid - sh / 2, sw, sh), sh as f32 / 2.0, if on { accent } else { OFF }, live);
                    let kx = if on { cx + sw - 3 - 8 } else { cx + 3 + 8 };
                    p.disc(kx as f32, mid as f32, 8.0, if on { [0.102, 0.075, 0.031] } else { [0.91, 0.91, 0.918] }, live);
                    let note = match (row, on, self.blur_supported) {
                        (Row::Blur, true, false) => tr(Str::OnUnsupported),
                        (Row::Blur, false, false) => tr(Str::OffUnsupported),
                        (_, true, _) => tr(Str::On),
                        _ => tr(Str::Off),
                    };
                    self.text(p, cx + sw + 10, mid, note, Ink::new(PX, dim).alpha(live));
                }
                Kind::Radios => {
                    let count = options(row).1;
                    let lines = self.radio_at(row, 0).2;
                    let block = lines * RADIO_H + (lines - 1) * RADIO_LINE_GAP;
                    let y0 = top + (h - block) / 2;
                    for n in 0..count {
                        let (rx, line, _) = self.radio_at(row, n);
                        let (x, y, rw) = (cx + rx, y0 + line * (RADIO_H + RADIO_LINE_GAP), self.radio_w(row, n));
                        let (on, lit) = (self.chosen(row) == n, if inert { 0.0 } else { self.lit(&|hh| hh == Hit::Choice(row, n)) });
                        if lit > 0.0 {
                            p.rrect((x, y, rw, RADIO_H), 8.0, WHITE, 0.04 * lit);
                        }
                        let (rcx, rcy) = ((x + 8 + 7) as f32, (y + RADIO_H / 2) as f32);
                        p.ring(rcx, rcy, 6.25, 1.5, if on { accent } else { RING }, live);
                        if on {
                            p.disc(rcx, rcy, 3.0, accent, live);
                        }
                        let c = if on { fg } else { mix3(dim, fg, lit) };
                        self.text(p, x + 8 + 14 + 8, y + RADIO_H / 2, options(row).0[n], Ink::new(PX, c).alpha(live));
                    }
                }
                Kind::Chips => self.draw_chips(p, selected, dim, accent),
                Kind::Slider => {
                    let (lo, hi, _) = row.range();
                    let t = ((self.draft.get(row) - lo) / (hi - lo)).clamp(0.0, 1.0);
                    let (tx, tw) = self.track();
                    let kx = tx as f32 + THUMB_R as f32 + t * (tw - 2 * THUMB_R) as f32;
                    let lit = if self.drag == Some(row) { 1.0 } else { self.lit(&|hh| matches!(hh, Hit::Slider(r, _) if r == row)) };
                    p.rrect((tx, mid - 2, tw, 4), 2.0, OFF, live);
                    p.rrect((tx, mid - 2, (kx - tx as f32).round() as i32, 4), 2.0, accent, live);
                    let r = mix(THUMB_R as f32, THUMB_R as f32 * 1.15, lit);
                    p.disc(kx, mid as f32 + 1.0, r, BLACK, 0.35 * live);
                    p.disc(kx, mid as f32, r, THUMB, live);
                    self.draw_value(p, row, mid, fg, accent);
                }
            }
        }
        if let Some((nt, nh)) = lay.note {
            self.draw_note(p, self.body_y(nt), nh, fg, dim);
        }
        let (total, view) = (BODY_TOP + lay.end + BODY_BOTTOM, self.viewport_h());
        if total > view && view > 0 {
            let (th, travel) = ((view * view / total).max(24), view - (view * view / total).max(24));
            let ty = BODY_Y + travel * self.scroll / (total - view).max(1);
            p.rrect((x0 + self.cw() - 8, ty, 6, th), 3.0, [0.165, 0.165, 0.18], 1.0);
        }
    }

    pub(super) fn draw_value(&self, p: &mut Paint, row: Row, mid: i32, fg: [f32; 3], accent: [f32; 3]) {
        let (vx, vy, vw, vh) = self.value_rect(mid);
        let right = vx + vw - 6;
        match self.edit.as_ref().filter(|e| e.row == row) {
            Some(e) => {
                p.rrect((vx, vy, vw, vh), 6.0, BLACK, 0.35);
                p.outline((vx, vy, vw, vh), 6.0, accent, 0.6);
                let tw = self.width(&e.text, PX);
                let tx = right - tw;
                self.text(p, tx, mid, &e.text, Ink::new(PX, fg));
                if e.selected {
                    p.rrect((tx - 2, mid - 9, tw + 4, 18), 3.0, accent, 0.28);
                } else {
                    p.rrect((right + 1, mid - 8, 2, 16), 1.0, accent, 0.95);
                }
            }
            None => {
                let v = self.draft.text(row);
                let lit = self.lit(&|h| matches!(h, Hit::Value(r) if r == row));
                if lit > 0.0 {
                    p.outline((vx, vy, vw, vh), 6.0, WHITE, 0.10 * lit);
                }
                self.text(p, right - self.width(&v, PX), mid, &v, Ink::new(PX, fg));
            }
        }
    }

    pub(super) fn draw_chips(&self, p: &mut Paint, selected: bool, dim: [f32; 3], accent: [f32; 3]) {
        let inert = self.inert(Row::Chips);
        let live = if inert { 0.38 } else { 1.0 };
        let slots = self.slots();
        let held = self.chip_drag.filter(|d| d.moved);
        let color = palette::unit(palette::GREEN);
        let chip_at = |p: &mut Paint, chip: Chip, (x, y, cw, ch): Rect, on: bool, a: f32, lit: f32, focus: bool| {
            let r = 9.0;
            if on {
                p.rrect((x, y, cw, ch), r, color, a * mix(0.12, 0.20, lit));
                p.outline((x, y, cw, ch), r, color, a * 0.45);
            } else {
                p.rrect((x, y, cw, ch), r, WHITE, a * mix(0.035, 0.08, lit));
                p.outline((x, y, cw, ch), r, WHITE, a * 0.07);
            }
            if focus {
                p.outline((x - 1, y - 1, cw + 2, ch + 2), r + 1.0, accent, 0.8);
            }
            let dot = (x + 10 + 3) as f32 + 0.5;
            if on {
                p.disc(dot, (y + ch / 2) as f32, 3.5, color, a);
            } else {
                p.ring(dot, (y + ch / 2) as f32, 2.75, 1.5, dim, a);
            }
            self.text(p, x + 10 + 7 + 8, y + ch / 2, chip_label(chip), Ink::new(PX, if on { color } else { dim }).alpha(a).medium());
        };
        for (n, &chip) in slots.iter().enumerate() {
            let (x, cy, cw, ch) = self.slot_rect(n);
            let on = self.draft.input.chips.contains(&chip);
            let ghost = held.is_some_and(|d| d.chip == chip);
            let a = if ghost { 0.35 } else { live };
            let lit = if ghost || inert { 0.0 } else { self.lit(&|hh| hh == Hit::Chip(chip)) };
            chip_at(p, chip, (x, self.body_y(cy), cw, ch), on, a, lit, selected && self.chip_sel == n);
        }
        if let Some(d) = held {
            let (_, _, cw, ch) = self.slot_rect(0);
            let (x, y) = (d.at.0 - cw / 2, self.body_y(d.at.1) - ch / 2);
            p.rrect((x + 1, y + 4, cw, ch), 9.0, BLACK, 0.35);
            p.rrect((x, y, cw, ch), 9.0, [0.06, 0.06, 0.07], 1.0);
            chip_at(p, d.chip, (x, y, cw, ch), self.draft.input.chips.contains(&d.chip), 1.0, 1.0, false);
        }
    }

    pub(super) fn draw_note(&self, p: &mut Paint, top: i32, h: i32, fg: [f32; 3], dim: [f32; 3]) {
        let Some(note) = self.page.note() else { return };
        let x = self.x0() + ROW_X + ROW_PAD;
        let w = self.cw() - 2 * (ROW_X + ROW_PAD);
        p.rrect((x, top, w, h), 10.0, WHITE, 0.03);
        let (tx, ty) = (x + 12, top + 10);
        flow(tr(note), self.note_w(), &|s, mark| self.mark_width(s, mark), |word, mark, wx, line| {
            let cy = ty + (line as f32 * NOTE_LINE + NOTE_LINE / 2.0).round() as i32;
            let x = tx + wx;
            match mark {
                Mark::Text => self.text(p, x, cy, word, Ink::new(PX_NOTE, dim)),
                Mark::Code => {
                    let bw = self.mark_width(word, mark);
                    p.rrect((x, cy - 9, bw, 18), 4.0, WHITE, 0.07);
                    self.text(p, x + 5, cy, word, Ink::new(PX_CODE, fg));
                }
                Mark::Key => {
                    let bw = self.mark_width(word, mark);
                    p.rrect((x, cy - 8, bw, 17), 4.0, WHITE, 0.07);
                    p.rrect((x + 1, cy - 7, bw - 2, 14), 3.0, [0.07, 0.07, 0.08], 1.0);
                    p.rrect((x + 1, cy - 7, bw - 2, 14), 3.0, WHITE, 0.04);
                    if word == "←" || word == "→" {
                        let d = if word == "←" { -1.0 } else { 1.0 };
                        let (ax, ay) = (x as f32 + bw as f32 / 2.0, cy as f32);
                        p.shape((x, cy - 7, x + bw, cy + 8), fg, 1.0, &|px, py| {
                            let tip = (ax + 4.0 * d, ay);
                            let d1 = seg(px, py, (ax - 4.0 * d, ay), tip);
                            let d2 = seg(px, py, tip, (ax + 1.0 * d, ay - 3.0)).min(seg(px, py, tip, (ax + 1.0 * d, ay + 3.0)));
                            (1.0 - d1.min(d2)).clamp(0.0, 1.0)
                        });
                    } else {
                        self.text(p, x + 6, cy, word, Ink::new(PX_KBD, fg));
                    }
                }
            }
        });
    }

    pub(super) fn text(&self, p: &mut Paint, x: i32, cy: i32, s: &str, Ink { px, c, a, weight, clip: (x0, x1) }: Ink) {
        if let Some(f) = &self.prop {
            let base = cy + (f.cap_height(px) / 2.0).round() as i32;
            f.draw(s, px, x, base, weight, |gx, gy, cov| {
                if gx >= x0 && gx < x1 {
                    p.put(gx, gy, c, a * cov as f32 / 255.0);
                }
            });
            return;
        }
        let (cw, ch) = (self.ui.cell_w as i32, self.ui.cell_h as i32);
        let step = ((cw as f32 * px / PX).round() as i32).max(1);
        for (n, c0) in s.chars().enumerate() {
            if c0 == ' ' {
                continue;
            }
            let bmp = self.ui.raster(c0, weight > font::MEDIUM, false);
            let (gx, gy) = (x + n as i32 * step, cy - ch / 2);
            for yy in 0..ch {
                for xx in 0..cw {
                    let cov = bmp[(yy * cw + xx) as usize];
                    if cov != 0 && gx + xx >= x0 && gx + xx < x1 {
                        p.put(gx + xx, gy + yy, c, a * cov as f32 / 255.0);
                    }
                }
            }
        }
    }

    pub(super) fn width(&self, s: &str, px: f32) -> i32 {
        match &self.prop {
            Some(f) => f.width(s, px),
            None => s.chars().count() as i32 * ((self.ui.cell_w as f32 * px / PX).round() as i32).max(1),
        }
    }
}
