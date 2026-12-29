//! Platform-independent search, ranking and settings for Shortcnt.
pub mod agents;
pub mod calculator;
pub mod catalog;
pub mod engine;
pub mod search;
pub mod settings;

#[cfg(windows)]
pub mod system_tool;
