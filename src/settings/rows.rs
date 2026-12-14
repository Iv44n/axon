use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Font,
    Input,
    Windows,
}

impl Page {
    pub(super) const ALL: [Page; 3] = [Page::Font, Page::Input, Page::Windows];

    pub(super) fn label(self) -> &'static str {
        match self {
            Page::Font => tr(Str::TabFont),
            Page::Input => tr(Str::TabInput),
            Page::Windows => tr(Str::TabWindows),
        }
    }

    pub(super) fn index(self) -> usize {
        Page::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }

    pub(super) fn note(self) -> Option<Str> {
        match self {
            Page::Font => None,
            Page::Input => Some(Str::NoteInput),
            Page::Windows => Some(Str::NoteWindows),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    Family,
    Size,
    Weight,
    Bold,
    Spacing,
    Line,
    Opacity,
    Blur,
    Mode,
    Clock,
    Cursor,
    Chips,
    Autosuggest,
    Tabs,
    Side,
    SideW,
    Language,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Picker,
    Slider,
    Switch,
    Radios,
    Chips,
}

pub(super) const FONT_ROWS: [Row; 8] = [Row::Family, Row::Size, Row::Weight, Row::Bold, Row::Spacing, Row::Line, Row::Opacity, Row::Blur];

pub(super) const INPUT_ROWS: [Row; 5] = [Row::Mode, Row::Clock, Row::Cursor, Row::Chips, Row::Autosuggest];

pub(super) const WINDOWS_ROWS: [Row; 4] = [Row::Tabs, Row::Side, Row::SideW, Row::Language];

pub(super) const MAX_ROWS: usize = 8;

pub(super) fn rows(page: Page) -> &'static [Row] {
    match page {
        Page::Font => &FONT_ROWS,
        Page::Input => &INPUT_ROWS,
        Page::Windows => &WINDOWS_ROWS,
    }
}

pub(super) fn options(row: Row) -> ([&'static str; 3], usize) {
    match row {
        Row::Mode => ([tr(Str::OptShell), tr(Str::OptChips), ""], 2),
        Row::Cursor => ([tr(Str::OptBlock), tr(Str::OptBar), tr(Str::OptUnderline)], 3),
        Row::Tabs => ([tr(Str::OptLeft), tr(Str::OptRight), tr(Str::OptTop)], 3),
        Row::Language => ([tr(Str::OptAuto), tr(Str::OptEnglish), tr(Str::OptSpanish)], 3),
        _ => ([tr(Str::Opt12), tr(Str::Opt24), ""], 2),
    }
}

impl Row {
    pub(super) fn label(self) -> &'static str {
        tr(match self {
            Row::Family => Str::RowFont,
            Row::Size => Str::RowSize,
            Row::Weight => Str::RowWeight,
            Row::Bold => Str::RowBold,
            Row::Spacing => Str::RowSpacing,
            Row::Line => Str::RowLine,
            Row::Opacity => Str::RowOpacity,
            Row::Blur => Str::RowBlur,
            Row::Mode => Str::RowMode,
            Row::Clock => Str::RowClock,
            Row::Cursor => Str::RowCursor,
            Row::Chips => Str::RowChips,
            Row::Autosuggest => Str::RowAutosuggest,
            Row::Tabs => Str::RowTabs,
            Row::Side => Str::RowSide,
            Row::SideW => Str::RowSideW,
            Row::Language => Str::RowLanguage,
        })
    }

    pub(super) fn kind(self) -> Kind {
        match self {
            Row::Family => Kind::Picker,
            Row::Size | Row::Weight | Row::Spacing | Row::Line | Row::Opacity | Row::SideW => Kind::Slider,
            Row::Bold | Row::Blur | Row::Autosuggest | Row::Side => Kind::Switch,
            Row::Mode | Row::Clock | Row::Cursor | Row::Tabs | Row::Language => Kind::Radios,
            Row::Chips => Kind::Chips,
        }
    }

    pub(super) fn page(self) -> Page {
        Page::ALL.into_iter().find(|&p| rows(p).contains(&self)).unwrap_or(Page::Font)
    }

    pub(super) fn range(self) -> (f32, f32, f32) {
        match self {
            Row::Size => (8.0, 40.0, 1.0),
            Row::Weight => (100.0, 900.0, 10.0),
            Row::Spacing => (-4.0, 16.0, 0.5),
            Row::Line => (0.8, 2.0, 0.05),
            Row::Opacity => (0.4, 1.0, 0.02),
            Row::SideW => (config::SIDE_W.0, config::SIDE_W.1, 4.0),
            _ => (0.0, 0.0, 0.0),
        }
    }

    pub(super) fn limits(self) -> (f32, f32) {
        match self {
            Row::Size => config::SIZE,
            Row::Weight => config::WEIGHT,
            Row::Spacing => config::SPACING,
            Row::Line => config::LINE_HEIGHT,
            Row::Opacity => config::OPACITY,
            Row::SideW => config::SIDE_W,
            _ => (0.0, 0.0),
        }
    }

    pub(super) fn is_number(self) -> bool {
        self.kind() == Kind::Slider
    }

    pub(super) fn index(self) -> usize {
        rows(self.page()).iter().position(|&r| r == self).unwrap_or(0)
    }
}

pub(super) fn chip_label(chip: Chip) -> &'static str {
    tr(match chip {
        Chip::Time => Str::ChipTime,
        Chip::User => Str::ChipUser,
        Chip::Env => Str::ChipEnv,
        Chip::Pyenv => Str::ChipPyenv,
        Chip::Host => Str::ChipHost,
        Chip::Dir => Str::ChipDir,
        Chip::Branch => Str::ChipBranch,
        Chip::Changes => Str::ChipChanges,
        Chip::Kube => Str::ChipKube,
    })
}
