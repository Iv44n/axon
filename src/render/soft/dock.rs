use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dock {
    pub w: u32,
    pub left: bool,
}

impl Dock {
    pub const PANEL_W: i32 = 372;
    pub(super) const MAX_SHARE: u32 = 62;

    pub fn panel_width(ww: u32) -> u32 {
        (Self::PANEL_W as u32).min(ww * Self::MAX_SHARE / 100)
    }
}

impl Soft {
    pub fn set_docks(&mut self, side: Dock, prefs: Dock) {
        if (side, prefs) != (self.side, self.prefs) {
            (self.side, self.prefs) = (side, prefs);
            self.stale = true;
        }
    }

    pub fn set_tabs_top(&mut self, on: bool) {
        if on != self.tabs_top {
            self.tabs_top = on;
            self.chrome_dirty = true;
        }
    }

    pub fn inset(&self) -> (u32, u32) {
        let at = |left: bool| [self.side, self.prefs].iter().filter(|d| d.left == left).map(|d| d.w).sum();
        (at(true), at(false))
    }

    pub fn side_rect(&self) -> Option<(usize, usize, usize, usize)> {
        let (ww, wh) = self.window();
        self.side_box((ww as u32, wh as u32)).map(|b| self.to_rect(b))
    }

    pub fn prefs_rect(&self) -> Option<(usize, usize, usize, usize)> {
        let (ww, wh) = self.window();
        self.prefs_box((ww as u32, wh as u32)).map(|b| self.to_rect(b))
    }

    pub fn side_box(&self, win: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        self.dock_box(self.side, 0, win)
    }

    pub fn prefs_box(&self, win: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        let outer = if self.side.left == self.prefs.left { self.side.w } else { 0 };
        self.dock_box(self.prefs, outer, win)
    }

    pub(super) fn dock_box(&self, d: Dock, outer: u32, (ww, wh): (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        if d.w == 0 {
            return None;
        }
        let x = if d.left { outer as i32 } else { ww as i32 - outer as i32 - d.w as i32 };
        let h = wh as i32 - TITLE_H as i32 - if self.ui.status { STATUS_H as i32 } else { 0 };
        Some((x, TITLE_H as i32, d.w as i32, h))
    }

    pub(super) fn to_rect(&self, (x, y, w, h): (i32, i32, i32, i32)) -> (usize, usize, usize, usize) {
        let (ox, oy) = self.origin();
        let (x0, y0) = ((ox as i32 + x).max(0) as usize, (oy as i32 + y).max(0) as usize);
        (x0, y0, x0 + w.max(0) as usize, y0 + h.max(0) as usize)
    }

    pub fn clear_rect(&self, fb: &mut [u32], (x0, y0, x1, y1): (usize, usize, usize, usize)) {
        if fb.len() >= self.w * self.h {
            self.paint_bg(fb, y0, y1, x0, x1);
        }
    }
}
