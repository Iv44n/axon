use crate::{
    base::agent::{Agent, State},
    render::chrome::rounded_rect,
    config::Chip,
    base::geom::mix3,
    base::palette,
    render::paint::{Paint, WHITE, seg},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Search,
    Plus,
    Group,
    Split,
    Panel,
    Grid,
    Lines,
    Gear,
    Cross,
    Prompt,
    Check,
    Up,
    Down,
    Enter,
    Host,
    Open,
    Pencil,
    Back,
}

impl Icon {
    #[cfg(test)]
    pub const ALL: [Icon; 18] = [
        Icon::Search,
        Icon::Plus,
        Icon::Group,
        Icon::Split,
        Icon::Panel,
        Icon::Grid,
        Icon::Lines,
        Icon::Gear,
        Icon::Cross,
        Icon::Prompt,
        Icon::Check,
        Icon::Up,
        Icon::Down,
        Icon::Enter,
        Icon::Host,
        Icon::Open,
        Icon::Pencil,
        Icon::Back,
    ];
}

pub fn dist_poly(px: f32, py: f32, pts: &[(f32, f32)], closed: bool) -> f32 {
    let n = pts.len();
    let segs = if closed { n } else { n - 1 };
    (0..segs).map(|i| seg(px, py, pts[i], pts[(i + 1) % n])).fold(f32::MAX, f32::min)
}

fn coverage(icon: Icon, x: f32, y: f32, u: f32, t: f32) -> f32 {
    let stroke = |d: f32| ((t / 2.0 + 0.5 / u - d.abs()) * u).clamp(0.0, 1.0);
    let poly = |pts: &[(f32, f32)]| stroke(dist_poly(x, y, pts, false));
    let circle = |cx: f32, cy: f32, r: f32| stroke((x - cx).hypot(y - cy) - r);
    let rect = |rx: f32, ry: f32, w: f32, h: f32, r: f32| stroke(rounded_rect(x - rx, y - ry, w, h, r));
    match icon {
        Icon::Search => circle(7.0, 7.0, 4.0).max(poly(&[(10.0, 10.0), (13.0, 13.0)])),
        Icon::Plus => poly(&[(8.0, 3.5), (8.0, 12.5)]).max(poly(&[(3.5, 8.0), (12.5, 8.0)])),
        Icon::Group => rect(2.5, 3.5, 11.0, 9.0, 2.0).max(poly(&[(8.0, 6.2), (8.0, 9.8)])).max(poly(&[(6.2, 8.0), (9.8, 8.0)])),
        Icon::Split => rect(2.5, 3.0, 11.0, 10.0, 2.0).max(poly(&[(8.0, 3.0), (8.0, 13.0)])),
        Icon::Panel => rect(2.5, 3.0, 11.0, 10.0, 2.0).max(poly(&[(6.5, 3.0), (6.5, 13.0)])),
        Icon::Grid => rect(2.5, 2.5, 4.6, 4.6, 1.2).max(rect(8.9, 2.5, 4.6, 4.6, 1.2)).max(rect(2.5, 8.9, 4.6, 4.6, 1.2)).max(rect(8.9, 8.9, 4.6, 4.6, 1.2)),
        Icon::Lines => poly(&[(3.5, 3.5), (12.5, 3.5)]).max(poly(&[(3.5, 6.5), (12.5, 6.5)])).max(poly(&[(3.5, 9.5), (9.5, 9.5)])).max(poly(&[(3.5, 12.5), (7.5, 12.5)])),
        Icon::Gear => poly(&[(2.5, 4.5), (8.5, 4.5)])
            .max(poly(&[(11.5, 4.5), (13.5, 4.5)]))
            .max(poly(&[(2.5, 11.5), (4.5, 11.5)]))
            .max(poly(&[(7.5, 11.5), (13.5, 11.5)]))
            .max(circle(10.0, 4.5, 1.5))
            .max(circle(6.0, 11.5, 1.5)),
        Icon::Cross => poly(&[(4.0, 4.0), (12.0, 12.0)]).max(poly(&[(12.0, 4.0), (4.0, 12.0)])),
        Icon::Prompt => poly(&[(4.5, 5.0), (8.0, 8.0), (4.5, 11.0)]).max(poly(&[(9.0, 11.5), (12.0, 11.5)])),
        Icon::Check => poly(&[(3.5, 8.5), (6.5, 11.5), (12.5, 4.5)]),
        Icon::Up => poly(&[(8.0, 12.5), (8.0, 3.5)]).max(poly(&[(4.5, 7.0), (8.0, 3.5), (11.5, 7.0)])),
        Icon::Down => poly(&[(8.0, 3.5), (8.0, 12.5)]).max(poly(&[(4.5, 9.0), (8.0, 12.5), (11.5, 9.0)])),
        Icon::Enter => poly(&[(12.5, 4.0), (12.5, 9.0), (4.0, 9.0)]).max(poly(&[(7.0, 6.0), (4.0, 9.0), (7.0, 12.0)])),
        Icon::Host => rect(2.0, 3.0, 12.0, 4.0, 1.2).max(rect(2.0, 9.0, 12.0, 4.0, 1.2)).max(poly(&[(4.6, 5.0), (4.61, 5.0)])).max(poly(&[(4.6, 11.0), (4.61, 11.0)])),
        Icon::Open => poly(&[(9.0, 3.0), (13.0, 3.0), (13.0, 7.0)]).max(poly(&[(13.0, 3.0), (7.5, 8.5)])).max(poly(&[
            (7.0, 4.0),
            (4.5, 4.0),
            (3.44, 4.44),
            (3.0, 5.5),
            (3.0, 11.5),
            (3.44, 12.56),
            (4.5, 13.0),
            (10.5, 13.0),
            (11.56, 12.56),
            (12.0, 11.5),
            (12.0, 9.0),
        ])),
        Icon::Pencil => poly(&[(3.0, 13.0), (3.7, 10.0), (10.5, 3.2), (11.5, 2.79), (12.5, 3.2), (12.91, 4.2), (12.5, 5.2), (5.7, 12.0), (3.0, 13.0)]),
        Icon::Back => poly(&[(10.0, 4.0), (6.0, 8.0), (10.0, 12.0)]),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint(p: &mut Paint, icon: Icon, cx: f32, cy: f32, size: f32, t: f32, c: [f32; 3], a: f32) {
    let u = size / 16.0;
    let r = size / 2.0 + 1.0;
    let (x0, y0) = ((cx - r).floor() as i32, (cy - r).floor() as i32);
    let (x1, y1) = ((cx + r).ceil() as i32 + 1, (cy + r).ceil() as i32 + 1);
    p.shape(x0, y0, x1, y1, c, a, &|px, py| coverage(icon, (px - cx) / u + 8.0, (py - cy) / u + 8.0, u, t));
}

const CLAUDE: [(f32, f32); 90] = [
    (-0.304, 0.165), (-0.106, 0.055), (-0.106, 0.040), (-0.455, 0.025), (-0.478, 0.020), (-0.499, -0.010),
    (-0.497, -0.025), (-0.477, -0.038), (-0.104, -0.009), (-0.102, -0.016), (-0.110, -0.024), (-0.316, -0.160),
    (-0.401, -0.221), (-0.416, -0.241), (-0.422, -0.283), (-0.396, -0.313), (-0.350, -0.308), (-0.115, -0.128),
    (-0.108, -0.132), (-0.169, -0.250), (-0.257, -0.397), (-0.268, -0.453), (-0.238, -0.495), (-0.220, -0.500),
    (-0.178, -0.494), (-0.162, -0.480), (-0.095, -0.327), (-0.009, -0.163), (0.003, -0.119), (0.010, -0.119),
    (0.039, -0.427), (0.054, -0.465), (0.084, -0.485), (0.111, -0.474), (0.130, -0.445), (0.076, -0.147),
    (0.084, -0.147), (0.094, -0.158), (0.205, -0.298), (0.270, -0.370), (0.293, -0.388), (0.336, -0.388),
    (0.368, -0.341), (0.353, -0.292), (0.219, -0.118), (0.187, -0.061), (0.198, -0.057), (0.458, -0.107),
    (0.493, -0.091), (0.496, -0.075), (0.483, -0.041), (0.160, 0.033), (0.225, 0.042), (0.448, 0.054), (0.481, 0.074),
    (0.499, 0.101), (0.496, 0.121), (0.446, 0.147), (0.164, 0.080), (0.156, 0.084), (0.390, 0.301), (0.395, 0.325),
    (0.382, 0.345), (0.368, 0.343), (0.156, 0.175), (0.272, 0.356), (0.277, 0.401), (0.269, 0.415), (0.244, 0.425),
    (0.216, 0.419), (0.098, 0.249), (0.051, 0.167), (0.046, 0.171), (0.018, 0.473), (0.004, 0.488), (-0.025, 0.500),
    (-0.050, 0.480), (-0.064, 0.450), (-0.002, 0.137), (-0.009, 0.137), (-0.160, 0.343), (-0.231, 0.419),
    (-0.248, 0.426), (-0.278, 0.411), (-0.275, 0.383), (-0.061, 0.102), (-0.327, 0.274), (-0.374, 0.280),
    (-0.395, 0.260), (-0.393, 0.230),
];
const CODEX: [(f32, f32); 48] = [
    (-0.163, -0.481), (-0.093, -0.499), (-0.026, -0.497), (0.052, -0.471), (0.114, -0.426), (0.192, -0.434),
    (0.276, -0.415), (0.325, -0.389), (0.368, -0.351), (0.402, -0.305), (0.424, -0.252), (0.434, -0.180),
    (0.427, -0.113), (0.473, -0.047), (0.497, 0.025), (0.498, 0.096), (0.481, 0.162), (0.454, 0.212), (0.418, 0.253),
    (0.374, 0.286), (0.312, 0.313), (0.283, 0.378), (0.239, 0.432), (0.191, 0.467), (0.138, 0.490), (0.079, 0.500),
    (0.015, 0.495), (-0.052, 0.472), (-0.115, 0.426), (-0.199, 0.433), (-0.280, 0.414), (-0.331, 0.385),
    (-0.368, 0.351), (-0.403, 0.304), (-0.424, 0.253), (-0.435, 0.182), (-0.427, 0.115), (-0.472, 0.052),
    (-0.497, -0.020), (-0.499, -0.084), (-0.488, -0.145), (-0.463, -0.198), (-0.429, -0.243), (-0.373, -0.286),
    (-0.313, -0.312), (-0.290, -0.367), (-0.255, -0.416), (-0.213, -0.454),
];
const CODEX_CHEVRON: [(f32, f32); 10] = [
    (0.030, 0.106), (0.008, 0.116), (-0.003, 0.140), (0.004, 0.163), (0.027, 0.176), (0.239, 0.177), (0.259, 0.167),
    (0.269, 0.148), (0.263, 0.121), (0.240, 0.107),
];
const CODEX_BAR: [(f32, f32); 14] = [
    (-0.197, -0.154), (-0.213, -0.168), (-0.235, -0.170), (-0.253, -0.159), (-0.262, -0.139), (-0.258, -0.119),
    (-0.187, 0.005), (-0.262, 0.133), (-0.256, 0.162), (-0.231, 0.177), (-0.213, 0.174), (-0.198, 0.162),
    (-0.111, 0.009), (-0.115, -0.011),
];
const ANTIGRAVITY: [(f32, f32); 40] = [
    (0.406, 0.440), (0.440, 0.456), (0.480, 0.457), (0.498, 0.442), (0.497, 0.415), (0.429, 0.331), (0.365, 0.217),
    (0.316, 0.084), (0.215, -0.255), (0.163, -0.361), (0.131, -0.403), (0.094, -0.434), (0.051, -0.454),
    (0.002, -0.461), (-0.048, -0.454), (-0.091, -0.434), (-0.128, -0.403), (-0.160, -0.361), (-0.187, -0.311),
    (-0.233, -0.192), (-0.313, 0.084), (-0.362, 0.217), (-0.426, 0.331), (-0.490, 0.406), (-0.500, 0.428),
    (-0.498, 0.445), (-0.479, 0.459), (-0.437, 0.457), (-0.414, 0.447), (-0.365, 0.411), (-0.277, 0.315),
    (-0.138, 0.099), (-0.092, 0.060), (-0.065, 0.046), (0.002, 0.035), (0.068, 0.046), (0.096, 0.060), (0.142, 0.099),
    (0.306, 0.348), (0.368, 0.411),
];

const ANTIGRAVITY_H: f32 = 0.9215;

const SUB: usize = 8;
const CROSS: usize = 48;
const ROW: usize = 64;

#[allow(clippy::too_many_arguments)]
fn fill(p: &mut Paint, contours: &[&[(f32, f32)]], cx: f32, cy: f32, size: f32, alpha: f32, cut: Option<(f32, f32, f32)>, ink: &dyn Fn(f32, f32) -> [f32; 3]) {
    let half = size / 2.0;
    let (x0, y0) = ((cx - half).floor() as i32 - 1, (cy - half).floor() as i32 - 1);
    let (x1, y1) = ((cx + half).ceil() as i32 + 1, (cy + half).ceil() as i32 + 1);
    let w = ((x1 - x0) as usize).min(ROW);
    for py in y0..y1 {
        let mut row = [0f32; ROW];
        for s in 0..SUB {
            let v = (py as f32 + (s as f32 + 0.5) / SUB as f32 - cy) / size;
            let mut cross = [(0f32, 0i8); CROSS];
            let mut n = 0;
            for c in contours {
                for (k, &a) in c.iter().enumerate() {
                    let b = c[(k + 1) % c.len()];
                    if (a.1 <= v) != (b.1 <= v) && n < CROSS {
                        let x = a.0 + (v - a.1) * (b.0 - a.0) / (b.1 - a.1);
                        cross[n] = (cx + x * size - x0 as f32, if b.1 > a.1 { 1 } else { -1 });
                        n += 1;
                    }
                }
            }
            let cross = &mut cross[..n];
            for k in 1..n {
                let mut m = k;
                while m > 0 && cross[m - 1].0 > cross[m].0 {
                    cross.swap(m - 1, m);
                    m -= 1;
                }
            }
            let mut wind = 0;
            for k in 0..n.saturating_sub(1) {
                wind += cross[k].1 as i32;
                if wind != 0 {
                    span(&mut row[..w], cross[k].0, cross[k + 1].0, 1.0 / SUB as f32);
                }
            }
        }
        for (i, &c) in row[..w].iter().enumerate() {
            if c > 0.0 {
                let x = x0 + i as i32;
                let (fx, fy) = (x as f32 + 0.5, py as f32 + 0.5);
                let kept = cut.map_or(1.0, |(bx, by, r)| ((fx - bx).hypot(fy - by) - r).clamp(0.0, 1.0));
                p.put(x, py, ink((fx - cx) / size, (fy - cy) / size), alpha * c.min(1.0).powf(0.8) * kept);
            }
        }
    }
}

fn span(row: &mut [f32], a: f32, b: f32, k: f32) {
    let (a, b) = (a.max(0.0), b.min(row.len() as f32));
    if a >= b {
        return;
    }
    for (i, px) in row.iter_mut().enumerate().take(b.ceil() as usize).skip(a as usize) {
        let over = b.min(i as f32 + 1.0) - a.max(i as f32);
        if over > 0.0 {
            *px += over * k;
        }
    }
}

fn codex_ink(v: f32) -> [f32; 3] {
    let [top, mid, foot] = palette::CODEX.map(palette::unit);
    let t = (v + 0.5).clamp(0.0, 1.0) * 2.0;
    if t < 1.0 { mix3(top, mid, t) } else { mix3(mid, foot, t - 1.0) }
}

fn antigravity_ink(u: f32, v: f32) -> [f32; 3] {
    let last = (palette::ANTIGRAVITY.len() - 1) as f32;
    let fx = ((u + 0.5) * last).clamp(0.0, last);
    let fy = ((v / ANTIGRAVITY_H + 0.5) * last).clamp(0.0, last);
    let (i, j) = ((fx as usize).min(palette::ANTIGRAVITY.len() - 2), (fy as usize).min(palette::ANTIGRAVITY.len() - 2));
    let at = |j: usize, i: usize| palette::unit(palette::ANTIGRAVITY[j][i]);
    let (tx, ty) = (fx - i as f32, fy - j as f32);
    mix3(mix3(at(j, i), at(j, i + 1), tx), mix3(at(j + 1, i), at(j + 1, i + 1), tx), ty)
}

pub const WORKING_ALPHA: f32 = 0.4;

fn waiting_dot(size: f32) -> (f32, f32, f32) {
    (size * 0.34, size * 0.17, (size * 0.09).max(1.2))
}

#[allow(clippy::too_many_arguments)]
pub fn agent(p: &mut Paint, agent: Agent, state: State, cx: f32, cy: f32, size: f32, alpha: f32) {
    let (off, r, gap) = waiting_dot(size);
    let (dot, alpha) = match state {
        State::Waiting => (Some((cx + off, cy + off)), alpha),
        State::Working => (None, alpha * WORKING_ALPHA),
        State::Unknown => (None, alpha),
    };
    let cut = dot.map(|(x, y)| (x, y, r + gap));
    match agent {
        Agent::Claude => {
            let c = palette::unit(palette::CLAUDE);
            fill(p, &[&CLAUDE], cx, cy, size, alpha, cut, &|_, _| c);
        }
        Agent::Codex => {
            fill(p, &[&CODEX], cx, cy, size, alpha, cut, &|_, v| codex_ink(v));
            fill(p, &[&CODEX_CHEVRON, &CODEX_BAR], cx, cy, size, alpha, cut, &|_, _| WHITE);
        }
        Agent::Antigravity => fill(p, &[&ANTIGRAVITY], cx, cy, size, alpha, cut, &antigravity_ink),
    }
    if let Some((x, y)) = dot {
        p.disc(x, y, r, palette::unit(palette::ACCENT), alpha);
    }
}

pub fn chip(p: &mut Paint, chip: Chip, cx: f32, cy: f32, k: f32, c: [f32; 3]) {
    let r = 9.0 * k;
    let (x0, y0, x1, y1) = ((cx - r).floor() as i32, (cy - r).floor() as i32, (cx + r).ceil() as i32 + 1, (cy + r).ceil() as i32 + 1);
    p.shape(x0, y0, x1, y1, c, 0.95, &|px, py| chip_coverage(chip, cx + (px - cx) / k, cy + (py - cy) / k, cx, cy));
}

const GRID: f32 = 14.0 / 16.0;

fn chip_coverage(chip: Chip, px: f32, py: f32, cx: f32, cy: f32) -> f32 {
    let (x, y) = ((px - cx) / GRID + 8.0, (py - cy) / GRID + 8.0);
    let t = 1.5;
    let stroke = |d: f32| ((t / 2.0 + 0.5 / GRID - d.abs()) * GRID).clamp(0.0, 1.0);
    let poly = |pts: &[(f32, f32)], closed: bool| stroke(dist_poly(x, y, pts, closed));
    let circle = |ox: f32, oy: f32, r: f32| stroke((x - ox).hypot(y - oy) - r);
    match chip {
        Chip::Time => circle(8.0, 8.0, 5.8).max(poly(&[(8.0, 4.8), (8.0, 8.0), (10.2, 9.4)], false)),
        Chip::User => {
            let (u, v) = ((x - 8.0) / 5.2, (y - 13.5) / 4.0);
            let shoulders = if y <= 13.5 { stroke(((u * u + v * v).sqrt() - 1.0) * 4.2) } else { 0.0 };
            circle(8.0, 5.5, 2.6).max(shoulders)
        }
        Chip::Host => {
            let d = crate::render::chrome::rounded_rect(x - 2.0, y - 3.0, 12.0, 8.0, 1.4);
            stroke(d).max(poly(&[(6.0, 13.5), (10.0, 13.5)], false)).max(poly(&[(8.0, 11.0), (8.0, 13.5)], false))
        }
        Chip::Env => poly(&[(8.0, 2.0), (13.0, 5.0), (13.0, 11.0), (8.0, 14.0), (3.0, 11.0), (3.0, 5.0)], true),
        Chip::Pyenv => poly(&[(5.5, 5.0), (3.0, 8.0), (5.5, 11.0)], false).max(poly(&[(10.5, 5.0), (13.0, 8.0), (10.5, 11.0)], false)),
        Chip::Dir => poly(
            &[(2.0, 4.5), (3.4, 3.1), (6.0, 3.1), (7.4, 4.7), (11.6, 4.7), (13.0, 6.1), (13.0, 11.5), (11.6, 12.9), (3.4, 12.9), (2.0, 11.5)],
            true,
        ),
        Chip::Branch => circle(4.5, 3.5, 1.6)
            .max(circle(4.5, 12.5, 1.6))
            .max(circle(11.5, 5.5, 1.6))
            .max(poly(&[(4.5, 5.1), (4.5, 10.9)], false))
            .max(poly(&[(11.5, 7.1), (11.0, 8.8), (9.6, 9.9), (7.6, 10.5), (5.3, 11.1)], false)),
        Chip::Changes => poly(&[(3.0, 13.0), (3.7, 10.0), (10.5, 3.2), (11.2, 2.9), (12.5, 3.5), (12.8, 4.6), (12.5, 5.2), (5.7, 12.0)], true),
        Chip::Kube => circle(8.0, 8.0, 5.6)
            .max(circle(8.0, 8.0, 1.4))
            .max(poly(&[(8.0, 2.4), (8.0, 5.6)], false))
            .max(poly(&[(8.0, 10.4), (8.0, 13.6)], false))
            .max(poly(&[(2.4, 8.0), (5.6, 8.0)], false))
            .max(poly(&[(10.4, 8.0), (13.6, 8.0)], false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chip_icon_draws_something_inside_its_box_and_nothing_outside() {
        for chip in Chip::ALL {
            let (w, h) = (40usize, 40usize);
            let mut fb = vec![0u32; w * h];
            super::chip(&mut Paint { fb: &mut fb, w, h, ox: 0, oy: 0, fade: 1.0 }, chip, 20.0, 20.0, 1.0, [1.0, 1.0, 1.0]);
            let lit: Vec<usize> = (0..w * h).filter(|&i| fb[i] >> 24 != 0).collect();
            assert!(lit.len() > 12, "{chip:?} drew {} pixels", lit.len());
            for i in lit {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                assert!((12..=28).contains(&x) && (12..=28).contains(&y), "{chip:?} at {x},{y}");
            }
        }
    }

    #[test]
    fn every_agent_mark_draws_something_inside_its_box_and_nothing_outside() {
        for (a, state) in Agent::ALL.into_iter().flat_map(|a| [State::Unknown, State::Working, State::Waiting].map(|s| (a, s))) {
            let (w, h) = (40usize, 40usize);
            let mut fb = vec![0u32; w * h];
            let mut p = Paint { fb: &mut fb, w, h, ox: 0, oy: 0, fade: 1.0 };
            agent(&mut p, a, state, 20.0, 20.0, 14.0, 1.0);
            let inked = fb.iter().filter(|&&px| px >> 24 != 0).count();
            assert!(inked > 20, "{a:?} {state:?} inked {inked} pixels");
            for (i, &px) in fb.iter().enumerate() {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                if px >> 24 != 0 {
                    assert!((12..=28).contains(&x) && (12..=28).contains(&y), "{a:?} {state:?} drew at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn the_three_marks_are_not_the_same_picture() {
        let draw = |a: Agent| {
            let mut fb = vec![0u32; 30 * 30];
            let mut p = Paint { fb: &mut fb, w: 30, h: 30, ox: 0, oy: 0, fade: 1.0 };
            agent(&mut p, a, State::Unknown, 15.0, 15.0, 14.0, 1.0);
            fb
        };
        let (c, g, o) = (draw(Agent::Claude), draw(Agent::Codex), draw(Agent::Antigravity));
        assert!(c != g && g != o && c != o);
    }

    #[test]
    fn every_mark_lies_within_half_a_unit_of_its_middle() {
        for (name, pts) in [("claude", &CLAUDE[..]), ("codex", &CODEX), ("chevron", &CODEX_CHEVRON), ("bar", &CODEX_BAR), ("antigravity", &ANTIGRAVITY)] {
            assert!(pts.len() >= 3, "{name}");
            for &(x, y) in pts {
                assert!(x.abs() <= 0.5 && y.abs() <= 0.5, "{name}: {x},{y}");
            }
        }
        assert!(CLAUDE.iter().any(|&(x, y)| x.abs().max(y.abs()) > 0.49));
        assert!(ANTIGRAVITY.iter().all(|&(_, y)| y.abs() <= ANTIGRAVITY_H / 2.0 + 0.001));
    }

    #[test]
    fn a_span_covers_the_part_of_each_pixel_it_crosses() {
        let mut row = [0.0f32; 4];
        span(&mut row, 0.25, 2.5, 1.0);
        assert_eq!(row, [0.75, 1.0, 0.5, 0.0]);
        span(&mut row, -3.0, 0.5, 1.0);
        span(&mut row, 3.5, 9.0, 1.0);
        assert_eq!(row, [1.25, 1.0, 0.5, 0.5]);
    }

    fn argb(fb: &[u32], w: usize, x: usize, y: usize) -> [u32; 4] {
        let px = fb[y * w + x];
        [px >> 24, px >> 16 & 255, px >> 8 & 255, px & 255]
    }

    #[test]
    fn the_marks_are_solid_where_they_are_filled() {
        let mut fb = vec![0u32; 40 * 40];
        let mut p = Paint { fb: &mut fb, w: 40, h: 40, ox: 0, oy: 0, fade: 1.0 };
        agent(&mut p, Agent::Claude, State::Unknown, 20.0, 20.0, 30.0, 1.0);
        assert_eq!(argb(&fb, 40, 20, 20)[0], 255);
        assert_eq!(argb(&fb, 40, 7, 7)[0], 0);
    }

    #[test]
    fn a_mark_is_faint_while_its_agent_works_and_has_a_dot_while_it_waits() {
        let draw = |state: State| {
            let mut fb = vec![0u32; 40 * 40];
            let mut p = Paint { fb: &mut fb, w: 40, h: 40, ox: 0, oy: 0, fade: 1.0 };
            agent(&mut p, Agent::Claude, state, 20.0, 20.0, 30.0, 1.0);
            fb
        };
        let (still, works, waits) = (draw(State::Unknown), draw(State::Working), draw(State::Waiting));
        assert_eq!(argb(&still, 40, 20, 20)[0], 255);
        assert_eq!(argb(&works, 40, 20, 20)[0], (255.0 * WORKING_ALPHA).round() as u32);
        assert_eq!(argb(&waits, 40, 20, 20)[0], 255);
        let (off, r, gap) = waiting_dot(30.0);
        let (dx, dy) = ((20.0 + off) as usize, (20.0 + off) as usize);
        let amber = palette::ACCENT;
        assert_eq!(argb(&waits, 40, dx, dy), [255, amber.r as u32, amber.g as u32, amber.b as u32]);
        let in_gap = (0..40 * 40).filter(|&i| {
            let (x, y) = ((i % 40) as f32 + 0.5, (i / 40) as f32 + 0.5);
            let d = (x - 20.0 - off).hypot(y - 20.0 - off);
            d > r + 0.75 && d < r + gap - 0.75
        });
        for i in in_gap {
            assert_eq!(waits[i], 0, "pixel {} in the gap", i);
        }
    }

    #[test]
    fn codex_has_its_prompt_in_white_on_its_blue_cloud() {
        let (w, size) = (64usize, 60.0);
        let mut fb = vec![0u32; w * w];
        let mut p = Paint { fb: &mut fb, w, h: w, ox: 0, oy: 0, fade: 1.0 };
        agent(&mut p, Agent::Codex, State::Unknown, 32.0, 32.0, size, 1.0);
        let bar = argb(&fb, w, (32.0 + 0.15 * size) as usize, (32.0 + 0.13 * size) as usize);
        assert!(bar[1] > 240 && bar[2] > 240 && bar[3] > 240, "{bar:?}");
        let cloud = argb(&fb, w, 32, (32.0 - 0.35 * size) as usize);
        assert!(cloud[0] == 255 && cloud[3] > cloud[1] + 40, "{cloud:?}");
    }

    #[test]
    fn antigravity_is_warm_at_the_top_and_blue_at_the_feet() {
        let (w, size) = (64usize, 60.0);
        let mut fb = vec![0u32; w * w];
        let mut p = Paint { fb: &mut fb, w, h: w, ox: 0, oy: 0, fade: 1.0 };
        agent(&mut p, Agent::Antigravity, State::Unknown, 32.0, 32.0, size, 1.0);
        let top = argb(&fb, w, 32, (32.0 - 0.40 * size) as usize);
        assert!(top[0] == 255 && top[1] > top[3], "{top:?}");
        let foot = (0..w).map(|x| argb(&fb, w, x, (32.0 + 0.43 * size) as usize)).find(|c| c[0] == 255).expect("a foot");
        assert!(foot[3] > foot[1] + 80, "{foot:?}");
    }

    #[test]
    fn every_icon_draws_something_inside_its_box_and_nothing_outside() {
        for icon in Icon::ALL {
            let (w, h) = (40usize, 40usize);
            let mut fb = vec![0u32; w * h];
            let mut p = Paint { fb: &mut fb, w, h, ox: 0, oy: 0, fade: 1.0 };
            paint(&mut p, icon, 20.0, 20.0, 16.0, 1.5, [1.0; 3], 1.0);
            let inked = fb.iter().filter(|&&px| px >> 24 != 0).count();
            assert!(inked > 12, "{icon:?} inked {inked} pixels");
            for (i, &px) in fb.iter().enumerate() {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                if px >> 24 != 0 {
                    assert!((11..=29).contains(&x) && (11..=29).contains(&y), "{icon:?} drew at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_larger_icon_covers_more_pixels() {
        let ink = |size: f32| {
            let mut fb = vec![0u32; 60 * 60];
            let mut p = Paint { fb: &mut fb, w: 60, h: 60, ox: 0, oy: 0, fade: 1.0 };
            paint(&mut p, Icon::Grid, 30.0, 30.0, size, 1.5, [1.0; 3], 1.0);
            fb.iter().filter(|&&px| px >> 24 != 0).count()
        };
        assert!(ink(24.0) > ink(12.0));
    }
}
