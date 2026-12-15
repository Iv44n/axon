use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub rect: Rect,
    pub focus: bool,
    pub framed: bool,
}

pub(super) const COMPOSER_GAP: i32 = 22;

pub(super) const COMPOSER_LINE_Y: i32 = 10;

pub(super) const COMPOSER_LINE_A: f32 = 0.05;

pub(super) const CHIPS_GAP_EM: f32 = 0.45;

pub const UNFOCUSED: u32 = 184;

impl Soft {
    pub fn rows_under(&self, i: usize, y0: i32, y1: i32) -> std::ops::Range<usize> {
        let slot = self.slot(i);
        let g = self.grid_of(&slot);
        let f = self.fold_of(i, g.rows);
        let bottom = self.band(&f, g.rows - 1).1;
        let (dy0, dy1) = (y0 - g.y, y1 - g.y);
        if dy1 <= 0 || dy0 >= bottom || dy1 <= dy0 {
            return 0..0;
        }
        self.row_at_dy(&f, dy0)..self.row_at_dy(&f, dy1 - 1) + 1
    }

    pub fn row_at(&self, i: usize, y: f32) -> usize {
        let slot = self.slot(i);
        let g = self.grid_of(&slot);
        self.row_at_dy(&self.fold_of(i, g.rows), y.floor() as i32 - g.y)
    }

    pub(super) fn fold_of(&self, i: usize, rows: usize) -> Fold {
        self.folds.get(i).copied().filter(|f| f.rows == rows).unwrap_or(Fold::flat(rows, 0))
    }

    pub(super) fn chips_gap(&self) -> i32 {
        (CHIPS_GAP_EM * self.fonts.px).round() as i32
    }

    pub(super) fn cells_top(&self, f: &Fold, r: usize) -> i32 {
        let mut y = r as i32 * self.fonts.cell_h as i32;
        if f.docked() && r >= f.split {
            y += COMPOSER_GAP;
            if f.chips && r > f.split {
                y += self.chips_gap();
            }
        }
        y
    }

    pub(super) fn band(&self, f: &Fold, r: usize) -> (i32, i32) {
        let ch = self.fonts.cell_h as i32;
        let top = if r == 0 { 0 } else { self.cells_top(f, r - 1) + ch };
        let bottom = if r + 1 >= f.rows { f.rows as i32 * ch + COMPOSER_GAP + self.chips_gap() } else { self.cells_top(f, r) + ch };
        (top, bottom)
    }

    pub(super) fn row_at_dy(&self, f: &Fold, dy: i32) -> usize {
        let ch = (self.fonts.cell_h as i32).max(1);
        let last = f.rows.saturating_sub(1);
        if dy < f.split as i32 * ch || !f.docked() {
            return ((dy.max(0) / ch) as usize).min(last);
        }
        (f.split..f.rows).find(|&r| dy < self.band(f, r).1).unwrap_or(last)
    }

    pub fn row_top(&self, row: usize) -> usize {
        let g = self.grid_of(&self.slot(self.cur));
        let f = self.fold_of(self.cur, g.rows);
        (g.y + self.cells_top(&f, row)).max(0) as usize
    }

    pub(super) fn paint_composer_line(&self, fb: &mut [u32], slot: &Slot, y: i32) {
        let (ox, oy) = self.origin();
        let (ww, _) = self.window();
        let (x0, x1) = if slot.framed {
            (slot.rect.x + 2, slot.rect.x2() - 2)
        } else {
            (slot.rect.x.max(1), slot.rect.x2().min(ww as i32 - 1))
        };
        let mut p = Paint { fb, w: self.w, h: self.h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        for x in x0..x1 {
            p.put(x, y, WHITE, COMPOSER_LINE_A);
        }
    }

    pub fn workspace(&self, ww: u32, wh: u32) -> Rect {
        let (il, ir) = (self.inset().0 as i32, self.inset().1 as i32);
        let status = if self.ui.status { STATUS_H as i32 } else { 0 };
        Rect::new(il, TITLE_H as i32, ww as i32 - il - ir, wh as i32 - TITLE_H as i32 - status)
    }

    pub fn margins(&self, framed: bool) -> (i32, i32, i32, i32) {
        if framed {
            let (x, top, bottom) = (PAD_X as i32 + 1, PAD_TOP as i32 + 1, PAD_BOTTOM as i32 + 1);
            (x, top, x, bottom + COMPOSER_GAP + self.chips_gap())
        } else {
            let (pad, gap) = (self.pad as i32, self.top as i32 - TITLE_H as i32);
            let below = self.bottom as i32 - if self.ui.status { STATUS_H as i32 } else { 0 };
            (pad, gap, pad, below)
        }
    }

    pub fn grid(&self, rect: Rect, framed: bool) -> panes::Grid {
        panes::grid(rect, self.margins(framed), self.fonts.cell_w, self.fonts.cell_h)
    }

    pub fn min_pane(&self, cols: usize, rows: usize) -> (i32, i32) {
        let (ml, mt, mr, mb) = self.margins(true);
        (ml + mr + (cols as u32 * self.fonts.cell_w) as i32, mt + mb + (rows as u32 * self.fonts.cell_h) as i32)
    }

    pub fn set_layout(&mut self, slots: &[Slot]) {
        if self.slots.as_slice() != slots {
            self.slots.clear();
            self.slots.extend_from_slice(slots);
            self.stale = true;
        }
    }

    pub fn set_handle(&mut self, handle: Option<(Rect, bool)>) {
        if self.handle != handle {
            self.handle = handle;
            self.stale = true;
        }
    }

    pub(super) fn paint_handle(&self, fb: &mut [u32]) {
        let Some((r, drags)) = self.handle else { return };
        if fb.len() < self.w * self.h {
            return;
        }
        let (ox, oy) = self.origin();
        let mut p = Paint { fb, w: self.w, h: self.h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        p.rrect((r.x, r.y, r.w, r.h), 1.0, palette::unit(palette::ACCENT), if drags { 0.85 } else { 0.5 });
    }

    pub(super) fn slot(&self, i: usize) -> Slot {
        self.slots.get(i).copied().unwrap_or_else(|| {
            let (ww, wh) = self.window();
            Slot { rect: self.workspace(ww as u32, wh as u32), focus: true, framed: false }
        })
    }

    pub(super) fn grid_of(&self, slot: &Slot) -> panes::Grid {
        self.grid(slot.rect, slot.framed)
    }

    pub fn select(&mut self, i: usize) {
        self.cur = i;
    }

    pub fn set_dim(&mut self, alpha: u32) {
        self.dim = alpha.min(255);
    }

    pub fn dim_alpha(&self) -> f32 {
        self.dim as f32 / 255.0
    }

    pub fn content_box(&self) -> (usize, usize, usize) {
        let slot = self.slot(self.cur);
        let g = self.grid_of(&slot);
        let right = slot.rect.x2() - self.margins(slot.framed).2;
        (g.x.max(0) as usize, g.y.max(0) as usize, right.max(0) as usize)
    }

    pub(super) fn paint_frame(&self, fb: &mut [u32], slot: &Slot) {
        let (ox, oy) = self.origin();
        let mut p = Paint { fb, w: self.w, h: self.h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        let r = slot.rect;
        if slot.focus {
            let accent = palette::unit(palette::ACCENT);
            p.outline((r.x, r.y, r.w, r.h), panes::RADIUS, accent, 0.55);
            p.outline((r.x - 1, r.y - 1, r.w + 2, r.h + 2), panes::RADIUS + 1.0, accent, 0.18);
        } else {
            p.outline((r.x, r.y, r.w, r.h), panes::RADIUS, WHITE, 0.07);
        }
    }

    pub fn close_rows(&self, i: usize) -> std::ops::Range<usize> {
        let slot = self.slot(i);
        if !slot.framed {
            return 0..0;
        }
        let b = panes::close_box(slot.rect);
        self.rows_under(i, b.y, b.y2())
    }

    pub fn clear_pane_close(&self, fb: &mut [u32], i: usize) {
        let slot = self.slot(i);
        if !slot.framed || fb.len() < self.w * self.h {
            return;
        }
        let (b, g) = (panes::close_box(slot.rect), self.grid_of(&slot));
        let (ox, oy) = self.origin();
        let (y0, y1) = (b.y.max(0) as usize, b.y2().min(g.y).max(0) as usize);
        if y1 > y0 {
            self.paint_bg(fb, oy + y0, oy + y1, ox + b.x.max(0) as usize, ox + b.x2().max(0) as usize);
        }
    }

    pub fn paint_pane_close(&self, fb: &mut [u32], i: usize, hot: bool) {
        let slot = self.slot(i);
        if !slot.framed || fb.len() < self.w * self.h {
            return;
        }
        self.clear_pane_close(fb, i);
        let b = panes::close_box(slot.rect);
        let (ox, oy) = self.origin();
        let mut p = Paint { fb, w: self.w, h: self.h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        p.rrect((b.x, b.y, b.w, b.h), 6.0, WHITE, if hot { 0.16 } else { 0.08 });
        let (cx, cy) = (b.x as f32 + b.w as f32 / 2.0, b.y as f32 + b.h as f32 / 2.0);
        let fg = palette::unit(palette::FG);
        p.shape((b.x, b.y, b.x2(), b.y2()), fg, 1.0, &|px, py| {
            let d = seg(px, py, (cx - 2.5, cy - 2.5), (cx + 2.5, cy + 2.5)).min(seg(px, py, (cx + 2.5, cy - 2.5), (cx - 2.5, cy + 2.5)));
            (1.2 - d).clamp(0.0, 1.0)
        });
    }
}
