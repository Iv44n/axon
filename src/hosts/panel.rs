use std::{borrow::Cow, cell::RefCell, time::Instant};

use crate::{
    config::FontCfg,
    ui::field::{self, Edit, Field, H_BOX, Look},
    render::font::Fonts,
    base::geom::{Rect, point_in},
    base::i18n::{Str, tr},
    render::icons::{self, Icon},
    term::input::sym,
    ui::overlay::{Cap, Fade, Ink, PX, PX_HINT, PX_SMALL, PX_TITLE, Text, accent, dim, faint, fg, kbd},
    render::paint::{Paint, WHITE},
    base::palette,
    platform::Key,
    hosts::ssh::{self, Check, Found, Host, Issue, IssueKind, Level, Problem},
};

mod layout;
mod list;
mod edit;
mod transfer;
mod input;
mod paint;
use layout::*;
pub use list::*;
use edit::*;
use paint::*;

const HEAD_H: i32 = 38;
const SQ: i32 = 28;
const PAD: i32 = 10;
const BODY_TOP: i32 = 8;
const BODY_BOTTOM: i32 = 8;
const SEARCH_Y: i32 = HEAD_H + BODY_TOP + 2;
const SEARCH_H: i32 = field::H_SEARCH;
const LIST_Y: i32 = SEARCH_Y + SEARCH_H + 12;
pub const ROW_H: i32 = 49;
const TIP_H: i32 = 18;
const TOOL_W: i32 = 26;
const TOOL_H: i32 = 24;
const FIELD_PAD: i32 = 8;
const LABEL_H: i32 = 17;
const LABEL_GAP: i32 = 7;
const FIELD_H: i32 = FIELD_PAD + LABEL_H + LABEL_GAP + H_BOX + FIELD_PAD;
const PORT_W: i32 = 96;
const HINT_LINE: i32 = 17;
const MSG_LINE: i32 = 18;
const MONO_PX: f32 = 12.0;
const MONO_LINE: i32 = 19;
const AREA_MAX: usize = 400;
const BTN_H: i32 = 34;
const BTN_PAD: i32 = 16;
const BTN_GAP: i32 = 8;
const RED: [f32; 3] = [1.0, 0.553, 0.553];
pub const WHEEL_PX: i32 = 48;
pub const NARROW: u32 = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    List,
    Edit,
    Import,
    Export,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fld {
    Paste,
    Alias,
    Address,
    User,
    Port,
    Key,
    Cmd,
}

const FIELDS: [Fld; 7] = [Fld::Paste, Fld::Alias, Fld::Address, Fld::User, Fld::Port, Fld::Key, Fld::Cmd];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Btn {
    More,
    Add,
    Delete,
    Duplicate,
    Cancel,
    Save,
    Import,
    Back,
    Copy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Window,
    Edit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hit {
    #[default]
    Outside,
    Panel,
    Close,
    Back,
    Search,
    Row(usize),
    Tool(usize, Tool),
    Field(Fld),
    Btn(Btn),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Search,
    Field(Fld),
    Btn(Btn),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Redraw,
    Close,
    Connect { host: usize, window: bool },
    Save { at: Option<usize>, host: Host },
    Delete(usize),
    Import(Vec<Host>),
    Menu(i32, i32),
    CopyConfig,
    Clip(String),
    Paste,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Note {
    Hint,
    Read(String),
    Bad,
}

pub struct Hosts {
    pub view: View,
    pub focus: Focus,
    pub focused: bool,
    ring: bool,
    query: Field,
    shown: Vec<usize>,
    sel: usize,
    live: Vec<bool>,
    form: [Field; 7],
    editing: Option<usize>,
    touched: bool,
    note: Note,
    import_text: String,
    found: Vec<Found>,
    issues: Vec<Issue>,
    import_err: Option<String>,
    export_text: String,
    export_path: String,
    scroll: i32,
    pub hover: Hit,
    fade: Fade,
    rect: Rect,
    hairline_left: bool,
    narrow: bool,
    text: Text,
    mono: Fonts,
    scratch: RefCell<Vec<u8>>,
    local: String,
}

impl Hosts {
    pub fn new(hosts: &[Host], live: Vec<bool>) -> Hosts {
        let mut h = Hosts {
            view: View::List,
            focus: Focus::Search,
            focused: true,
            ring: false,
            query: Field::new(64, tr(Str::HostsSearch)),
            shown: Vec::new(),
            sel: 0,
            live,
            form: Default::default(),
            editing: None,
            touched: false,
            note: Note::Hint,
            import_text: String::new(),
            found: Vec::new(),
            issues: Vec::new(),
            import_err: None,
            export_text: String::new(),
            export_path: String::new(),
            scroll: 0,
            hover: Hit::Outside,
            fade: Fade::full(),
            rect: (0, 0, crate::render::soft::Dock::PANEL_W, 570),
            hairline_left: true,
            narrow: false,
            text: Text::load(),
            mono: Fonts::new(&FontCfg::sized(MONO_PX)),
            scratch: RefCell::default(),
            local: ssh::local_user(),
        };
        h.sync(hosts, None);
        h
    }

    #[cfg(test)]
    pub fn with_local(mut self, user: &str) -> Hosts {
        self.local = user.to_string();
        self
    }

    #[cfg(test)]
    pub fn focus_on(&mut self, f: Focus) {
        self.focus = f;
    }

    pub fn start_faded(&mut self) {
        self.fade = Fade::rising(0.16);
    }

    pub fn step(&mut self, now: Instant) -> bool {
        self.fade.step(now)
    }

    pub fn animating(&self) -> bool {
        self.fade.animating()
    }

    pub fn place(&mut self, rect: Rect, left: bool, narrow: bool, hosts: &[Host]) {
        self.rect = rect;
        self.hairline_left = !left;
        self.narrow = narrow;
        self.scroll = self.scroll.clamp(0, self.max_scroll(hosts));
    }

}

#[cfg(test)]
mod tests;
