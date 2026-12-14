use crate::{
    base::agent::{Agent, State},
    render::chrome::TITLE_H,
    render::icons::{self, Icon},
    workspace::dnd::{Grab, Target},
    render::paint::{Paint, WHITE, seg},
    base::geom::{Rect, inside},
    workspace::groups::GroupItem,
    ui::overlay::dec,
    base::palette::{self, group_color},
    render::soft::Soft,
};

mod items;
mod layout;
mod paint;
pub use items::*;
pub use layout::*;
pub use paint::*;

pub const HEAD_H: i32 = 38;
const SLOT_PAD: i32 = 4;
const HEAD_TOP: i32 = 10;
pub const ROW_H: i32 = 30;
pub const GAP: i32 = 1;
pub const PAD: i32 = 8;
const GROUP_H: i32 = 26;
const GROUP_GAP: i32 = 10;
const INDENT: i32 = 8;
const TAB_H: i32 = 28;
const BTN: i32 = 24;
const CLOSE: i32 = 18;
const PANE_H: i32 = 26;
const PANE_IND: i32 = 22;
const PANE_IND_GROUPED: i32 = 24;
const PANE_RIGHT: i32 = 4;
const TAB_W: i32 = 168;
const TAB_MIN: i32 = 96;
const TAB_GAP: i32 = 4;
const TAB_NEW: i32 = 28;
const GROUP_PAD: i32 = 2;
const GROUP_INNER: i32 = 2;
const CHIP_H: i32 = 24;
const CHIP_PAD: i32 = 9;
const CHIP_DOT: i32 = 8;
const CHIP_GAP: i32 = 6;
const CHIP_MAX: i32 = 180;
const CHIP_FIXED: i32 = 2 * CHIP_PAD + CHIP_DOT + 2 * CHIP_GAP;
const DRAGGED: f32 = 0.4;
const MARK: i32 = 2;

pub const TITLE_PX: f32 = 12.5;
const GROUP_PX: f32 = 12.0;
const PANE_PX: f32 = 12.0;
const HEAD_PX: f32 = 11.5;
const COUNT_PX: f32 = 11.0;
const BADGE_PX: f32 = 10.5;

#[cfg(test)]
mod tests;
