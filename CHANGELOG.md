# Changelog

Shortcnt uses [Semantic Versioning](https://semver.org/). Prereleases are for testing.

## Unreleased

- Moved Windows shell actions off the UI thread. The hotkey listener retries when the window is busy, and a late launch result leaves a new search open.
- Added a local `last-panic.log` for Rust failures. It excludes query text, personal paths and command lines.

## 0.1.0-alpha.3

- Renamed Kuickey to Shortcnt across the launcher, Windows installer and portable package. Existing users keep their hotkey, indexed folders, favorites and pinned results.
- Added monochrome logos for light and dark backgrounds to the launcher, notification area, setup wizard and documentation.
- Windows setup now uses a single Ocaso window for language selection, installation progress and opening Shortcnt. New profiles use the selected language, English or Spanish. Existing and imported profiles keep their preferences.
- The rounded search bar stays above the taskbar on the active monitor. A separate results card grows upward and scrolls when more than seven rows match.
- Search results use local Papirus icons for supported apps, folders and file types, with Windows icons as a fallback.
- Embedded Hairline UI icons for the search bar, settings, actions, calculator and favorite markers.
- Profile recovery now preserves invalid TOML before restoring defaults. A read or backup failure stops startup to protect the existing profile.

## 0.1.0-alpha.2

### Changed

- Files in the same directory share their parent path in memory. Search reuses each indexed entry's identifier when applying pinned results and learned preferences.
- The icon worker keeps only the latest pending request. The launcher retains up to 28 icons while open and 14 when hidden.
- Windows builds use a pinned Rust toolchain and a dependency cache. CI checks search latency and audits dependencies.
- The measurement script can record private working set and private bytes over time. Existing settings, favorites and pins remain compatible.

## 0.1.0-alpha.1

- First Windows 11 x64 test build with app launching, file and folder search, calculator, favorites, custom hotkey, local configuration and a tray menu.
- Added an unsigned per-user installer and portable ZIP.
