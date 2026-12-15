use crate::base::geom::{EDGE_BOTTOM, EDGE_LEFT, EDGE_RIGHT, EDGE_TOP, SHADOW_BLUR, SHADOW_DY, margins};

pub const OPACITY: f32 = 0.88;
pub const RADIUS: f32 = 14.0;
const SHADOW_ALPHA: f32 = 0.55;
const GLASS: f32 = 0.043;
const OUTLINE: f32 = 0.07;
const LINE: f32 = 0.07;
const TITLE_LIGHT: f32 = 0.035;
const TOP_LIGHT: f32 = 0.05;
const STATUS_LIGHT: f32 = 0.02;
pub const TITLE_H: usize = 40;
pub const STATUS_H: usize = 28;
pub const REACH: usize = 32;
pub const TITLE_X0: usize = 114;
pub const TITLE_FROM_RIGHT: usize = 76;
pub const TABS_X0: usize = 76;
pub const TABS_FROM_RIGHT: usize = 106;

const BTN_R: f32 = 6.0;
const BTN_X0: f32 = 20.0;
const BTN_DX: f32 = 20.0;
const BTN_CY: f32 = 19.0;
const GEAR_FROM_RIGHT: f32 = 22.0;
const HOSTS_FROM_RIGHT: f32 = 52.0;
const GROUP_FROM_RIGHT: f32 = 82.0;
const GEAR_HALF: f32 = 14.0;
const SIDE_CX: f32 = 90.0;
const BTN_REST: [f32; 3] = [0.227, 0.227, 0.243];
const BTN_HOT: [[f32; 3]; 3] = [[1.0, 0.373, 0.341], [0.996, 0.737, 0.18], [0.157, 0.784, 0.251]];
const ICON_DIM: [f32; 3] = [0.455, 0.455, 0.490];
const ICON_FG: [f32; 3] = [0.851, 0.851, 0.871];
const EDGE: f32 = 4.0;
pub const EDGE_OUT: usize = 8;
const CORNER: f32 = 18.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hit {
    #[default]
    Client,
    Close,
    Minimize,
    Maximize,
    Settings,
    SideBtn,
    NewGroup,
    Hosts,
    Title,
    Side,
    Prefs,
    Edge(u32),
}

impl Hit {
    pub fn button(self) -> u8 {
        match self {
            Hit::Close => 1,
            Hit::Minimize => 2,
            Hit::Maximize => 3,
            Hit::Settings => 4,
            Hit::SideBtn => 5,
            Hit::NewGroup => 6,
            Hit::Hosts => 7,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ui {
    pub hover: u8,
    pub down: bool,
    pub focused: bool,
    pub maximized: bool,
    pub status: bool,
    pub side: u8,
    pub prefs: bool,
    pub hosts: bool,
}

impl Ui {
    pub const IDLE: Ui = Ui { hover: 0, down: false, focused: true, maximized: false, status: false, side: 1, prefs: false, hosts: false };
}

fn button_center(i: u8) -> (f32, f32) {
    (BTN_X0 + (i - 1) as f32 * BTN_DX, BTN_CY)
}

pub fn hit(x: f32, y: f32, w: u32, h: u32, maximized: bool, side_btn: bool) -> Hit {
    let (w, h) = (w as f32, h as f32);
    if !maximized {
        let mut edges = 0;
        let out = EDGE_OUT as f32;
        if x < -out || y < -out || x >= w + out || y >= h + out {
            return Hit::Client;
        }
        if y < EDGE {
            edges |= EDGE_TOP;
        } else if y >= h - EDGE {
            edges |= EDGE_BOTTOM;
        }
        if x < EDGE {
            edges |= EDGE_LEFT;
        } else if x >= w - EDGE {
            edges |= EDGE_RIGHT;
        }
        if edges & (EDGE_TOP | EDGE_BOTTOM) != 0 && edges & (EDGE_LEFT | EDGE_RIGHT) == 0 {
            if x < CORNER {
                edges |= EDGE_LEFT;
            } else if x >= w - CORNER {
                edges |= EDGE_RIGHT;
            }
        } else if edges & (EDGE_LEFT | EDGE_RIGHT) != 0 && edges & (EDGE_TOP | EDGE_BOTTOM) == 0 {
            if y < CORNER {
                edges |= EDGE_TOP;
            } else if y >= h - CORNER {
                edges |= EDGE_BOTTOM;
            }
        }
        if edges != 0 {
            return Hit::Edge(edges);
        }
    }
    for (i, hit) in [(1, Hit::Close), (2, Hit::Minimize), (3, Hit::Maximize)] {
        let (cx, cy) = button_center(i);
        if (x - cx).hypot(y - cy) <= BTN_R + 3.0 {
            return hit;
        }
    }
    if side_btn && (x - SIDE_CX).abs() <= GEAR_HALF && (y - BTN_CY).abs() <= GEAR_HALF {
        return Hit::SideBtn;
    }
    if (x - (w - GEAR_FROM_RIGHT)).abs() <= GEAR_HALF && (y - BTN_CY).abs() <= GEAR_HALF {
        return Hit::Settings;
    }
    if (x - (w - HOSTS_FROM_RIGHT)).abs() <= GEAR_HALF && (y - BTN_CY).abs() <= GEAR_HALF {
        return Hit::Hosts;
    }
    if !side_btn && (x - (w - GROUP_FROM_RIGHT)).abs() <= GEAR_HALF && (y - BTN_CY).abs() <= GEAR_HALF {
        return Hit::NewGroup;
    }
    if y < TITLE_H as f32 { Hit::Title } else { Hit::Client }
}

#[derive(Clone, Copy)]
struct P {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl P {
    fn white(a: f32) -> P {
        P { r: a, g: a, b: a, a }
    }

    fn black(a: f32) -> P {
        P { r: 0.0, g: 0.0, b: 0.0, a }
    }

    fn over(self, dst: P) -> P {
        let k = 1.0 - self.a;
        P { r: self.r + dst.r * k, g: self.g + dst.g * k, b: self.b + dst.b * k, a: self.a + dst.a * k }
    }

    fn scale(self, k: f32) -> P {
        P { r: self.r * k, g: self.g * k, b: self.b * k, a: self.a * k }
    }
}

fn seg(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - a.0 - dx * t).hypot(py - a.1 - dy * t)
}

fn line(d: f32) -> f32 {
    (0.65 + 0.5 - d).clamp(0.0, 1.0)
}

fn glyph(i: u8, px: f32, py: f32) -> f32 {
    let (cx, cy) = button_center(i);
    let k = 2.2;
    match i {
        1 => line(seg(px, py, (cx - k, cy - k), (cx + k, cy + k))).max(line(seg(px, py, (cx - k, cy + k), (cx + k, cy - k)))),
        2 => line(seg(px, py, (cx - k, cy), (cx + k, cy))),
        _ => {
            let q = 1.75;
            let d = (px - cx).abs().max((py - cy).abs()) - q;
            line(d)
        }
    }
}

fn tint(c: [f32; 3], a: f32) -> P {
    P { r: c[0] * a, g: c[1] * a, b: c[2] * a, a }
}

fn buttons(mut base: P, px: f32, py: f32, ui: &Ui) -> P {
    let group = (1..=3).contains(&ui.hover);
    if px > BTN_X0 + 2.0 * BTN_DX + BTN_R + 2.0 || (py - BTN_CY).abs() > BTN_R + 2.0 {
        return base;
    }
    for i in 1..=3u8 {
        let (cx, cy) = button_center(i);
        let d = (px - cx).hypot(py - cy) - BTN_R;
        if d > 0.5 {
            continue;
        }
        let cov = (0.5 - d).clamp(0.0, 1.0);
        let pressed = ui.down && ui.hover == i;
        let (colour, a) = if group { (BTN_HOT[i as usize - 1], if pressed { 0.72 } else { 1.0 }) } else { (BTN_REST, if ui.focused { 1.0 } else { 0.55 }) };
        base = tint(colour, a * cov).over(base);
        if group {
            base = P::black(glyph(i, px, py) * 0.65).over(base);
        }
    }
    base
}

fn ring(px: f32, py: f32, cx: f32, cy: f32, r: f32, t: f32) -> f32 {
    (t / 2.0 + 0.5 - ((px - cx).hypot(py - cy) - r).abs()).clamp(0.0, 1.0)
}

fn sliders(dx: f32, dy: f32) -> f32 {
    let (x, y) = (dx + 8.0, dy + 8.0);
    let l = |a: (f32, f32), b: (f32, f32)| (0.75 + 0.5 - seg(x, y, a, b)).clamp(0.0, 1.0);
    l((2.5, 4.5), (8.5, 4.5))
        .max(l((11.5, 4.5), (13.5, 4.5)))
        .max(l((2.5, 11.5), (4.5, 11.5)))
        .max(l((7.5, 11.5), (13.5, 11.5)))
        .max(ring(x, y, 10.0, 4.5, 1.5, 1.5))
        .max(ring(x, y, 6.0, 11.5, 1.5, 1.5))
}

fn gear_button(base: P, px: f32, py: f32, wf: f32, ui: &Ui) -> P {
    let (dx, dy) = (px - (wf - GEAR_FROM_RIGHT), py - BTN_CY);
    if dx.abs() > GEAR_HALF + 1.0 || dy.abs() > GEAR_HALF + 1.0 {
        return base;
    }
    let (hovered, on) = (ui.hover == 4, ui.prefs);
    let mut p = base;
    if hovered || on {
        let d = rounded_rect(dx + GEAR_HALF, dy + GEAR_HALF, 2.0 * GEAR_HALF, 2.0 * GEAR_HALF, 8.0);
        p = P::white(if hovered && ui.down { 0.12 } else { 0.07 } * (0.5 - d).clamp(0.0, 1.0)).over(p);
    }
    let (colour, a) = match (hovered || on, ui.focused) {
        (true, _) => (ICON_FG, 1.0),
        (false, true) => (ICON_DIM, 1.0),
        (false, false) => (ICON_DIM, 0.55),
    };
    tint(colour, a * sliders(dx, dy)).over(p)
}

fn sidebar(dx: f32, dy: f32) -> f32 {
    let (x, y) = (dx + 8.0, dy + 8.0);
    let frame = (0.75 + 0.5 - rounded_rect(x - 2.5, y - 3.0, 11.0, 10.0, 2.0).abs()).clamp(0.0, 1.0);
    frame.max((0.75 + 0.5 - seg(x, y, (6.5, 3.0), (6.5, 13.0))).clamp(0.0, 1.0))
}

fn side_button(base: P, px: f32, py: f32, ui: &Ui) -> P {
    let (dx, dy) = (px - SIDE_CX, py - BTN_CY);
    if ui.side == 0 || dx.abs() > GEAR_HALF + 1.0 || dy.abs() > GEAR_HALF + 1.0 {
        return base;
    }
    let (hovered, on) = (ui.hover == 5, ui.side == 2);
    let mut p = base;
    if hovered || on {
        let d = rounded_rect(dx + GEAR_HALF, dy + GEAR_HALF, 2.0 * GEAR_HALF, 2.0 * GEAR_HALF, 8.0);
        p = P::white(if hovered && ui.down { 0.12 } else { 0.07 } * (0.5 - d).clamp(0.0, 1.0)).over(p);
    }
    let (colour, a) = match (hovered || on, ui.focused) {
        (true, _) => (ICON_FG, 1.0),
        (false, true) => (ICON_DIM, 1.0),
        (false, false) => (ICON_DIM, 0.55),
    };
    tint(colour, a * sidebar(dx, dy)).over(p)
}

fn server_icon(dx: f32, dy: f32) -> f32 {
    let (x, y) = (dx + 8.0, dy + 8.0);
    let rack = |top: f32| (0.75 + 0.5 - rounded_rect(x - 2.0, y - top, 12.0, 4.0, 1.2).abs()).clamp(0.0, 1.0);
    let light = |cy: f32| (0.75 + 0.5 - (x - 4.6).hypot(y - cy)).clamp(0.0, 1.0);
    rack(3.0).max(rack(9.0)).max(light(5.0)).max(light(11.0))
}

fn hosts_button(base: P, px: f32, py: f32, wf: f32, ui: &Ui) -> P {
    let (dx, dy) = (px - (wf - HOSTS_FROM_RIGHT), py - BTN_CY);
    if dx.abs() > GEAR_HALF + 1.0 || dy.abs() > GEAR_HALF + 1.0 {
        return base;
    }
    let (hovered, on) = (ui.hover == 7, ui.hosts);
    let mut p = base;
    if hovered || on {
        let d = rounded_rect(dx + GEAR_HALF, dy + GEAR_HALF, 2.0 * GEAR_HALF, 2.0 * GEAR_HALF, 8.0);
        p = P::white(if hovered && ui.down { 0.12 } else { 0.07 } * (0.5 - d).clamp(0.0, 1.0)).over(p);
    }
    let (colour, a) = match (hovered || on, ui.focused) {
        (true, _) => (ICON_FG, 1.0),
        (false, true) => (ICON_DIM, 1.0),
        (false, false) => (ICON_DIM, 0.55),
    };
    tint(colour, a * server_icon(dx, dy)).over(p)
}

fn group_icon(dx: f32, dy: f32) -> f32 {
    let (x, y) = (dx + 8.0, dy + 8.0);
    let l = |a: (f32, f32), b: (f32, f32)| (0.75 + 0.5 - seg(x, y, a, b)).clamp(0.0, 1.0);
    let frame = (0.75 + 0.5 - rounded_rect(x - 2.5, y - 3.5, 11.0, 9.0, 2.0).abs()).clamp(0.0, 1.0);
    frame.max(l((8.0, 6.2), (8.0, 9.8))).max(l((6.2, 8.0), (9.8, 8.0)))
}

fn group_button(base: P, px: f32, py: f32, wf: f32, ui: &Ui) -> P {
    let (dx, dy) = (px - (wf - GROUP_FROM_RIGHT), py - BTN_CY);
    if ui.side != 0 || dx.abs() > GEAR_HALF + 1.0 || dy.abs() > GEAR_HALF + 1.0 {
        return base;
    }
    let hovered = ui.hover == 6;
    let mut p = base;
    if hovered {
        let d = rounded_rect(dx + GEAR_HALF, dy + GEAR_HALF, 2.0 * GEAR_HALF, 2.0 * GEAR_HALF, 8.0);
        p = P::white(if ui.down { 0.12 } else { 0.07 } * (0.5 - d).clamp(0.0, 1.0)).over(p);
    }
    let (colour, a) = match (hovered, ui.focused) {
        (true, _) => (ICON_FG, 1.0),
        (false, true) => (ICON_DIM, 1.0),
        (false, false) => (ICON_DIM, 0.55),
    };
    tint(colour, a * group_icon(dx, dy)).over(p)
}

pub fn rounded_rect(px: f32, py: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = (px - w * 0.5).abs() - (w * 0.5 - r);
    let qy = (py - h * 0.5).abs() - (h * 0.5 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

pub const BLUR_STRIPS: usize = RADIUS as usize * 2 + 1;

pub fn blur_strips(x: i32, y: i32, w: i32, h: i32, radius: i32) -> ([[i32; 4]; BLUR_STRIPS], usize) {
    let mut out = [[0; 4]; BLUR_STRIPS];
    let r = radius.clamp(0, RADIUS as i32).min(h / 2).min(w / 2);
    let mut n = 0;
    for i in 0..r {
        let dy = (r - i) as f32 - 0.5;
        let inset = r - ((r * r) as f32 - dy * dy).max(0.0).sqrt().round() as i32;
        out[n] = [x + inset, y + i, w - 2 * inset, 1];
        out[n + 1] = [x + inset, y + h - 1 - i, w - 2 * inset, 1];
        n += 2;
    }
    out[n] = [x, y + r, w, h - 2 * r];
    (out, n + 1)
}

fn shadow(px: f32, py: f32, w: f32, h: f32) -> f32 {
    let (blur, dy) = (SHADOW_BLUR as f32, SHADOW_DY as f32);
    let d = rounded_rect(px, py - dy, w, h, RADIUS + 4.0);
    let t = ((d + 8.0) / (blur + 8.0)).clamp(0.0, 1.0);
    SHADOW_ALPHA * (1.0 - t) * (1.0 - t) * (1.0 - t)
}

const BODY_EDGE: usize = 2;

pub fn flat_from(y: usize, h: usize, maximized: bool) -> Option<usize> {
    let (ml, mt, mb) = margins(maximized);
    let (wy, wh) = (y as isize - mt as isize, h as isize - (mt + mb) as isize);
    if wy < 0 || wy + REACH as isize >= wh {
        Some(ml + REACH)
    } else if wy < TITLE_H as isize {
        None
    } else {
        Some(ml + BODY_EDGE)
    }
}

pub fn pixel(x: usize, y: usize, w: usize, h: usize, opacity: f32, ui: &Ui) -> u32 {
    let (ml, mt, mb) = margins(ui.maximized);
    let (wf, hf) = ((w - 2 * ml) as f32, (h - mt - mb) as f32);
    let (px, py) = ((x as isize - ml as isize) as f32 + 0.5, (y as isize - mt as isize) as f32 + 0.5);
    let r = if ui.maximized { 0.0 } else { RADIUS };

    let d = rounded_rect(px, py, wf, hf, r);
    let cov = (0.5 - d).clamp(0.0, 1.0);
    let shade = if ui.maximized || cov == 1.0 { 0.0 } else { shadow(px, py, wf, hf) * (1.0 - cov) };
    let q = |c: f32| ((c * 255.0 + 0.5) as u32).min(255);
    if cov == 0.0 {
        return q(shade) << 24;
    }

    let a0 = opacity.clamp(0.0, 1.0);
    let mut p = P { r: GLASS * a0, g: GLASS * a0, b: GLASS * a0, a: a0 };
    if !ui.maximized {
        p = P::white(OUTLINE * (1.5 + d).clamp(0.0, 1.0)).over(p);
        if (1.0..2.0).contains(&py) && d <= -1.0 {
            p = P::white(TOP_LIGHT).over(p);
        }
    }
    if py < TITLE_H as f32 {
        p = P::white(TITLE_LIGHT * (1.0 - py / TITLE_H as f32)).over(p);
        if py >= TITLE_H as f32 - 1.0 {
            p = P::white(LINE).over(p);
        }
    }
    if ui.status && py >= hf - STATUS_H as f32 {
        p = P::white(STATUS_LIGHT).over(p);
        if py < hf - STATUS_H as f32 + 1.0 {
            p = P::white(LINE).over(p);
        }
    }
    p = buttons(p, px, py, ui);
    p = gear_button(p, px, py, wf, ui);
    p = side_button(p, px, py, ui);
    p = group_button(p, px, py, wf, ui);
    p = hosts_button(p, px, py, wf, ui);

    let p = p.scale(cov);
    let a = p.a + shade;
    q(a) << 24 | q(p.r) << 16 | q(p.g) << 8 | q(p.b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn blur_strips_follow_the_rounded_outline() {
        let (x, y, w, h) = (26, 18, 300, 200);
        let (rects, n) = super::blur_strips(x, y, w, h, super::RADIUS as i32);
        assert_eq!(n, super::BLUR_STRIPS);
        let area: i32 = rects[..n].iter().map(|r| r[2] * r[3]).sum();
        let full = w * h;
        let lost = (full - area) as f32;
        let expect = (4.0 - std::f32::consts::PI) * super::RADIUS * super::RADIUS;
        assert!((lost - expect).abs() < expect * 0.12, "lost {lost}, expected about {expect}");
        for r in &rects[..n] {
            assert!(r[0] >= x && r[1] >= y && r[0] + r[2] <= x + w && r[1] + r[3] <= y + h, "{r:?} leaves the window");
            assert!(r[2] > 0 && r[3] > 0);
            assert_eq!(r[0] - x, x + w - (r[0] + r[2]), "{r:?} is not symmetric");
        }
        assert!(rects[0][0] > rects[n - 3][0]);
        let (sq, n) = super::blur_strips(0, 0, 100, 50, 0);
        assert_eq!((n, sq[0]), (1, [0, 0, 100, 50]));
        let (tiny, n) = super::blur_strips(0, 0, 10, 6, super::RADIUS as i32);
        assert!(tiny[..n].iter().all(|r| r[2] > 0 && r[3] >= 0));
    }

    use super::*;

    const UI: Ui = Ui { status: true, ..Ui::IDLE };

    const WIN: (usize, usize) = (800, 600);
    fn buf(ui: &Ui) -> (usize, usize, usize, usize) {
        let (ml, mt, mb) = margins(ui.maximized);
        (WIN.0 + 2 * ml, WIN.1 + mt + mb, ml, mt)
    }
    fn at(x: usize, y: usize, ui: &Ui) -> u32 {
        let (w, h, ml, mt) = buf(ui);
        pixel(x + ml, y + mt, w, h, 0.8, ui)
    }

    #[test]
    fn corners_are_clear_and_the_body_is_not() {
        let (w, h, ..) = buf(&UI);
        assert_eq!(pixel(0, 0, w, h, 0.8, &UI) >> 24, 0);
        assert_eq!(pixel(w - 1, h - 1, w, h, 0.8, &UI) >> 24, 0);
        assert!(at(0, 0, &UI) >> 24 < 60);
        assert!(at(400, 300, &UI) >> 24 > 150);
    }

    #[test]
    fn the_shadow_is_black_falls_downward_and_fades_out_inside_the_margin() {
        let (w, h, ml, mt) = buf(&UI);
        let below = pixel(ml + 400, mt + WIN.1 + 4, w, h, 0.8, &UI);
        let above = pixel(ml + 400, mt - 4, w, h, 0.8, &UI);
        assert_eq!(below & 0x00ff_ffff, 0, "black");
        assert!(below >> 24 > above >> 24, "cast downward");
        for (x, y) in [(ml + 400, 0), (ml + 400, h - 1), (0, mt + 300), (w - 1, mt + 300)] {
            assert_eq!(pixel(x, y, w, h, 0.8, &UI) >> 24, 0, "edge of the buffer at ({x}, {y})");
        }
    }

    #[test]
    fn the_glass_is_one_surface_with_hairlines_between_the_bars_and_the_grid() {
        let body = at(400, 300, &UI);
        for y in [TITLE_H, 100, WIN.1 - STATUS_H - 2] {
            assert_eq!(at(400, y, &UI), body, "row {y}");
        }
        let lum = |p: u32| (p >> 8) & 255;
        assert!(lum(at(400, TITLE_H - 1, &UI)) > lum(at(400, TITLE_H - 3, &UI)));
        assert!(lum(at(400, WIN.1 - STATUS_H, &UI)) > lum(at(400, WIN.1 - STATUS_H + 2, &UI)));
        assert!(lum(at(400, WIN.1 - STATUS_H + 2, &UI)) > lum(body), "the status bar is tinted");
        assert!(lum(at(400, 3, &UI)) > lum(at(400, TITLE_H - 3, &UI)));
        let none = Ui { status: false, ..UI };
        assert_eq!(at(400, WIN.1 - STATUS_H, &none), at(400, 300, &none));
        let edge = at(400, 200, &UI);
        let side = at(0, 300, &UI);
        assert_ne!(side, body);
        assert_eq!(at(WIN.0 - 1, 300, &UI), side);
        assert_eq!(at(1, 300, &UI), body);
        assert_eq!(at(400, WIN.1 - 1, &none), side);
        let _ = edge;
    }

    #[test]
    fn maximized_windows_have_square_corners_and_no_margin() {
        let ui = Ui { maximized: true, ..UI };
        assert_eq!(margins(true), (0, 0, 0));
        assert!(pixel(0, 0, 800, 600, 0.8, &ui) >> 24 > 150);
    }

    #[test]
    fn a_row_is_one_value_between_the_bands_flat_from_gives() {
        let states = [
            UI,
            Ui { status: false, ..UI },
            Ui { focused: false, ..UI },
            Ui { hover: 1, down: true, ..UI },
            Ui { hover: 4, ..UI },
            Ui { prefs: true, ..UI },
            Ui { side: 2, ..UI },
            Ui { hover: 5, down: true, ..UI },
            Ui { side: 0, hover: 6, ..UI },
            Ui { hover: 7, down: true, ..UI },
            Ui { hosts: true, ..UI },
            Ui { maximized: true, ..UI },
        ];
        for ui in states {
            for (ww, wh) in [(420, 300), (421, 263)] {
                let (ml, mt, mb) = margins(ui.maximized);
                let (w, h) = (ww + 2 * ml, wh + mt + mb);
                for y in 0..h {
                    let Some(band) = flat_from(y, h, ui.maximized) else { continue };
                    let fill = pixel(w / 2, y, w, h, 0.8, &ui);
                    for x in band..w.saturating_sub(band) {
                        assert_eq!(pixel(x, y, w, h, 0.8, &ui), fill, "({x}, {y}) of a {ww} x {wh} window, {ui:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn hover_lights_the_button_and_draws_the_glyph() {
        let (cx, cy) = button_center(1);
        let blue = |x: f32, ui: &Ui| at(x as usize, cy as usize, ui) & 255;
        let hover = Ui { hover: 1, ..UI };
        let green = |x: f32, ui: &Ui| at(x as usize, cy as usize, ui) >> 8 & 255;
        assert!(green(cx - 4.0, &hover) > 0 && blue(cx - 4.0, &hover) > blue(cx - 4.0, &UI) / 2);
        assert!(green(cx - 4.0, &hover) > green(cx - 4.0, &UI), "red is a bright colour");
        assert!(green(cx, &hover) < green(cx - 4.0, &hover), "the glyph is darker than the disc");
    }

    #[test]
    fn hit_testing_finds_buttons_title_edges_and_client() {
        let h = |x, y| hit(x, y, 800, 600, false, true);
        assert_eq!(h(20.0, 19.0), Hit::Close);
        assert_eq!(h(40.0, 19.0), Hit::Minimize);
        assert_eq!(h(60.0, 19.0), Hit::Maximize);
        assert_eq!(h(400.0, 19.0), Hit::Title);
        assert_eq!(h(800.0 - 22.0, 19.0), Hit::Settings);
        assert_eq!(h(800.0 - 52.0, 19.0), Hit::Hosts, "the servers' button, 2 px left of the gear");
        assert_eq!(Hit::Hosts.button(), 7);
        assert_eq!(h(800.0 - 80.0, 19.0), Hit::Title, "the new-group button is the tabs' mode's");
        assert_eq!(Hit::Settings.button(), 4);
        assert_eq!(h(800.0 - 22.0, 5.0), Hit::Settings);
        assert_eq!(h(800.0 - 22.0, 34.0), Hit::Title);
        assert_eq!(h(400.0, 39.0), Hit::Title);
        assert_eq!(h(400.0, 40.0), Hit::Client);
        assert_eq!(h(400.0, 300.0), Hit::Client);
        assert_eq!(h(2.0, 300.0), Hit::Edge(EDGE_LEFT));
        assert_eq!(h(400.0, 598.0), Hit::Edge(EDGE_BOTTOM));
        assert_eq!(h(2.0, 2.0), Hit::Edge(EDGE_TOP | EDGE_LEFT));
        assert_eq!(h(790.0, 3.0), Hit::Edge(EDGE_TOP | EDGE_RIGHT));
        assert_eq!(h(797.0, 590.0), Hit::Edge(EDGE_RIGHT | EDGE_BOTTOM));
        assert_eq!(hit(2.0, 300.0, 800, 600, true, false), Hit::Client);
        assert_eq!(hit(SIDE_CX, 19.0, 800, 600, false, true), Hit::SideBtn);
        assert_eq!(hit(SIDE_CX, 19.0, 800, 600, false, false), Hit::Title);
        assert_eq!(Hit::SideBtn.button(), 5);
        assert_eq!(hit(800.0 - 82.0, 19.0, 800, 600, false, false), Hit::NewGroup);
        assert_eq!(hit(800.0 - 82.0, 19.0, 800, 600, false, true), Hit::Title);
        assert_eq!(hit(800.0 - 22.0, 19.0, 800, 600, false, false), Hit::Settings);
        assert_eq!(Hit::NewGroup.button(), 6);
        assert_eq!(h(-5.0, 300.0), Hit::Edge(EDGE_LEFT));
        assert_eq!(h(400.0, 605.0), Hit::Edge(EDGE_BOTTOM));
        assert_eq!(h(-5.0, -5.0), Hit::Edge(EDGE_TOP | EDGE_LEFT));
        assert_eq!(h(-20.0, 300.0), Hit::Client);
    }

    #[test]
    fn the_new_group_button_belongs_to_the_tabs_mode_and_lights_up_on_hover() {
        let lum = |ui: &Ui, x: usize, y: usize| {
            let (ml, mt, mb) = margins(ui.maximized);
            let (bw, bh) = (WIN.0 + 2 * ml, WIN.1 + mt + mb);
            pixel(ml + x, mt + y, bw, bh, 0.88, ui) >> 8 & 255
        };
        let (cx, cy) = (WIN.0 - 82, 19usize);
        let ink = |ui: &Ui| (cx - 8..cx + 8).flat_map(|x| (cy - 8..cy + 8).map(move |y| (x, y))).map(|(x, y)| lum(ui, x, y)).max().unwrap();
        let tabs = Ui { side: 0, ..UI };
        let off = lum(&tabs, 700, 19);
        assert!(ink(&tabs) > off + 40, "the icon is lighter than the glass");
        let hover = Ui { hover: 6, ..tabs };
        assert!(ink(&hover) > ink(&tabs), "hover brightens it");
        assert!(lum(&hover, cx + 12, cy) > lum(&tabs, cx + 12, cy), "and lights a rounded highlight around it");
        assert!(ink(&UI) < off + 20, "not drawn beside the panel");
        assert_eq!(lum(&hover, WIN.0 - 22, 19), lum(&tabs, WIN.0 - 22, 19));
    }

    #[test]
    fn the_settings_button_is_drawn_lights_up_on_hover_and_leaves_the_window_buttons_alone() {
        let lum = |ui: &Ui, x: usize, y: usize| {
            let (ml, mt, mb) = margins(ui.maximized);
            let (bw, bh) = (WIN.0 + 2 * ml, WIN.1 + mt + mb);
            pixel(ml + x, mt + y, bw, bh, 0.88, ui) >> 8 & 255
        };
        let (cx, cy) = (WIN.0 - 22, 19usize);
        let ink = |ui: &Ui| (cx - 8..cx + 8).flat_map(|x| (cy - 8..cy + 8).map(move |y| (x, y))).map(|(x, y)| lum(ui, x, y)).max().unwrap();
        let off = lum(&UI, 700, 19);
        assert!(ink(&UI) > off + 40, "the icon is lighter than the glass");
        let hover = Ui { hover: 4, ..UI };
        assert!(ink(&hover) > ink(&UI), "hover brightens it");
        assert!(lum(&hover, cx + 12, cy) > lum(&UI, cx + 12, cy), "and lights a rounded highlight around it");
        for x in 14..70 {
            assert_eq!(lum(&hover, x, 19), lum(&UI, x, 19), "x = {x}");
        }
        let open = Ui { prefs: true, ..UI };
        assert!(ink(&open) > ink(&UI));
        assert_eq!(ink(&open), ink(&hover));
        assert!(lum(&open, cx + 12, cy) > lum(&UI, cx + 12, cy));
        assert_eq!(Hit::Prefs.button(), 0, "the panel itself is not a button");
    }
}
