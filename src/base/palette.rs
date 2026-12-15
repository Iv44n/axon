use crate::base::rgb::Rgb;

const fn hex(v: u32) -> Rgb {
    Rgb { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 }
}

pub const FG: Rgb = hex(0xd9d9de);
pub const BG: Rgb = hex(0x0b0b0c);
pub const CURSOR: Rgb = hex(0xf4f4f5);
pub const SELECTION_BG: Rgb = hex(0x4a3d27);
pub const DIM: Rgb = hex(0x74747d);
pub const FAINT: Rgb = hex(0x4a4a52);
pub const ACCENT: Rgb = hex(0xffb454);
pub const GREEN: Rgb = hex(0x3ddc84);
pub const RED: Rgb = hex(0xff5d5d);
pub const MAGENTA: Rgb = hex(0xd86bdc);
pub const YELLOW: Rgb = hex(0xf6b73c);
pub const BLUE: Rgb = hex(0x6aa9ff);
pub const CYAN: Rgb = hex(0x4fd6d0);
pub const CLAUDE: Rgb = hex(0xd97757);
pub const CODEX: [Rgb; 3] = [hex(0xb1a7ff), hex(0x7a9dff), hex(0x3941ff)];
pub const ANTIGRAVITY: [[Rgb; 5]; 5] = [
    [hex(0x8bcd53), hex(0xdad433), hex(0xf0802d), hex(0xfc423d), hex(0xfb413d)],
    [hex(0x8fd551), hex(0x8dc766), hex(0x7a8898), hex(0xdf515a), hex(0xfa423f)],
    [hex(0x33b973), hex(0x3b9bc6), hex(0x3385f7), hex(0x6e81db), hex(0xae6da1)],
    [hex(0x1e98c4), hex(0x2f87fa), hex(0x3086ff), hex(0x3a88ff), hex(0x558cf7)],
    [hex(0x2e87f9), hex(0x3186ff), hex(0x3186ff), hex(0x2f86ff), hex(0x3285fe)],
];

const ANSI: [Rgb; 16] = [
    hex(0x2c2c30), RED, GREEN, YELLOW,
    BLUE, MAGENTA, CYAN, FG,
    hex(0x7e7e87), hex(0xff8a8a), hex(0x7aeaa6), hex(0xffd073),
    hex(0x9cc4ff), hex(0xe891ec), hex(0x82e8e3), hex(0xffffff),
];

fn dim(c: Rgb) -> Rgb {
    let f = |v: u8| (v as f32 * 0.66) as u8;
    Rgb { r: f(c.r), g: f(c.g), b: f(c.b) }
}

pub fn named(i: usize) -> Rgb {
    match i {
        0..=15 => ANSI[i],
        256 | 267 => FG,
        257 => BG,
        258 => CURSOR,
        259..=266 => dim(ANSI[i - 259]),
        268 => dim(FG),
        _ => FG,
    }
}

pub fn indexed(i: u8) -> Rgb {
    match i {
        0..=15 => ANSI[i as usize],
        16..=231 => {
            let n = i - 16;
            let lv = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Rgb { r: lv(n / 36), g: lv((n / 6) % 6), b: lv(n % 6) }
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            Rgb { r: v, g: v, b: v }
        }
    }
}

pub fn unit(c: Rgb) -> [f32; 3] {
    [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0]
}

pub fn group_color(i: u8) -> [f32; 3] {
    match i % 8 {
        0 => unit(ACCENT),
        1 => unit(MAGENTA),
        2 => unit(CYAN),
        3 => unit(GREEN),
        4 => unit(BLUE),
        5 => unit(RED),
        6 => unit(YELLOW),
        _ => [0.631, 0.631, 0.667],
    }
}

pub fn dimmed(c: Rgb) -> Rgb {
    dim(c)
}
