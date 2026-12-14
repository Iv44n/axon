use super::*;

#[derive(Default, PartialEq)]
pub(super) struct Status {
    pub(super) shell: String,
    pub(super) branch: String,
    pub(super) cols: usize,
    pub(super) rows: usize,
}

impl Soft {
    pub fn paint_cells_at(&self, fb: &mut [u32], left: usize, y0: usize, cells: &[Cell]) {
        let (cw, ch) = (self.fonts.cell_w as usize, self.fonts.cell_h as usize);
        let len = cw * ch * 3;
        let cursor = unpack(self.cursor_color);
        let dim = self.dim;
        for (col, cell) in cells.iter().enumerate() {
            if cell.tf == 0 && cell.bg >> 24 == 0 {
                continue;
            }
            let x0 = left + col * cw;
            if x0 + cw > self.w || y0 + ch > self.h {
                continue;
            }
            let tile = |t: u32| &self.tiles[t as usize * len..][..len];
            let glyph = tile(cell.tf & 0xffff);
            let flags = cell.tf >> 16;
            let (fg, bg) = (unpack(cell.fg), unpack(cell.bg));
            let shape = (flags >> 2) & 3;
            let shape_tile = match shape {
                1 => T_BEAM,
                2 => T_BAR,
                3 => T_BOX,
                _ => 0,
            };
            let bare = bg[3] == 0 && flags & 3 == 0 && shape == 0;
            for y in 0..ch {
                let row = &mut fb[(y0 + y) * self.w + x0..][..cw];
                for (x, dst) in row.iter_mut().enumerate() {
                    let i = (y * cw + x) * 3;
                    let cov = [glyph[i] as u32, glyph[i + 1] as u32, glyph[i + 2] as u32];
                    if bare && cov == [0; 3] {
                        continue;
                    }
                    let mut px = text_px3(fg, bg, cov);
                    if flags & 1 != 0 {
                        px = overlay(px, fg, tile(T_UNDER)[i] as u32);
                    }
                    if flags & 2 != 0 {
                        px = overlay(px, fg, tile(T_STRIKE)[i] as u32);
                    }
                    if shape != 0 {
                        px = overlay(px, cursor, tile(shape_tile)[i] as u32);
                    }
                    if px[3] != 0 {
                        *dst = over(dimmed(px, dim), *dst);
                    }
                }
            }
        }
    }

    pub fn small(&self, scale: f32) -> crate::render::font::Small {
        self.fonts.small(scale)
    }

    pub fn paint_text(&self, fb: &mut [u32], (left, cy): (usize, usize), text: impl Iterator<Item = char>, (fg, bold): (u32, bool), m: &crate::render::font::Small, scratch: &mut Vec<u8>) {
        let (cw, ch) = (m.cell_w as usize, m.cell_h as usize);
        let Some(y0) = cy.checked_sub(ch / 2) else { return };
        let fg = unpack(fg);
        let dim = div255(self.dim * fg[3]);
        let fg = [fg[0], fg[1], fg[2], 255];
        for (i, c) in text.enumerate() {
            let x0 = left + i * cw;
            if x0 + cw > self.w || y0 + ch > self.h {
                break;
            }
            self.fonts.raster_into(scratch, m, c, bold, false);
            for y in 0..ch {
                let row = &mut fb[(y0 + y) * self.w + x0..][..cw];
                for (x, dst) in row.iter_mut().enumerate() {
                    let i = (y * cw + x) * 3;
                    let cov = [scratch[i] as u32, scratch[i + 1] as u32, scratch[i + 2] as u32];
                    if cov != [0; 3] {
                        *dst = over(dimmed(text_px3(fg, [0; 4], cov), dim), *dst);
                    }
                }
            }
        }
    }

    pub fn ui_text(&self, fb: &mut [u32], (x, cy): (i32, i32), s: &str, Pen { px, c, a, weight }: Pen, scratch: &mut Vec<u8>) {
        let (ox, oy) = self.origin();
        if fb.len() < self.w * self.h {
            return;
        }
        match &self.ui_font {
            Some(f) => {
                let mut p = Paint { fb, w: self.w, h: self.h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
                let base = cy + (f.cap_height(px) / 2.0).round() as i32;
                let rgb = [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0];
                f.draw(s, px, x, base, weight, |gx, gy, cov| p.put(gx, gy, rgb, a * cov as f32 / 255.0));
            }
            None => {
                let m = self.fonts.small(px / self.fonts.px);
                let (Ok(x), Ok(cy)) = (usize::try_from(ox as i32 + x), usize::try_from(oy as i32 + cy)) else { return };
                self.paint_text(fb, (x, cy), s.chars(), (pack(c.r, c.g, c.b, 255), weight > crate::render::font::MEDIUM), &m, scratch);
            }
        }
    }

    pub fn ui_width(&self, s: &str, px: f32) -> i32 {
        match &self.ui_font {
            Some(f) => f.width(s, px),
            None => s.chars().count() as i32 * self.fonts.small(px / self.fonts.px).cell_w as i32,
        }
    }

    pub fn ui_cut<'a>(&self, s: &'a str, px: f32, max: i32) -> (&'a str, bool) {
        if self.ui_width(s, px) <= max {
            return (s, false);
        }
        let ell = self.ui_width("\u{2026}", px);
        let prefix = |k: usize| s.char_indices().nth(k).map_or(s, |(b, _)| &s[..b]);
        let (mut lo, mut hi) = (0, s.chars().count());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.ui_width(prefix(mid), px) + ell <= max {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        (prefix(lo).trim_end(), true)
    }

    pub fn ui_cut_text(&self, fb: &mut [u32], (x, cy): (i32, i32), s: &str, max: i32, Pen { px, c, a, weight }: Pen, scratch: &mut Vec<u8>) -> i32 {
        let (shown, cut) = self.ui_cut(s, px, max);
        self.ui_text(fb, (x, cy), shown, Pen { px, c, a, weight }, scratch);
        let w = self.ui_width(shown, px);
        if !cut {
            return w;
        }
        self.ui_text(fb, (x + w, cy), "\u{2026}", Pen { px, c, a, weight }, scratch);
        w + self.ui_width("\u{2026}", px)
    }

    pub(super) fn paint_title(&mut self, fb: &mut [u32]) {
        if self.tabs_top {
            return;
        }
        const PX: f32 = 12.5;
        let (ox, _) = self.origin();
        let span = (self.w as i32 - 2 * ox as i32 - TITLE_X0 as i32 - TITLE_FROM_RIGHT as i32).max(0);
        let (name, place) = (std::mem::take(&mut self.title), std::mem::take(&mut self.place));
        let mut scratch = std::mem::take(&mut self.scratch);
        let gap = if name.is_empty() || place.is_empty() { 0 } else { (PX * 0.6).round() as i32 };
        let (name_w, place_w) = (self.ui_width(&name, PX), self.ui_width(&place, PX));
        let total = name_w + gap + place_w;
        let x0 = TITLE_X0 as i32 + ((span - total) / 2).max(0);
        let cy = (TITLE_H as i32 - 1) / 2;
        let a = if self.ui.focused { 1.0 } else { 0.55 };
        let drawn = self.ui_cut_text(fb, (x0, cy), &name, span, Pen { px: PX, c: palette::FG, a, weight: crate::render::font::MEDIUM }, &mut scratch);
        let room = span - drawn - gap;
        if !place.is_empty() && room >= self.ui_width("\u{2026}", PX) * 3 {
            self.ui_cut_text(fb, (x0 + drawn + gap, cy), &place, room, Pen { px: PX, c: palette::DIM, a, weight: 400 }, &mut scratch);
        }
        (self.title, self.place, self.scratch) = (name, place, scratch);
    }

    pub(super) fn paint_status(&mut self, fb: &mut [u32]) {
        if !self.ui.status {
            return;
        }
        let (ox, oy) = self.origin();
        let (ww, wh) = self.window();
        let (w, h) = (self.w, self.h);
        let top = wh - STATUS_H;
        let m = self.small(0.82);
        let (cw, tw) = (m.cell_w as usize, m.cell_h as usize);
        let cy = top + 1 + (STATUS_H - 1) / 2;
        let rgb = |c: Rgb| [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0];
        let pack = |c: Rgb| crate::base::cell::pack(c.r, c.g, c.b, 255);
        let (dim, fg) = (pack(palette::DIM), pack(palette::FG));
        let mut scratch = std::mem::take(&mut self.scratch);
        let status = std::mem::take(&mut self.status);
        let text = |this: &Self, fb: &mut [u32], x: usize, s: &str, colour: u32, scratch: &mut Vec<u8>| {
            this.paint_text(fb, (ox + x, oy + cy), s.chars(), (colour, false), &m, scratch);
            x + s.chars().count() * cw
        };

        let mut x = 14usize;
        {
            let mut p = Paint { fb: &mut *fb, w, h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
            p.disc(x as f32 + 3.0, cy as f32, 6.0, rgb(palette::GREEN), 0.14);
            p.disc(x as f32 + 3.0, cy as f32, 3.0, rgb(palette::GREEN), 1.0);
        }
        x = text(self, fb, x + 12, &status.shell, dim, &mut scratch) + 16;
        x = text(self, fb, x, "UTF-8", dim, &mut scratch) + 16;
        if !status.branch.is_empty() {
            let mut p = Paint { fb: &mut *fb, w, h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
            crate::render::icons::chip(&mut p, Chip::Branch, x as f32 + 6.5, cy as f32, 0.9, rgb(palette::DIM));
            x = text(self, fb, x + 19, &status.branch, dim, &mut scratch) + 16;
        }

        let size = format!("{}\u{d7}{}", status.cols, status.rows);
        let size_w = size.chars().count() * cw;
        let right = ww.saturating_sub(14);
        text(self, fb, right.saturating_sub(size_w), &size, dim, &mut scratch);
        let hints: [(&[&str], &str); 4] = [(&["\u{2191}", "\u{2193}"], tr(Str::HintHistory)), (&["Tab"], tr(Str::HintComplete)), (&["Ctrl", "L"], tr(Str::HintClear)), (&["Ctrl", ","], tr(Str::HintSettings))];
        let cap_w = |k: &str| k.chars().count() * cw + 10;
        let hint_w = |(keys, label): &(&[&str], &str)| keys.iter().map(|k| cap_w(k) + 6).sum::<usize>() + label.chars().count() * cw;
        let mut room = right.saturating_sub(size_w + 16).saturating_sub(x + 16);
        let mut shown = 0;
        for hint in hints.iter().rev() {
            let need = hint_w(hint) + 16;
            if need > room {
                break;
            }
            room -= need;
            shown += 1;
        }
        let mut hx = right.saturating_sub(size_w + 16);
        for (keys, label) in hints.iter().rev().take(shown) {
            hx -= hint_w(&(keys, label));
            let mut at = hx;
            for k in keys.iter() {
                let (bw, bh) = (cap_w(k), tw + 3);
                {
                    let mut p = Paint { fb: &mut *fb, w, h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
                    let by = (cy + 1) as i32 - bh as i32 / 2;
                    p.rrect((at as i32, by, bw as i32, bh as i32), 4.0, [1.0; 3], 0.04);
                    p.outline((at as i32, by, bw as i32, bh as i32), 4.0, [1.0; 3], 0.07);
                    for dx in 3..bw as i32 - 3 {
                        p.put(at as i32 + dx, by + bh as i32 - 2, [1.0; 3], 0.07);
                    }
                }
                text(self, fb, at + 5, k, fg, &mut scratch);
                at += bw + 6;
            }
            text(self, fb, at, label, dim, &mut scratch);
            hx -= 16;
        }
        self.scratch = scratch;
        self.status = status;
    }
}
