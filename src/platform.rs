#[cfg(target_os = "linux")]
pub mod wayland;
#[cfg(windows)]
pub mod win32;
#[cfg(target_os = "linux")]
pub mod xkb;

pub mod cursor {
    pub const DEFAULT: u32 = 1;
    pub const POINTER: u32 = 4;
    pub const TEXT: u32 = 9;
    pub const GRABBING: u32 = 17;
    pub const E_RESIZE: u32 = 18;
    pub const N_RESIZE: u32 = 19;
    pub const NE_RESIZE: u32 = 20;
    pub const NW_RESIZE: u32 = 21;
    pub const S_RESIZE: u32 = 22;
    pub const SE_RESIZE: u32 = 23;
    pub const SW_RESIZE: u32 = 24;
    pub const W_RESIZE: u32 = 25;
    pub const COL_RESIZE: u32 = 30;
    pub const ROW_RESIZE: u32 = 31;
}

#[derive(Clone, Debug)]
#[cfg_attr(windows, allow(dead_code))]
pub enum Event {
    Configure { w: i32, h: i32, square: bool },
    Focus(bool),
    Close,
    FrameDone,
    PointerMove { x: f32, y: f32 },
    PointerLeave,
    PointerButton { button: u32, pressed: bool, time: u32 },
    Scroll { pixels: f32, clicks: i32 },
    Keymap(String),
    Key { key: u32, pressed: bool },
    Modifiers { depressed: u32, latched: u32, locked: u32, group: u32 },
    RepeatInfo { rate: i32, delay: i32 },
    KeyboardLeave,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Press { key: Key, repeat: bool },
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub sym: u32,
    pub text: String,
    pub mods: Mods,
}

#[cfg(target_os = "linux")]
pub use crate::platform::wayland::Wl as Plat;
#[cfg(windows)]
pub use crate::platform::win32::Win as Plat;

#[cfg(target_os = "linux")]
pub struct Wake(std::os::fd::OwnedFd);

#[cfg(target_os = "linux")]
impl Wake {
    pub fn new() -> std::io::Result<Wake> {
        use rustix::event::{EventfdFlags, eventfd};
        Ok(Wake(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?))
    }

    pub fn signal(&self) {
        let _ = rustix::io::write(&self.0, &1u64.to_ne_bytes());
    }

    pub fn clear(&self) {
        let _ = rustix::io::read(&self.0, &mut [0u8; 8]);
    }
}

#[cfg(target_os = "linux")]
impl std::os::fd::AsFd for Wake {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.0.as_fd()
    }
}

#[cfg(windows)]
pub use crate::platform::win32::Wake;
