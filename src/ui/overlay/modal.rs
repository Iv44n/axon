use super::*;

#[derive(Clone, Copy, Debug)]
pub struct Fade {
    pub(super) t: f32,
    pub(super) clock: Option<Instant>,
    pub(super) secs: f32,
}

impl Fade {
    pub const fn rising(secs: f32) -> Fade {
        Fade { t: 0.0, clock: None, secs }
    }

    pub const fn full() -> Fade {
        Fade { t: 1.0, clock: None, secs: 0.0 }
    }

    pub fn step(&mut self, now: Instant) -> bool {
        let dt = self.clock.map_or(0.0, |c| now.saturating_duration_since(c).as_secs_f32());
        self.clock = Some(now);
        self.t = if self.secs > 0.0 { (self.t + dt / self.secs).min(1.0) } else { 1.0 };
        self.t < 1.0
    }

    pub fn animating(&self) -> bool {
        self.t < 1.0
    }

    pub fn value(&self) -> f32 {
        ease(self.t)
    }
}

pub fn fill(p: &mut Paint, x: i32, y: i32, w: i32, h: i32, c: [f32; 3], a: f32) {
    let a = (a * p.fade).clamp(0.0, 1.0);
    if a <= 0.0 || w <= 0 || h <= 0 {
        return;
    }
    let (x0, y0) = ((x + p.ox).max(0), (y + p.oy).max(0));
    let (x1, y1) = ((x + p.ox + w).min(p.w as i32), (y + p.oy + h).min(p.h as i32));
    if x0 >= x1 || y0 >= y1 || p.fb.len() < p.w * p.h {
        return;
    }
    let ch = |v: f32| (v * 255.0 + 0.5) as u32;
    let src = 0xff00_0000 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2]);
    let w = p.w;
    if a >= 0.998 {
        for y in y0..y1 {
            p.fb[y as usize * w + x0 as usize..y as usize * w + x1 as usize].fill(src);
        }
        return;
    }
    let (k, inv) = ((a * 256.0 + 0.5) as u32, 256 - (a * 256.0 + 0.5) as u32);
    let (rb, ag) = ((src & 0x00ff_00ff) * k, ((src >> 8) & 0x00ff_00ff) * k);
    for y in y0..y1 {
        for px in &mut p.fb[y as usize * w + x0 as usize..y as usize * w + x1 as usize] {
            let d = *px;
            let o_rb = ((rb + (d & 0x00ff_00ff) * inv) >> 8) & 0x00ff_00ff;
            let o_ag = ((ag + ((d >> 8) & 0x00ff_00ff) * inv) >> 8) & 0x00ff_00ff;
            *px = o_rb | o_ag << 8;
        }
    }
}

pub(super) const SCRIM_A: f32 = 0.78;

pub fn scrim(p: &mut Paint, g: Geo) {
    let r = if g.square { 0.0 } else { chrome::RADIUS };
    let (ww, wh) = (g.w as f32, g.h as f32);
    let top = TITLE_H as i32;
    let edge = (g.h - r.ceil() as i32).max(top);
    fill(p, 0, top, g.w, edge - top, SCRIM, SCRIM_A);
    p.shape((0, edge, g.w, g.h), SCRIM, SCRIM_A, &|x, y| if y < wh - r { 1.0 } else { (0.5 - chrome::rounded_rect(x, y, ww, wh, r)).clamp(0.0, 1.0) });
}

#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub reach: f32,
    pub dy: f32,
    pub a: f32,
}

pub const SHADOW_CARD: Shadow = Shadow { reach: 30.0, dy: 8.0, a: 0.45 };

pub const SHADOW_POP: Shadow = Shadow { reach: 18.0, dy: 8.0, a: 0.45 };

pub fn card(p: &mut Paint, (x, y, w, h): Rect, radius: f32, fill_c: [f32; 3], outline: f32, sh: Shadow) {
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let r = radius.ceil() as i32;
    let reach = sh.reach as i32;
    let shadow = |px: f32, py: f32| {
        let d = chrome::rounded_rect(px - fx, py - fy - sh.dy, fw, fh, radius);
        let t = ((d + 6.0) / sh.reach).clamp(0.0, 1.0);
        (1.0 - t).powi(3) * (0.5 + 0.5 * (d / 6.0).clamp(0.0, 1.0)).min(1.0)
    };
    let body = |px: f32, py: f32| (0.5 - chrome::rounded_rect(px - fx, py - fy, fw, fh, radius)).clamp(0.0, 1.0);
    let line = |px: f32, py: f32| {
        let d = chrome::rounded_rect(px - fx, py - fy, fw, fh, radius);
        (0.5 - d).clamp(0.0, 1.0) * (1.5 + d).clamp(0.0, 1.0)
    };
    let (sx0, sy0, sx1, sy1) = (x - reach, y - reach + 8, x + w + reach, y + h + reach + sh.dy as i32 + 8);
    if w < 2 * r + 2 || h < 2 * r + 2 {
        p.shape((sx0, sy0, sx1, sy1), BLACK, sh.a, &shadow);
        p.shape((x, y, x + w, y + h), fill_c, 1.0, &body);
        p.shape((x, y, x + w, y + h), WHITE, outline, &line);
    } else {
        p.shape((sx0, sy0, sx1, y + r), BLACK, sh.a, &shadow);
        p.shape((sx0, y + r, x + r, y + h - r), BLACK, sh.a, &shadow);
        p.shape((x + w - r, y + r, sx1, y + h - r), BLACK, sh.a, &shadow);
        p.shape((sx0, y + h - r, sx1, sy1), BLACK, sh.a, &shadow);
        fill(p, x + r, y, w - 2 * r, h, fill_c, 1.0);
        fill(p, x, y + r, r, h - 2 * r, fill_c, 1.0);
        fill(p, x + w - r, y + r, r, h - 2 * r, fill_c, 1.0);
        for (cx, cy) in [(x, y), (x + w - r, y), (x, y + h - r), (x + w - r, y + h - r)] {
            p.shape((cx, cy, cx + r, cy + r), fill_c, 1.0, &body);
        }
        p.shape((x, y, x + w, y + r), WHITE, outline, &line);
        p.shape((x, y + h - r, x + w, y + h), WHITE, outline, &line);
        p.shape((x, y + r, x + 2, y + h - r), WHITE, outline, &line);
        p.shape((x + w - 2, y + r, x + w, y + h - r), WHITE, outline, &line);
    }
    p.shape((x, y, x + w, y + 2), WHITE, 0.05, &|px, py| if py - fy >= 1.0 { body(px, py + 1.0) } else { 0.0 });
}

pub fn ring(p: &mut Paint, (x, y, w, h): Rect, radius: f32, width: f32, c: [f32; 3], a: f32) {
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let m = width.ceil() as i32 + 1;
    p.shape((x - m, y - m, x + w + m, y + h + m), c, a, &|px, py| {
        let d = chrome::rounded_rect(px - fx, py - fy, fw, fh, radius);
        (0.5 - (d - width)).clamp(0.0, 1.0) * (d + 0.5).clamp(0.0, 1.0)
    });
}

#[derive(Clone, Copy, Debug)]
pub struct Modal {
    pub fade: Fade,
    pub w: i32,
    pub h: i32,
    pub top: Option<i32>,
}

pub const EDGE: i32 = 16;

pub(super) const RISE: f32 = 6.0;

pub(super) const CARD_RADIUS: f32 = 16.0;

impl Modal {
    pub fn new(w: i32, h: i32) -> Modal {
        Modal { fade: Fade::rising(0.14), w, h, top: None }
    }

    pub fn at_top(mut self, y: i32) -> Modal {
        self.top = Some(y);
        self
    }

    pub fn rect(&self, g: Geo) -> Rect {
        let w = self.w.min(g.w - 2 * EDGE).max(0);
        let (min_y, max_y) = (TITLE_H as i32 + 8, g.h - EDGE);
        let h = self.h.min(max_y - min_y).max(0);
        let y = match self.top {
            Some(t) => t.clamp(min_y, (max_y - h).max(min_y)),
            None => (TITLE_H as i32 + (g.h - TITLE_H as i32 - h) / 2).clamp(min_y, (max_y - h).max(min_y)),
        };
        ((g.w - w) / 2, y, w, h.min(max_y - y).max(0))
    }

    pub fn contains(&self, g: Geo, x: f32, y: f32) -> bool {
        inside(self.rect(g), x, y)
    }

    pub fn paint(&self, p: &mut Paint, g: Geo) -> Rect {
        let e = self.fade.value();
        p.fade = e;
        scrim(p, g);
        let (x, y, w, h) = self.rect(g);
        let r = (x, y + ((1.0 - e) * RISE).round() as i32, w, h);
        card(p, r, CARD_RADIUS, CARD, 0.10, SHADOW_CARD);
        r
    }
}
