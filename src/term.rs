pub mod caret;
pub mod color;
pub mod input;
pub mod mouse;
pub mod session;
pub mod shell;
pub mod view;

pub use alacritty_terminal::{
    Term,
    event::{Event, EventListener, Notify, WindowSize},
    event_loop::{Msg, Notifier},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{TermMode, cell::Flags},
};
#[cfg(target_os = "linux")]
pub use alacritty_terminal::term::viewport_to_point;
#[cfg(test)]
pub use alacritty_terminal::{
    event::VoidListener,
    term::Config,
    vte::ansi::{Processor, StdSyncHandler},
};
