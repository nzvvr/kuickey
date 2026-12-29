//! Ocaso, the Unicode NSIS plug-in for Shortcnt.
#[cfg(any(windows, test))]
mod corners;
#[cfg(any(windows, test))]
mod payload;
#[cfg(any(windows, test))]
mod plan;

#[cfg(windows)]
mod fonts;
#[cfg(windows)]
mod nsis;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod window;

#[cfg(windows)]
mod update;
