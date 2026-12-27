#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "windows/mod.rs"]
mod platform;

#[cfg(not(windows))]
fn main() {
    eprintln!("Shortcnt requires Windows 11 x64.");
}

#[cfg(windows)]
fn main() {
    platform::run();
}
