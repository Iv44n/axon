#![cfg_attr(windows, windows_subsystem = "windows")]
mod bar;
mod base;
mod caret;
mod chrome;
mod cli;
mod cmap;
mod color;
mod commands;
mod config;
mod context;
mod ctxmenu;
mod design;
mod dnd;
#[cfg(target_os = "linux")]
mod fallback;
mod field;
mod font;
#[cfg(target_os = "linux")]
mod gpu;
mod group_dialog;
mod groups;
mod history;
mod hosts;
mod icons;
mod input;
mod list;
mod menu;
mod mouse;
mod os;
mod overlay;
mod overlay_demo;
mod overview;
mod paint;
mod picker;
mod plat;
mod restore;
mod session;
mod settings;
mod shell;
mod side;
mod soft;
mod ssh;
mod toast;
mod upgrade;
mod view;
#[cfg(windows)]
mod win;
#[cfg(target_os = "linux")]
mod wl;
mod wlapp;
#[cfg(target_os = "linux")]
mod xkb;

fn main() {
    #[cfg(windows)]
    os::windows::attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::command(&args) {
        std::process::exit(code);
    }
    #[cfg(windows)]
    if !wlapp::run() {
        std::process::exit(1);
    }
    #[cfg(target_os = "linux")]
    {
        let backend = std::env::var("AXON_BACKEND")
            .unwrap_or_else(|_| if std::env::var_os("WAYLAND_DISPLAY").is_some() { "wl".into() } else { "winit".into() });
        if backend == "wl" && wlapp::run() {
            return;
        }
        fallback::run();
    }
}
