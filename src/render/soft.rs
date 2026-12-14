use crate::base::cell::{
    Cell, Glyphs, MAX_TILES, T_BAR, T_BEAM, T_BOX, T_FIRST_GLYPH, T_STRIKE, T_UNDER, pack,
};
use crate::render::chrome::{self, STATUS_H, TITLE_FROM_RIGHT, TITLE_H, TITLE_X0, Ui};
use crate::base::rgb::Rgb;
use crate::{config::Chip, base::i18n::{Str, tr}, base::palette, render::paint::{Paint, WHITE, seg}, base::panes::{self, Rect}};
use crate::config::FontCfg;
use crate::render::font::{Fonts, GlyphTable, UiFont, special_tiles};
use crate::base::cell::{Backend, Fold};
use crate::base::geom;

mod slot;
mod dock;
mod text;
mod pixel;
pub use slot::*;
pub use dock::*;
use text::*;
use pixel::*;

pub const PAD_X: u32 = 22;
const PAD_TOP: u32 = 16;
const PAD_BOTTOM: u32 = 14;

pub struct Soft {
    fonts: Fonts,
    ui_font: Option<std::rc::Rc<UiFont>>,
    glyphs: GlyphTable,
    tiles: Vec<u8>,
    next_tile: u32,
    opacity: f32,
    pub pad: u32,
    pub top: u32,
    pub bottom: u32,
    side: Dock,
    prefs: Dock,
    pub last_full: bool,
    pub title_painted: bool,
    tabs_top: bool,
    ui: Ui,
    title: String,
    place: String,
    status: Status,
    chrome_dirty: bool,
    status_dirty: bool,
    scratch: Vec<u8>,
    pub cursor_color: u32,
    w: usize,
    h: usize,
    rows: usize,
    cols: usize,
    stale: bool,
    restore: Option<Rect>,
    touched: Vec<bool>,
    slots: Vec<Slot>,
    handle: Option<(Rect, bool)>,
    cur: usize,
    folds: Vec<Fold>,
    full: bool,
    shape0: (usize, usize),
    dim: u32,
}

impl Soft {
    pub fn new(cfg: &FontCfg, opacity: f32) -> Self {
        let font_px = cfg.size;
        let mut s = Soft {
            fonts: Fonts::new(cfg),
            ui_font: UiFont::shared(),
            glyphs: GlyphTable::new(),
            tiles: Vec::new(),
            next_tile: T_FIRST_GLYPH,
            opacity,
            pad: PAD_X,
            top: 0,
            bottom: 0,
            side: Dock::default(),
            prefs: Dock::default(),
            last_full: true,
            title_painted: true,
            tabs_top: false,
            ui: Ui::IDLE,
            title: String::new(),
            place: String::new(),
            status: Status::default(),
            chrome_dirty: true,
            status_dirty: true,
            scratch: Vec::new(),
            cursor_color: pack(255, 255, 255, 255),
            w: 0,
            h: 0,
            rows: 0,
            cols: 0,
            stale: true,
            restore: None,
            touched: Vec::new(),
            slots: Vec::new(),
            handle: None,
            cur: 0,
            folds: Vec::new(),
            full: true,
            shape0: (0, 0),
            dim: 255,
        };
        s.set_metrics(font_px);
        s.bake_specials();
        s
    }

    pub fn cell(&self) -> (u32, u32) {
        (self.fonts.cell_w, self.fonts.cell_h)
    }

    pub fn set_font_px(&mut self, px: f32) {
        self.fonts.set_px(px);
        self.reset_tiles(px);
    }

    pub fn set_fonts(&mut self, cfg: &FontCfg) {
        self.fonts = Fonts::new(cfg);
        self.reset_tiles(cfg.size);
    }

    pub fn update_fonts(&mut self, cfg: &FontCfg) {
        if self.fonts.family() == cfg.family.as_deref() {
            self.fonts.reconfigure(cfg);
            self.reset_tiles(cfg.size);
        } else {
            self.set_fonts(cfg);
        }
    }

    pub fn invalidate(&mut self) {
        self.stale = true;
    }

    pub fn restore(&mut self, r: Rect) -> bool {
        let (ww, wh) = self.window();
        let ws = self.workspace(ww as u32, wh as u32);
        let r = Rect::new(r.x, r.y, r.w, r.y2().min(wh as i32) - r.y);
        if r.w <= 0 || r.h <= 0 || r.x < ws.x || r.x2() > ws.x2() || r.y < ws.y {
            return false;
        }
        let framed = self.slots.iter().any(|s| s.framed && s.rect.x < r.x2() && r.x < s.rect.x2() && s.rect.y < r.y2() && r.y < s.rect.y2());
        if framed {
            return false;
        }
        self.restore = Some(self.restore.map_or(r, |o| {
            let (x, y) = (o.x.min(r.x), o.y.min(r.y));
            Rect::new(x, y, o.x2().max(r.x2()) - x, o.y2().max(r.y2()) - y)
        }));
        if self.ui.status && r.y2() > wh as i32 - STATUS_H as i32 {
            self.status_dirty = true;
        }
        true
    }

    pub fn set_opacity(&mut self, opacity: f32) {
        if opacity != self.opacity {
            self.opacity = opacity;
            self.stale = true;
        }
    }

    fn set_metrics(&mut self, _px: f32) {
        self.pad = PAD_X;
        self.top = TITLE_H as u32 + PAD_TOP;
        let below = if self.ui.status { STATUS_H as u32 + PAD_TOP } else { PAD_BOTTOM };
        self.bottom = below + (COMPOSER_GAP + self.chips_gap()) as u32;
    }

    fn reset_tiles(&mut self, px: f32) {
        self.glyphs.clear();
        self.next_tile = T_FIRST_GLYPH;
        self.set_metrics(px);
        self.tiles.clear();
        self.stale = true;
        self.bake_specials();
    }

    pub fn set_ui(&mut self, ui: Ui) {
        if ui == self.ui {
            return;
        }
        if ui.maximized != self.ui.maximized || ui.status != self.ui.status {
            self.stale = true;
        } else {
            self.chrome_dirty = true;
            self.status_dirty = true;
        }
        let status_changed = ui.status != self.ui.status;
        self.ui = ui;
        if status_changed {
            self.set_metrics(self.fonts.px);
        }
    }

    pub fn set_status(&mut self, shell: &str, branch: &str, cols: usize, rows: usize) {
        let new = Status { shell: shell.to_string(), branch: branch.to_string(), cols, rows };
        if new != self.status {
            self.status = new;
            self.status_dirty = true;
        }
    }

    pub fn set_title(&mut self, name: &str, place: &str) {
        if (name, place) != (self.title.as_str(), self.place.as_str()) {
            self.title.clear();
            self.title.push_str(name);
            self.place.clear();
            self.place.push_str(place);
            self.chrome_dirty = true;
        }
    }

    fn bake_specials(&mut self) {
        let f = &self.fonts;
        for data in special_tiles(f.cell_w, f.cell_h, f.px, f.ascent) {
            self.tiles.extend(data.iter().flat_map(|&c| [c, c, c]));
        }
    }

    pub fn begin_frame(&mut self, fb: &mut [u32], w: usize, h: usize, rows: usize, cols: usize, fold: &Fold) -> bool {
        if self.cur == 0 {
            let dim = std::mem::replace(&mut self.dim, 255);
            let full = self.stale || (self.w, self.h, self.shape0) != (w, h, (rows, cols));
            let (ox, oy) = self.origin();
            if full {
                self.stale = false;
                self.restore = None;
                (self.w, self.h, self.shape0) = (w, h, (rows, cols));
                self.paint_bg(fb, 0, h, 0, w);
                self.paint_title(fb);
                self.paint_status(fb);
                self.paint_handle(fb);
            } else if fb.len() >= self.w * self.h {
                if let Some(r) = self.restore.take() {
                    self.paint_bg(fb, oy + r.y as usize, oy + r.y2() as usize, ox + r.x as usize, ox + r.x2() as usize);
                }
                if self.chrome_dirty {
                    self.paint_bg(fb, oy, oy + TITLE_H, ox, self.w - ox);
                    self.paint_title(fb);
                }
                if self.status_dirty && self.ui.status {
                    let (_, wh) = self.window();
                    self.paint_bg(fb, oy + wh - STATUS_H, oy + wh, ox, self.w - ox);
                    self.paint_status(fb);
                }
            }
            self.title_painted = full || self.chrome_dirty;
            self.chrome_dirty = false;
            self.status_dirty = false;
            self.last_full = full;
            self.full = full;
            self.dim = dim;
        }
        (self.rows, self.cols) = (rows, cols);
        if self.folds.len() <= self.cur {
            self.folds.resize(self.cur + 1, Fold::default());
        }
        self.folds[self.cur] = *fold;
        self.touched.clear();
        self.touched.resize(rows, self.full);
        if self.full && fb.len() >= self.w * self.h {
            let slot = self.slot(self.cur);
            if slot.framed {
                self.paint_frame(fb, &slot);
            }
        }
        self.full
    }

    pub fn paint_rows(&mut self, fb: &mut [u32], first: usize, count: usize, cells: &[Cell]) {
        if first + count > self.rows || fb.len() < self.w * self.h {
            return;
        }
        let slot = self.slot(self.cur);
        let g = self.grid_of(&slot);
        let f = self.fold_of(self.cur, self.rows);
        let edge = if slot.framed { 2 } else { 0 };
        let (ox, oy) = self.origin();
        let (x0, x1) = (ox + (slot.rect.x + edge).max(0) as usize, ox + (slot.rect.x2() - edge).max(0) as usize);
        let top = oy as i32 + g.y;
        for (n, cells) in cells.chunks_exact(self.cols).enumerate() {
            let r = first + n;
            if let Some(t) = self.touched.get_mut(r) {
                *t = true;
            }
            let (b0, b1) = self.band(&f, r);
            self.paint_bg(fb, (top + b0).max(0) as usize, (top + b1).max(0) as usize, x0, x1);
            if f.docked() && r == f.split {
                self.paint_composer_line(fb, &slot, g.y + b0 + COMPOSER_LINE_Y);
            }
            self.paint_cells_at(fb, ox + g.x.max(0) as usize, (top + self.cells_top(&f, r)).max(0) as usize, cells);
        }
    }

    pub fn origin(&self) -> (usize, usize) {
        let (ml, mt, _) = geom::margins(self.ui.maximized);
        (ml, mt)
    }

    pub fn row_repainted(&self, row: usize) -> bool {
        self.touched.get(row).copied().unwrap_or(false)
    }

    pub fn fb_size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    pub fn window(&self) -> (usize, usize) {
        let (ml, mt, mb) = geom::margins(self.ui.maximized);
        (self.w.saturating_sub(2 * ml), self.h.saturating_sub(mt + mb))
    }

}

impl Glyphs for Soft {
    fn glyph(&mut self, c: char, bold: bool, wide: bool) -> u32 {
        use crate::base::cell::T_BLANK;
        if c == ' ' || c == '\0' {
            return T_BLANK;
        }
        let style = bold as u8 | (wide as u8) << 1;
        let baked = self.glyphs.get(c, style);
        if baked != 0 {
            return baked;
        }
        let need = if wide { 2 } else { 1 };
        if self.next_tile + need > MAX_TILES {
            return T_BLANK;
        }
        let tile = self.next_tile;
        self.next_tile += need;
        let mut bmp = Vec::new();
        self.fonts.raster_into(&mut bmp, &self.fonts.grid(), c, bold, wide);
        let (cw, ch) = (self.fonts.cell_w as usize, self.fonts.cell_h as usize);
        if wide {
            for half in 0..2 {
                for y in 0..ch {
                    let from = (y * cw * 2 + half * cw) * 3;
                    self.tiles.extend_from_slice(&bmp[from..from + cw * 3]);
                }
            }
        } else {
            self.tiles.extend_from_slice(&bmp);
        }
        debug_assert_eq!(self.tiles.len(), self.next_tile as usize * cw * ch * 3);
        self.glyphs.set(c, style, tile);
        tile
    }
}

#[derive(Clone, Copy)]
pub struct Pen {
    pub px: f32,
    pub c: Rgb,
    pub a: f32,
    pub weight: u16,
}

pub struct Target<'a> {
    pub soft: &'a mut Soft,
    pub fb: &'a mut [u32],
    pub w: usize,
    pub h: usize,
}

impl Glyphs for Target<'_> {
    fn glyph(&mut self, c: char, bold: bool, wide: bool) -> u32 {
        self.soft.glyph(c, bold, wide)
    }
}

impl Backend for Target<'_> {
    fn begin_frame(&mut self, rows: usize, cols: usize, fold: &Fold) -> bool {
        self.soft.begin_frame(self.fb, self.w, self.h, rows, cols, fold)
    }

    fn put_rows(&mut self, first: usize, count: usize, cells: &[Cell]) {
        self.soft.paint_rows(self.fb, first, count, cells);
    }

    fn docks(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
