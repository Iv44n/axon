use alacritty_terminal::{
    term::color::Colors,
    vte::ansi::{self, Color},
};

use crate::{base::palette, base::rgb::Rgb};

pub fn resolve(c: Color, colors: &Colors) -> Rgb {
    match c {
        Color::Spec(rgb) => from_vte(rgb),
        Color::Named(n) => {
            let i = n as usize;
            colors[i].map(from_vte).unwrap_or_else(|| palette::named(i))
        }
        Color::Indexed(i) => colors[i as usize].map(from_vte).unwrap_or_else(|| palette::indexed(i)),
    }
}

pub fn by_index(i: usize) -> ansi::Rgb {
    to_vte(if (16..256).contains(&i) { palette::indexed(i as u8) } else { palette::named(i) })
}

pub fn from_vte(c: ansi::Rgb) -> Rgb {
    Rgb { r: c.r, g: c.g, b: c.b }
}

pub fn to_vte(c: Rgb) -> ansi::Rgb {
    ansi::Rgb { r: c.r, g: c.g, b: c.b }
}
