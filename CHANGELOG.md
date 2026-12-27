# Changelog

Kuickey uses [Semantic Versioning](https://semver.org/). Prereleases are for testing.

## 0.1.0-alpha.2

### Changed

- Files in the same directory share their parent path in memory. Search reuses each indexed entry's identifier when applying pinned results and learned preferences.
- The icon worker keeps only the latest pending request. The launcher retains up to 28 icons while open and 14 when hidden.
- Windows builds use a pinned Rust toolchain and a dependency cache. CI checks search latency, audits dependencies and supports a two-hour background memory test.
- The measurement script can record private working set and private bytes over time. Existing settings, favorites and pins remain compatible.

## [0.1.0-alpha.1](https://github.com/nzvvr/kuickey/releases/tag/v0.1.0-alpha.1)

- First Windows 11 x64 test build with app launching, file and folder search, calculator, favorites, custom hotkey, local configuration and a tray menu.
- Added an unsigned per-user installer and portable ZIP.
