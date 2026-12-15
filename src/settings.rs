use std::{path::PathBuf, rc::Rc};

use crate::{
    render::chrome,
    config::{self, Chip, CursorKind, FontCfg, InputCfg, TabsPos, WindowsCfg},
    render::font::{self, Fonts, UiFont},
    base::geom::{Rect, ease, mix, mix3, point_in},
    base::i18n::{self, Str, tr},
    term::input::sym,
    render::paint::{BLACK, Paint, WHITE, seg},
    base::palette,
    platform::Key,
    render::soft::Dock,
    ui::overlay::Ink,
};

mod rows;
mod layout;
mod input;
mod draw;
pub use rows::*;
pub use layout::*;
use input::*;

const FADE_IN: f32 = 0.16;
const FADE_HOVER: f32 = 0.12;
const SLIDE: f32 = 0.22;
pub const WHEEL_PX: i32 = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub font: FontCfg,
    pub opacity: f32,
    pub input: InputCfg,
    pub blur: bool,
    pub lang: i18n::Setting,
    pub windows: WindowsCfg,
}

impl Draft {
    fn defaults() -> Draft {
        Draft {
            font: FontCfg::default(),
            opacity: chrome::OPACITY,
            input: InputCfg::default(),
            blur: false,
            lang: i18n::Setting::Auto,
            windows: WindowsCfg::default(),
        }
    }

    fn get(&self, row: Row) -> f32 {
        match row {
            Row::Size => self.font.size,
            Row::Weight => self.font.weight as f32,
            Row::Spacing => self.font.letter_spacing,
            Row::Line => self.font.line_height,
            Row::Opacity => self.opacity,
            Row::SideW => self.windows.side_w as f32,
            _ => 0.0,
        }
    }

    fn set(&mut self, row: Row, v: f32) {
        let (lo, hi, step) = row.range();
        self.store(row, ((v.clamp(lo, hi) - lo) / step).round() * step + lo);
    }

    fn set_exact(&mut self, row: Row, v: f32) {
        let (lo, hi) = row.limits();
        let v = v.clamp(lo, hi);
        self.store(row, if row == Row::Weight { (v / 10.0).round() * 10.0 } else { v });
    }

    fn store(&mut self, row: Row, v: f32) {
        let v = (v * 1000.0).round() / 1000.0;
        match row {
            Row::Size => self.font.size = v,
            Row::Weight => self.font.weight = v as u16,
            Row::Spacing => self.font.letter_spacing = v,
            Row::Line => self.font.line_height = v,
            Row::Opacity => self.opacity = v,
            Row::SideW => self.windows.side_w = v.round() as u32,
            _ => {}
        }
    }

    fn text(&self, row: Row) -> String {
        let v = self.get(row);
        match row {
            Row::Size | Row::Weight | Row::SideW => format!("{v:.0}"),
            Row::Spacing => format!("{v:+.1}").replace("+0.0", "0").replace("-0.0", "0"),
            Row::Line | Row::Opacity => format!("{v:.2}"),
            _ => String::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    None,
    Redraw,
    Apply,
    Settled,
    Close,
}

pub struct Settings {
    pub draft: Draft,
    orig: Draft,
    families: Vec<(String, PathBuf)>,
    fam: usize,
    pub page: Page,
    pub sel: usize,
    chip_sel: usize,
    chip_drag: Option<ChipDrag>,
    pub hover: Hit,
    prev: Hit,
    mix: f32,
    fade: f32,
    ind_from: (f32, f32),
    ind_t: f32,
    clock: Option<std::time::Instant>,
    drag: Option<Row>,
    edit: Option<Edit>,
    ui: Fonts,
    prop: Option<Rc<UiFont>>,
    blur_supported: bool,
    pub notice: Option<String>,
    pub focus: bool,
    pub tabs_focus: bool,
    scroll: i32,
    rect: Rect,
    hairline_left: bool,
}

impl Settings {
    pub fn open(font: &FontCfg, opacity: f32) -> Settings {
        let mut s = Settings::new(font, opacity, font::monospaced_families()).with_ui_font();
        s.tabs_focus = true;
        s
    }

    pub fn with_ui_font(mut self) -> Settings {
        self.prop = UiFont::shared();
        self
    }

    pub fn with_input(mut self, input: &InputCfg) -> Settings {
        self.draft.input = input.clone();
        self.orig.input = input.clone();
        self
    }

    pub fn with_lang(mut self, lang: i18n::Setting) -> Settings {
        self.draft.lang = lang;
        self.orig.lang = lang;
        self
    }

    pub fn with_windows(mut self, windows: &WindowsCfg) -> Settings {
        self.draft.windows = windows.clone();
        self.orig.windows = windows.clone();
        self
    }

    pub fn with_blur(mut self, on: bool, supported: bool) -> Settings {
        self.draft.blur = on;
        self.orig.blur = on;
        self.blur_supported = supported;
        self
    }

    pub fn new(font: &FontCfg, opacity: f32, mut families: Vec<(String, PathBuf)>) -> Settings {
        let mut fam = 0;
        if let Some(f) = &font.family {
            let found = families.iter().position(|(n, p)| n.eq_ignore_ascii_case(f) || p == &font::expand_home(f));
            fam = match found {
                Some(i) => i + 1,
                None => {
                    families.push((f.rsplit('/').next().unwrap_or(f).to_string(), font::expand_home(f)));
                    families.len()
                }
            };
        }
        let draft = Draft { font: font.clone(), opacity, ..Draft::defaults() };
        Settings {
            orig: draft.clone(),
            draft,
            families,
            fam,
            page: Page::Font,
            sel: 0,
            chip_sel: 0,
            chip_drag: None,
            hover: Hit::Outside,
            prev: Hit::Outside,
            mix: 1.0,
            fade: 1.0,
            ind_from: (0.0, 0.0),
            ind_t: 1.0,
            clock: None,
            drag: None,
            edit: None,
            ui: Fonts::new(&FontCfg::sized(13.0)),
            prop: None,
            blur_supported: true,
            notice: None,
            focus: true,
            tabs_focus: false,
            scroll: 0,
            rect: (0, 0, Dock::PANEL_W, 570),
            hairline_left: true,
        }
    }

    pub fn place(&mut self, rect: Rect, left: bool) {
        self.rect = rect;
        self.hairline_left = !left;
        self.scroll = self.scroll.clamp(0, self.max_scroll());
    }

    pub fn settled(&self) -> bool {
        self.drag.is_none() && self.edit.is_none() && self.chip_drag.is_none_or(|d| !d.moved)
    }

    pub fn commit(&mut self) -> &Draft {
        self.commit_edit();
        &self.draft
    }

    pub fn changes(&self) -> Vec<(&'static str, Option<String>)> {
        let (d, o) = (&self.draft, &self.orig);
        let mut out = Vec::new();
        if d.font.family != o.font.family {
            out.push(("font.family", d.font.family.as_ref().map(|f| format!("{f:?}"))));
        }
        let mut num = |key, a: f32, b: f32, text: String| {
            if a != b {
                out.push((key, Some(text)));
            }
        };
        num("font.size", d.font.size, o.font.size, format!("{}", d.font.size));
        num("font.weight", d.font.weight as f32, o.font.weight as f32, format!("{}", d.font.weight));
        num("font.letter_spacing", d.font.letter_spacing, o.font.letter_spacing, format!("{}", d.font.letter_spacing));
        num("font.line_height", d.font.line_height, o.font.line_height, format!("{}", d.font.line_height));
        num("window.opacity", d.opacity, o.opacity, format!("{}", d.opacity));
        num("windows.side_width", d.windows.side_w as f32, o.windows.side_w as f32, format!("{}", d.windows.side_w));
        if d.lang != o.lang {
            out.push(("ui.language", Some(format!("{:?}", d.lang.name()))));
        }
        if d.blur != o.blur {
            out.push(("window.blur", Some(d.blur.to_string())));
        }
        if d.font.bold != o.font.bold {
            out.push(("font.bold", Some(d.font.bold.to_string())));
        }
        if d.font.smoothing != o.font.smoothing {
            out.push(("font.smoothing", Some(format!("{:?}", d.font.smoothing.name()))));
        }
        if d.font.hinting != o.font.hinting {
            out.push(("font.hinting", Some(d.font.hinting.to_string())));
        }
        if d.input.inline != o.input.inline {
            out.push(("input.mode", Some(format!("{:?}", if d.input.inline { "chips" } else { "shell" }))));
        }
        if d.input.clock24 != o.input.clock24 {
            out.push(("input.clock", Some(format!("{:?}", if d.input.clock24 { "24h" } else { "12h" }))));
        }
        if d.input.cursor != o.input.cursor {
            out.push(("input.cursor", Some(format!("{:?}", d.input.cursor.name()))));
        }
        if d.input.autosuggest != o.input.autosuggest {
            out.push(("input.autosuggest", Some(d.input.autosuggest.to_string())));
        }
        if d.input.chips != o.input.chips {
            out.push(("input.chips", Some(config::chip_list_text(&d.input.chips))));
        }
        if d.windows.tabs != o.windows.tabs {
            out.push(("windows.tabs", Some(format!("{:?}", d.windows.tabs.name()))));
        }
        if d.windows.side != o.windows.side {
            out.push(("windows.side", Some(d.windows.side.to_string())));
        }
        out
    }

    pub fn saved(&mut self) {
        self.orig = self.draft.clone();
        self.notice = None;
    }

    pub fn follow_windows(&mut self, windows: &WindowsCfg) {
        self.draft.windows.side = windows.side;
        self.orig.windows.side = windows.side;
    }

    pub fn follow_tabs(&mut self, windows: &WindowsCfg) {
        self.follow_windows(windows);
        self.draft.windows.tabs = windows.tabs;
        self.orig.windows.tabs = windows.tabs;
    }

    fn family_label(&self) -> &str {
        match self.fam {
            0 => tr(Str::DefaultFont),
            n => &self.families[n - 1].0,
        }
    }

    fn pick(&mut self, dir: i32) {
        let stops = self.families.len() as i32 + 1;
        self.fam = (self.fam as i32 + dir).rem_euclid(stops) as usize;
        self.draft.font.family = match self.fam {
            0 => None,
            n => {
                let (name, path) = &self.families[n - 1];
                Some(font::family_setting(name, path))
            }
        };
    }

    fn defaults(&mut self) {
        self.draft = Draft::defaults();
        self.fam = 0;
    }

    pub fn step(&mut self, now: std::time::Instant) -> bool {
        let dt = self.clock.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        self.clock = Some(now);
        self.fade = (self.fade + dt / FADE_IN).min(1.0);
        self.mix = (self.mix + dt / FADE_HOVER).min(1.0);
        self.ind_t = (self.ind_t + dt / SLIDE).min(1.0);
        self.animating()
    }

    pub fn animating(&self) -> bool {
        self.fade < 1.0 || self.mix < 1.0 || self.ind_t < 1.0
    }

    pub fn start_faded(&mut self) {
        self.fade = 0.0;
        self.clock = None;
    }

}

#[cfg(test)]
mod tests;
