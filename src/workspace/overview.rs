use std::{any::Any, borrow::Cow, cell::RefCell, fmt::Write, time::Instant};

use crate::{
    render::chrome::{self, rounded_rect},
    ui::field::{self, Edit, Field, H_SEARCH, Look},
    base::i18n::{Str, tr},
    render::icons::{self, Icon},
    term::input::sym,
    ui::list::clipped,
    base::geom::{Rect, inside},
    ui::overlay::{self, Cap, Click, Clicks, Cx, Cursor, Fade, Geo, Grid, Ink, Out, Overlay, PX, PX_HINT, PX_KBD, PX_SMALL, PX_TITLE, Text, accent, dim, faint, fg, fill, kbd, kbd_width},
    render::paint::{Paint, WHITE},
    base::palette::{self, group_color},
    workspace::window_list::Status,
    platform::Key,
};

mod geometry;
mod screen;
mod paint;
pub use geometry::*;
use screen::*;
use paint::*;

pub const TAG: u32 = 0x4f56_5700;

pub const HEAD_H: i32 = 14 + H_SEARCH + 12 + 1;
const PAD_X: i32 = 20;
const BODY_TOP: i32 = 16;
const BODY_BOTTOM: i32 = 24;
const SEARCH_W: i32 = 220;
const BTN_H: i32 = 28;
const HEAD_GAP: i32 = 10;
const GAP: i32 = 12;
const MIN_COL: i32 = 210;
const SEC_PAD: i32 = 10;
const SEC_HEAD: i32 = 24;
const SEC_HEAD_GAP: i32 = 10;
const SEC_FIXED: i32 = 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP + 12 + 1;
const SEC_GAP: i32 = 18;
pub const CARD_H: i32 = 1 + PREV_H + FOOT_H + META_H + 1;
const PREV_H: i32 = 118;
const FOOT_H: i32 = 32;
const META_H: i32 = 26;
const TILE_H: i32 = 88;
const EMPTY_BOX: i32 = 1 + 18 + 20 + 18 + 1;
const EMPTY_H: i32 = 6 + EMPTY_BOX + 6;
pub const PREV_SCALE: f32 = 0.75;
const PREV_PAD_X: i32 = 12;
const PREV_PAD_Y: i32 = 10;
const PREV_FADE: f32 = 0.38;

const CARD_BG: [f32; 3] = [0.0627, 0.0627, 0.0706];
const PREV_INK: [f32; 3] = [0.706, 0.706, 0.733];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub id: u32,
    pub group: Option<u8>,
    pub title: String,
    pub meta: String,
    pub status: Status,
    pub unread: bool,
    pub panes: u16,
    pub current: bool,
    pub text_hit: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub color: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Go(u32),
    Close(u32),
    NewWindow,
    NewGroup(Option<u32>),
    AddTo(u8),
    EditGroup(u8),
    Move,
}

const MASK: u32 = 0x00ff_ffff;

impl Cmd {
    pub fn encode(self) -> u32 {
        match self {
            Cmd::Go(id) => 1 << 24 | id & MASK,
            Cmd::Close(id) => 2 << 24 | id & MASK,
            Cmd::NewWindow => 3 << 24,
            Cmd::NewGroup(id) => 4 << 24 | id.map_or(MASK, |i| i & MASK),
            Cmd::AddTo(g) => 5 << 24 | g as u32,
            Cmd::EditGroup(g) => 6 << 24 | g as u32,
            Cmd::Move => 7 << 24,
        }
    }

    pub fn decode(n: u32) -> Option<Cmd> {
        let arg = n & MASK;
        Some(match n >> 24 {
            1 => Cmd::Go(arg),
            2 => Cmd::Close(arg),
            3 => Cmd::NewWindow,
            4 => Cmd::NewGroup((arg != MASK).then_some(arg)),
            5 => Cmd::AddTo(arg as u8),
            6 => Cmd::EditGroup(arg as u8),
            7 => Cmd::Move,
            _ => return None,
        })
    }
}

pub struct Overview {
    fade: Fade,
    pub cards: Vec<Card>,
    pub groups: Vec<Group>,
    pub area: Rect,
    field: Field,
    pub lower: String,
    pub text: String,
    sel: Option<u32>,
    scroll: i32,
    over: Option<Hit>,
    armed: Option<Hit>,
    drag: Option<Drag>,
    drop: Option<Drop>,
    pub dropped: Option<(u32, Option<usize>)>,
    clicks: Clicks,
    scratch: RefCell<String>,
    rows: RefCell<String>,
}

impl Overview {
    pub fn new(cards: Vec<Card>, groups: Vec<Group>, area: Rect) -> Overview {
        let mut o = Overview {
            fade: Fade::rising(0.14),
            cards,
            groups,
            area,
            field: Field::new(40, tr(Str::OvFieldSearch)),
            lower: String::new(),
            text: String::new(),
            sel: None,
            scroll: 0,
            over: None,
            armed: None,
            drag: None,
            drop: None,
            dropped: None,
            clicks: Clicks::default(),
            scratch: RefCell::default(),
            rows: RefCell::default(),
        };
        o.settle();
        o
    }

    #[cfg(test)]
    pub fn shown(mut self) -> Overview {
        self.fade = Fade::full();
        self
    }

    #[cfg(test)]
    pub fn state(mut self, filter: &str, sel: Option<u32>, over: Option<u32>, scroll: i32) -> Overview {
        self.field.set(filter);
        self.lower = filter.trim().to_lowercase();
        self.sel = sel.or(self.sel);
        self.over = over.map(Hit::Card);
        self.scroll = if scroll == i32::MIN { 0 } else { scroll };
        if scroll == i32::MIN
            && let Some(ci) = self.sel_card()
        {
            self.reveal(ci);
        }
        self.settle();
        self
    }

    #[cfg(test)]
    pub fn over_close(mut self, id: u32) -> Overview {
        self.over = Some(Hit::CardClose(id));
        self
    }

    #[cfg(test)]
    pub fn carrying(mut self, id: u32, over: Option<Option<usize>>) -> Overview {
        self.drag = Some(Drag { id, from: (0.0, 0.0), moved: true });
        self.drop = Some(over.map_or(Drop::Tile, Drop::Section));
        self
    }

    #[cfg(test)]
    pub fn over_button(mut self, n: usize) -> Overview {
        self.over = Some([Hit::NewGroup, Hit::NewWindow, Hit::Close, Hit::Tile][n]);
        self
    }

    pub fn settle(&mut self) {
        if self.sel.is_none_or(|id| !self.cards.iter().any(|c| c.id == id)) {
            self.sel = self.cards.iter().find(|c| c.current).or(self.cards.first()).map(|c| c.id);
        }
        let max = self.max_scroll();
        self.scroll = self.scroll.clamp(0, max);
    }

    #[cfg(test)]
    pub fn selected_id(&self) -> Option<u32> {
        self.sel_card().map(|ci| self.cards[ci].id)
    }

}

#[cfg(test)]
mod tests;
