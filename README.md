<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/shortcnt-mono-dark.svg">
    <img src="assets/brand/shortcnt-mono-light.svg" alt="Shortcnt" width="420">
  </picture>
</h1>

A keyboard launcher for Windows 11 x64, built with Rust and GPUI. Search apps and selected folders, or type a calculation and copy the answer. The launcher works locally without a network account.

[Guía en español](docs/guia.md) &emsp; [Contributing](CONTRIBUTING.md) &emsp; [Changelog](CHANGELOG.md) &emsp; [MIT license](LICENSE)

## Try it

Choose a Windows package under **Assets** in [GitHub Releases](https://github.com/nzvvr/shortcnt/releases). Alpha builds are unsigned and intended for testing.

[Windows SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) may flag an unfamiliar download. Compare the SHA-256 hash of the downloaded file with its entry in the same release's `SHA256SUMS.txt`. This checks file integrity. Publisher verification requires a trusted digital signature. Stop installation if the hash differs or Defender reports a threat.

- **Installer** — Run `shortcnt-windows-x64-setup.exe`, choose **English** or **Español** in the upper right and select **Install Shortcnt**. When setup finishes, select **Open Shortcnt** or use the Start menu. New profiles use the selected language. Setup installs in `%LOCALAPPDATA%\Programs\Shortcnt` for the current user without administrator rights.
- **Portable ZIP** — Extract `shortcnt-windows-x64.zip` to a permanent location and run `shortcnt.exe`.

**Upgrading from Kuickey?** Quit it from the tray first. The installer replaces the default installation and moves its login entry. For a portable copy, launch `shortcnt.exe` from the new ZIP. On first launch, Shortcnt copies your settings, favorites and pins from `%LOCALAPPDATA%\Kuickey` and leaves the originals there.

## First launch

1. Enter an optional display name. Shortcnt keeps it on this device.
2. Choose **Launcher only** for local search or **Use agents** to set up OpenAI, Anthropic or both. You can defer the download and sign-in.
3. Choose your shortcuts and whether to start with Windows. **Finish and open launcher** opens the search field immediately. You can leave shortcuts unassigned and use the tray.

If you close Shortcnt during setup, it resumes at the saved step. Upgrades keep existing settings. Run the wizard again from **Settings → Initial setup**. Both packages use the same profile. To include folders in search, open Settings with Ctrl + comma and select the folders you want.

| Shortcut | Action |
| --- | --- |
| Launcher shortcut, e.g. Alt + Space | Show or hide the panel at the bottom center of the active monitor, above the taskbar |
| Up / Down | Select a result or setting |
| Enter | Open, copy the calculation or apply a setting |
| Alt + number | Run the visible result with that shortcut when quick selection is enabled |
| Ctrl + K or right-click | Show actions for the selected item |
| Ctrl + , | Open Settings |
| Esc | Go back or hide the launcher |

Choose the launcher and agent shortcuts independently in Settings. A fresh profile leaves both unassigned. Upgrades preserve the existing launcher shortcut. Press Ctrl or Alt together with a letter, digit or Space. Shift is optional. Use Backspace or Delete during capture to clear a binding. Both panels are accessible from the tray.

Enable **Quick selection** in Settings to open a result directly. For example, press **Alt + 2** to open the row marked `Alt+2`. The shortcuts follow the visible rows as you scroll and skip both global hotkeys. Digits alone still type normally. Quick selection is off by default (`quick_select = false` in `config.toml`).

Try `vsc` for Visual Studio Code or `ws` for WhatsApp. Select your preferred match and press Enter. Repeated choices affect ranking. For a permanent first result, use **Pin for this query**. **Add to favorites** controls the empty search screen independently. Only favorite and frequently used applications appear there.

Search matches names using ordered, possibly noncontiguous letters. Apps come from the Start menu, the App Paths registry keys and Windows packaged apps. Files are matched by name under the folders you enable. The catalog lives in memory. Shortcnt watches those folders for changes and skips reparse points, including junctions and some cloud placeholders.

Shortcnt embeds [Hairline UI](https://github.com/Hairline-UI/hairline-icons) icons for the search bar, actions, settings and favorites. Both the code and the Hairline icons use the [MIT license](LICENSE).

The launcher and installer embed [Geist and Geist Mono](https://github.com/vercel/geist-font/tree/v1.10.0) under the SIL Open Font License 1.1. They load the fonts privately, so you can use them offline without installing fonts in Windows. Both packages include `Geist-OFL.txt` beside `shortcnt.exe`.

Search results use a local selection of [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) icons for recognized apps, folders and common file types. Shortcnt uses the Windows icon when a match is unavailable. Both packages ship the original SVG files, credits and GPLv3 license in a separate `papirus` folder beside `shortcnt.exe`.

The calculator supports `+ - * / ^`, parentheses, postfix percentages, decimal points or commas, `pi`, `e`, `sqrt`, `cbrt`, `abs`, `round`, `exp`, `ln`, `log` (base 10), `log2`, and trigonometric and inverse trigonometric functions in radians. Try `200*15%`, `12*3` and `sin(pi/2)`. Results use floating-point arithmetic. Incomplete or invalid expressions don't produce a calculator row.

## Updates

In an installed copy, select **Settings → Check for updates**. This contacts GitHub only on request and downloads a newer installer in the background. Stable builds skip prereleases. Shortcnt checks the size and SHA-256 against the GitHub release asset metadata. The alpha installer is unsigned. A portable copy opens the releases page for manual download.

Choose **Update and restart** or turn on **Update on exit** for the current session. Quit from the system tray to install without reopening Shortcnt. Hiding the panel keeps it running. Finish agent work and answer outstanding questions before updating.

## Agents (alpha)

Select **Use agents** in initial setup. Shortcnt looks for Codex and Claude Code on PATH, in common Windows and npm installation folders and in its own downloads. It reuses existing clients. Choose **Skip for now** to connect later from **Settings → Agent providers**. To hide the agent controls and disable the agent shortcut, run **Initial setup** again and select **Launcher only**. This keeps local chats and the provider account.

Use your **Agents shortcut** to switch panels. If you have not assigned one, choose **Open Agents** in Settings or use the tray menu. The version in Settings identifies the running copy. If you have an old portable copy running, quit from the tray before launching a newer copy.

Select a missing client once to install it. Each download runs in the background and is checked against its expected size and SHA-256 before activation. Shortcnt keeps downloads under its local profile and leaves PATH unchanged. Launcher-only mode never starts or downloads either client.

- **OpenAI** uses an existing [Codex CLI](https://developers.openai.com/codex/cli/) or downloads [Codex App Server for Windows x64](https://github.com/openai/codex/releases/tag/rust-v0.180.0) (167 MB). Select **Sign in with ChatGPT** and finish in the browser. Shortcnt keeps a separate Codex profile even when using an existing executable.
- **Anthropic** uses [Claude Code](https://code.claude.com/docs/en/setup) or downloads the [Windows x64 binary](https://downloads.claude.ai/claude-code-releases/2.1.352/manifest.json) (321 MB). Shortcnt checks the exit status of `claude auth status` and offers sign-in through the official client. The browser may open for login. Shortcnt runs the [official CLI in print mode](https://code.claude.com/docs/en/headless) without a terminal. Use a recent build supporting `--restricted` (tested with 2.1.352). Claude Code controls its own account and billing. Check the [active authentication method](https://code.claude.com/docs/en/authentication) if you also use API keys.

Use **+** or `@` for projects, chats and pending questions. Type `/` for session settings. Select the model button to choose a provider, model, reasoning effort and supported speed. Codex lists models from its [app server](https://learn.chatgpt.com/docs/app-server). Claude Code offers the CLI default and the [Sonnet, Opus and Haiku aliases](https://code.claude.com/docs/en/model-config). Availability and limits depend on your account.

Choose `@agente` to switch providers. Keep the same project and start an empty chat or select **Continue with this context**. Shortcnt prepares up to six completed exchanges (12,000 UTF-8 bytes) for your next message. Choose **Review context for the next message** or use `@contexto` to inspect or discard the excerpt before sending. The original chat, draft and session stay with the original provider. Resume either conversation with `@chats`.

Press Enter to send and Shift + Enter for a new line. Use Ctrl + N to start a chat. When the composer is empty, Left and Right switch chats and Up and Down switch messages. Hold Alt with the arrows while editing. Hiding the panel keeps work running. Quitting Shortcnt interrupts unfinished turns.

Agent conversations use the network. Messages and relevant project context may be sent to the provider you select. Choose **No project** for a conversation without a project environment. Project sessions request read-only access. **Suggest changes** requests a textual diff. Review it before applying any changes yourself.

## Local settings

Settings are saved immediately under `%LOCALAPPDATA%\Shortcnt`. Quit before editing TOML by hand.

- `config.toml` contains `hotkey`, `agents_hotkey`, theme, language, startup preference and selected folder paths.
- `agents.json` contains local project paths, conversation text, drafts and thread IDs in plain text. Signing out keeps the local messages. Shortcnt does not import chats from other clients.
- `codex/` is the separate Codex profile used for authentication and session data. Keep it private. To remove local Codex data, sign out in provider settings, quit Shortcnt, then remove this folder and `agents.json`.
- `claude/` holds the optional local Claude Code binary and its working directory. Claude Code manages its own account and session transcripts in its configured profile.
- `preferences.toml` contains favorites, per-query pins and selection counts keyed by hashes. Hashes are identifiers, not encryption. Clear learned preferences in Settings to keep only explicit favorites and pins.
- `last-panic.log` records the most recent Rust panic after the profile opens. It contains the version, Unix timestamp, thread type and source location. It omits queries and personal paths.
- `timings.csv` is written only if the process starts with `SHORTCNT_BENCH` set. It contains operation names and durations in microseconds.

Starting with Windows is opt-in and uses the current user's Run key. Quit from the tray before updating or removing Shortcnt.

- For an installed copy, run setup again. **Update Shortcnt** shows the current and target versions. **Reinstall Shortcnt** replaces the same version. Both preserve settings and favorites. Setup stops if the registered version is newer or cannot be verified, including during silent setup (`/S`).
- To uninstall, use **Settings → Apps → Installed apps**. The uninstaller removes the login entry if it points to the installed copy.
- For a portable copy, turn off startup in Shortcnt before moving or deleting the extracted folder.

To erase preferences, quit the launcher and remove `%LOCALAPPDATA%\Shortcnt`. If you upgraded, also remove the old Kuickey profile to prevent another import.

## Build

Install Rust through rustup for `x86_64-pc-windows-msvc`, Visual Studio Build Tools with **Desktop development with C++**, and the Windows SDK including `fxc.exe`. Rustup reads the compiler and component versions from [rust-toolchain.toml](rust-toolchain.toml). GPUI uses Direct3D 11. See [GPUI on Windows](https://gpui.rs/docs/platforms/windows/).

Run in Developer PowerShell from the repository root.

```powershell
cargo run --locked
```

Quit from the tray before replacing the executable. To check and package a release, run the following commands.

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release --all-targets
.\scripts\package.ps1
```

The script writes `dist\shortcnt-windows-x64.zip`. To also build `dist\shortcnt-windows-x64-setup.exe`, install [NSIS](https://nsis.sourceforge.io/) 3.10 or later and the x86 and x64 MSVC build tools. The setup window runs inside the 32-bit NSIS process. The launcher targets x64.

```powershell
rustup target add i686-pc-windows-msvc
.\scripts\package.ps1 -Installer
```

The Windows workflow checks installation, reinstallation and removal. It uploads the portable ZIP and unsigned setup EXE separately. Updates are manual.

The core tests also run on Linux via `cargo test --locked`. See [performance checks](CONTRIBUTING.md#performance-checks) for synthetic benchmarks and the [validation guide](docs/guia.md#validación-en-windows) to measure the complete application on Windows.

## Development

The portable library owns the calculator, file catalog, ranking, configuration and search state. The Windows binary connects GPUI to the Shell, notification area, hotkey and background workers. A query sequence rejects late results and a separate folder generation rejects scans for revoked locations.

Add a built-in provider by implementing `SearchProvider` and registering it with `Engine`. The interface is internal to this project. Separately installable extensions and service integrations are future work.
