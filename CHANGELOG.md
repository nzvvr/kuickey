# Changelog

Shortcnt uses [Semantic Versioning](https://semver.org/). Prereleases are for testing.

## 0.1.0-alpha.10

- First launch guides new users through an optional display name, provider setup and separate keyboard shortcuts for the launcher and Agents. Existing profiles can repeat setup from Settings.
- Chat with Claude Code or Codex inside Shortcnt. Select a missing client to download a verified private copy. Switching providers can start an empty chat or prepare recent context for the next message. You can inspect or discard it before sending.
- The launcher and Agents share compact controls. Switch panels with your shortcuts, or open Agents from Settings or the tray. The project picker keeps the composer at the bottom and highlights the current project.
- Fixed the position of the Agents panel when switching from the launcher on Windows.
- Installed copies can check GitHub for a newer version from Settings. Choose to restart immediately or apply the verified update on exit. Active agent turns and pending questions block the update until resolved.
- Setup stages the file bundle separately, waits for files to become available, restores the previous files if the upgrade fails and records the failing step in the local update log.

## 0.1.0-alpha.9

- If Shortcnt is running, setup explains how to quit from the system tray and lets you retry in the same window. It checks the launcher before and after replacement and reads back the installed version before offering to open it.
- Open Agents directly from the launcher or Settings. The Settings footer shows the running version.
- Selecting OpenAI can download and verify a private copy of Codex App Server when Codex is missing. The launcher and calculator keep working offline.

## 0.1.0-alpha.8

- Added a native Agents panel with ChatGPT sign-in through an optional Codex CLI installation, live model selection, read-only projects, local chat history and pending questions.
- The launcher and Agents have independent, optional shortcuts. New profiles choose them in Settings. Upgrades keep the launcher binding.
- To try Agents, install [Codex CLI](https://developers.openai.com/codex/cli/), restart Shortcnt and choose **Agents** from the tray. Chat history and drafts are stored locally in plain text. The launcher still works offline without Codex.

## 0.1.0-alpha.7

- Added optional Alt + number shortcuts for visible search results, favorites and calculations. Enable quick selection in Settings.
- Each key in a shortcut now has its own compact keycap. Key labels and result badges share the same text size.
- Standardized launcher controls and status icons at 14 × 14 px. Papirus results keep their 26 × 26 px size.

## 0.1.0-alpha.6

- The installer draws a soft shadow along its rounded edges, including on light desktops.
- The launcher and installer use Geist for interface text and Geist Mono for shortcuts, calculations, counters and versions.
- Search results show the pinned state and item type in separate badges.

## 0.1.0-alpha.5

- The installer distinguishes a new install, an update and a reinstall in English and Spanish. It shows both versions for an update and blocks downgrades even in silent mode.
- Smoothed the installer window, controls and progress bar. Adjusted the launcher's Windows clipping region to preserve the antialiased edges of each card.

## 0.1.0-alpha.4

- Moved Windows shell actions off the UI thread. The hotkey listener retries when the window is busy, and a late launch result leaves a new search open.
- Added a local `last-panic.log` for Rust failures. It excludes query text, personal paths and command lines.
- Navigation keys pressed while a search is running now select from the incoming results. A list refresh cancels a click if it replaces the row under the pointer.
- Reassigning the saved shortcut retries registration after a conflict. Using the shortcut during capture or folder selection keeps Settings open.
- Clearing learned preferences also discards choices still waiting for Windows. A failed profile repair keeps the original file in place so the next launch can retry without importing old settings.
- Fixed loss of significant digits when formatting large calculator results.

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
