use std::{any::Any, borrow::Cow, cell::RefCell, rc::Rc, time::Instant};

use crate::{
    render::chrome::{self, TITLE_H},
    config::FontCfg,
    render::font::{Fonts, UiFont},
    base::geom::{Rect, ease, inside},
    render::icons::{self, Icon},
    render::paint::{BLACK, Paint, WHITE},
    base::palette,
    ui::toast::Toast,
    platform::Key,
};

mod text;
mod stack;
mod modal;
mod controls;
pub use text::*;
pub use stack::*;
pub use modal::*;
pub use controls::*;

pub const CARD: [f32; 3] = [0.078, 0.078, 0.086];
pub const POP: [f32; 3] = [0.090, 0.090, 0.102];
pub const SCRIM: [f32; 3] = [0.024, 0.024, 0.027];
pub const PX: f32 = 13.0;
pub const PX_MENU: f32 = 12.5;
pub const PX_HINT: f32 = 12.0;
pub const PX_SMALL: f32 = 11.5;
pub const PX_HEAD: f32 = 11.0;
pub const PX_KBD: f32 = 10.5;
pub const PX_INPUT: f32 = 14.5;
pub const PX_TITLE: f32 = 15.0;

pub fn fg() -> [f32; 3] {
    palette::unit(palette::FG)
}

pub fn dim() -> [f32; 3] {
    palette::unit(palette::DIM)
}

pub fn faint() -> [f32; 3] {
    palette::unit(palette::FAINT)
}

pub fn accent() -> [f32; 3] {
    palette::unit(palette::ACCENT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geo {
    pub w: i32,
    pub h: i32,
    pub square: bool,
}

pub struct Cx<'a> {
    pub g: Geo,
    pub text: &'a Text,
}

#[derive(Clone, Copy, Debug)]
pub struct Click {
    pub x: f32,
    pub y: f32,
    pub pressed: bool,
    pub time: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Out {
    None,
    Redraw,
    Close,
    Run(u32),
    Act(u32),
    Paste,
    Copy(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
}

pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
}

pub trait Overlay {
    fn key(&mut self, k: &Key, cx: &Cx) -> Out;

    fn paste(&mut self, _text: &str, _cx: &Cx) -> Out {
        Out::None
    }

    fn pointer(&mut self, _x: f32, _y: f32, _cx: &Cx) -> Out {
        Out::None
    }

    fn button(&mut self, _c: Click, _cx: &Cx) -> Out {
        Out::None
    }

    fn scroll(&mut self, _dy: f32, _x: f32, _y: f32, _cx: &Cx) -> Out {
        Out::None
    }

    fn contains(&self, _x: f32, _y: f32, _cx: &Cx) -> bool {
        true
    }

    fn cursor(&self, _x: f32, _y: f32, _cx: &Cx) -> Cursor {
        Cursor::Default
    }

    fn step(&mut self, _now: Instant) -> bool {
        false
    }

    fn draw(&self, p: &mut Paint, cx: &Cx);

    fn handles_escape(&self) -> bool {
        false
    }

    fn draw_grid(&self, _p: &mut Paint, _grid: &mut dyn Grid, _cx: &Cx) {}

    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        None
    }
}

pub trait Grid {
    fn tail(&mut self, id: u32, rows: usize, out: &mut String) -> bool;

    fn text(&mut self, p: &mut Paint, x: i32, cy: i32, s: &str, scale: f32, c: [f32; 3]);

    fn metrics(&self, scale: f32) -> (i32, i32);
}

#[cfg(test)]
pub struct NoGrid;

#[cfg(test)]
impl Grid for NoGrid {
    fn tail(&mut self, _id: u32, _rows: usize, _out: &mut String) -> bool {
        false
    }

    fn text(&mut self, _p: &mut Paint, _x: i32, _cy: i32, _s: &str, _scale: f32, _c: [f32; 3]) {}

    fn metrics(&self, scale: f32) -> (i32, i32) {
        ((7.0 * scale / 0.75) as i32, (16.0 * scale / 0.75) as i32)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub taken: bool,
    pub redraw: bool,
    pub closed: bool,
    pub ran: Option<Ran>,
    pub cursor: Option<Cursor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    pub tag: u32,
    pub id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Rest,
    Repaint,
    Gone,
}

#[cfg(test)]
mod tests;
