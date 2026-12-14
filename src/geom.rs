pub type Rect = (i32, i32, i32, i32);

/// Whether window pixel `(px, py)` is inside `r`.
pub fn inside((x, y, w, h): Rect, px: f32, py: f32) -> bool {
    px >= x as f32 && px < (x + w) as f32 && py >= y as f32 && py < (y + h) as f32
}

pub fn point_in(x: i32, y: i32, (rx, ry, rw, rh): Rect) -> bool {
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// The smoothstep the fades use.
pub fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// `xdg_toplevel.resize_edge` bits.
pub const EDGE_TOP: u32 = 1;
pub const EDGE_BOTTOM: u32 = 2;
pub const EDGE_LEFT: u32 = 4;
pub const EDGE_RIGHT: u32 = 8;

/// The shadow: how far it spreads, and how far down it is cast. The margin around the window is
/// exactly what it covers: `SHADOW_BLUR` left and right, `BLUR - DY` above and `BLUR + DY` below.
pub const SHADOW_BLUR: usize = 26;
pub const SHADOW_DY: usize = 8;

/// Space the shadow needs around the window: (left and right, top, bottom). None when square.
pub fn margins(maximized: bool) -> (usize, usize, usize) {
    if maximized { (0, 0, 0) } else { (SHADOW_BLUR, SHADOW_BLUR - SHADOW_DY, SHADOW_BLUR + SHADOW_DY) }
}
