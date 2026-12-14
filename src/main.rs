#![cfg_attr(windows, windows_subsystem = "windows")]
mod base;
mod chips;
mod cli;
mod commands;
mod config;
mod debug;
mod hosts;
mod os;
mod platform;
mod render;
mod settings;
mod term;
mod ui;
mod upgrade;
mod wlapp;
mod workspace;
#[cfg(target_os = "linux")]
mod x11;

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
        x11::app::run();
    }
}
