//! Keyboard navigation, shortcut capture and changes to launcher settings.
use super::{Event, Mode, Panel, setup::SetupAction, shell};
use gpui::{Context, KeystrokeEvent, Modifiers, PathPromptOptions, Window};
use shortcnt::settings::{self, Language, Settings, Theme};
use std::{path::PathBuf, time::Instant};

// An arrow pressed after typing belongs to the next set of results.
// Wrap only when its length is known, even if the previous list was empty.
pub(super) struct PendingSearch {
    pub started: Instant,
    offset: isize,
    pub execute: bool,
}

impl PendingSearch {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            offset: 0,
            execute: false,
        }
    }

    fn navigate(&mut self, backwards: bool) {
        self.offset += if backwards { -1 } else { 1 };
        self.execute = false;
    }

    pub fn selected(&self, len: usize) -> usize {
        self.offset.rem_euclid(len.max(1) as isize) as usize
    }
}

#[derive(Clone)]
pub(super) enum Setting {
    Setup(SetupAction),
    Hotkey,
    AgentsHotkey,
    Providers,
    OpenAgents,
    Update,
    OnExit,
    QuickSelect,
    Theme,
    Language,
    Startup,
    Clear,
    Add,
    Folder(PathBuf),
}

impl Panel {
    pub(super) fn options(&self) -> Vec<Setting> {
        if let Some(step) = self.config.setup_step {
            return self.setup_options(step);
        }
        let mut rows = vec![Setting::Hotkey];
        if self.config.agents_enabled {
            rows.extend([
                Setting::AgentsHotkey,
                Setting::Providers,
                Setting::OpenAgents,
            ]);
        }
        rows.extend([Setting::Setup(SetupAction::Restart), Setting::Update]);
        if matches!(self.update, super::updates::State::Ready(_)) {
            rows.push(Setting::OnExit);
        }
        rows.extend([
            Setting::QuickSelect,
            Setting::Theme,
            Setting::Language,
            Setting::Startup,
            Setting::Clear,
            Setting::Add,
        ]);
        rows.extend(
            self.suggestions
                .iter()
                .chain(
                    self.config
                        .folders
                        .iter()
                        .filter(|p| !self.suggestions.contains(p)),
                )
                .cloned()
                .map(Setting::Folder),
        );
        rows
    }

    pub(super) fn apply(
        &mut self,
        mut next: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let agents = self.config.agents_enabled != next.agents_enabled
            || (self.mode == Mode::Capture
                && matches!(self.options().get(self.cursor), Some(Setting::AgentsHotkey)));
        let (old, new) = if agents {
            (
                self.config.active_agents_hotkey(),
                next.active_agents_hotkey(),
            )
        } else {
            (self.config.hotkey.as_str(), next.hotkey.as_str())
        };
        let key_changed = old != new;
        // A saved shortcut may have failed to register at startup. Capturing
        // the same combination is a retry even if the TOML doesn't change.
        let capture = self.mode == Mode::Capture;
        if capture {
            self.mode = Mode::Settings;
        }
        let mut shortcut_conflict = false;
        if (capture || key_changed) && !self.native.register(new, agents) {
            if !self.config.agents_enabled && next.agents_enabled {
                // Another app (or the launcher itself) may now own a dormant
                // shortcut. Let the user assign a new one in the next step.
                next.agents_hotkey.clear();
                shortcut_conflict = true;
            } else {
                self.hotkey_error();
                cx.notify();
                return false;
            }
        }
        if capture && !key_changed {
            self.status = None;
            cx.notify();
            return true;
        }
        let startup = next.start_at_login != self.config.start_at_login;
        if startup && shell::set_startup(next.start_at_login).is_err() {
            self.write_error();
            cx.notify();
            return false;
        }
        if settings::save(&self.dir.join("config.toml"), &next).is_err() {
            if key_changed {
                self.native.register(old, agents);
            }
            if startup {
                let _ = shell::set_startup(self.config.start_at_login);
            }
            self.write_error();
            cx.notify();
            return false;
        }
        if self.config.folders != next.folders {
            self.rows_revision += 1;
            self.worker.folders(next.folders.clone());
        }
        self.config = next;
        self.cursor = self.cursor.min(self.options().len().saturating_sub(1));
        self.status = None;
        if shortcut_conflict {
            self.note(
                "Previous agent shortcut unavailable. Choose a new one in the next step.",
                "El atajo anterior de Agentes está ocupado. Elige otro en el paso siguiente.",
            );
        }
        self.appearance(window, cx);
        true
    }

    pub(super) fn setting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.config.clone();
        let Some(option) = self.options().get(self.cursor).cloned() else {
            return;
        };
        match option {
            Setting::Setup(action) => return self.setup_action(action, window, cx),
            Setting::Update => {
                if matches!(self.update, super::updates::State::Ready(_)) {
                    self.quit_or_update(true, window, cx);
                } else {
                    self.check_update(cx);
                }
                return;
            }
            Setting::OnExit => {
                if let super::updates::State::Ready(package) = &mut self.update {
                    package.on_exit = !package.on_exit;
                    self.status = None;
                    cx.notify();
                }
                return;
            }
            Setting::Providers => {
                self.configure_providers(window, cx);
                return;
            }
            Setting::OpenAgents => {
                self.show_agents(window, cx);
                return;
            }
            Setting::Hotkey | Setting::AgentsHotkey => {
                self.mode = Mode::Capture;
                self.status = None;
                cx.notify();
                return;
            }
            Setting::QuickSelect => next.quick_select = !next.quick_select,
            Setting::Theme => {
                next.theme = match next.theme {
                    Theme::System => Theme::Dark,
                    Theme::Dark => Theme::Light,
                    Theme::Light => Theme::System,
                }
            }
            Setting::Language => {
                next.language = match next.language {
                    Language::System => Language::Es,
                    Language::Es => Language::En,
                    Language::En => Language::System,
                }
            }
            Setting::Startup => next.start_at_login = !next.start_at_login,
            Setting::Clear => {
                self.launches.clear_learning(&mut self.prefs);
                self.note(
                    "Learned preferences cleared",
                    "Preferencias aprendidas eliminadas",
                );
                self.save_preferences();
                cx.notify();
                return;
            }
            Setting::Folder(path) => {
                if next.folders.contains(&path) {
                    next.folders.retain(|p| p != &path);
                } else {
                    next.folders.push(path);
                }
            }
            Setting::Add => {
                self.choosing = true;
                let prompt = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: true,
                    prompt: None,
                });
                let ui = self.worker.ui.clone();
                cx.spawn(async move |_, _| {
                    let result = prompt
                        .await
                        .map_err(|_| ())
                        .and_then(|paths| paths.map_err(|_| ()));
                    let _ = ui.try_send(Event::FoldersChosen(result));
                })
                .detach();
                return;
            }
        }
        self.apply(next, window, cx);
    }

    pub(super) fn folders_chosen(
        &mut self,
        result: Result<Option<Vec<PathBuf>>, ()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choosing = false;
        match result {
            Ok(Some(paths)) => {
                let mut next = self.config.clone();
                for path in paths {
                    if !next.folders.contains(&path) {
                        next.folders.push(path);
                    }
                }
                if next.folders != self.config.folders {
                    self.apply(next, window, cx);
                }
            }
            Ok(None) => (),
            Err(()) => {
                self.note(
                    "Could not open the folder picker.",
                    "No se pudo abrir el selector de carpetas.",
                );
                cx.notify();
            }
        }
        self.focus.focus(window, cx);
    }

    pub(super) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = None;
        if self.mode != Mode::Capture
            && let Some(step) = self.config.setup_step
        {
            self.setup_back(step, window, cx);
            return;
        }
        match self.mode {
            Mode::Agents | Mode::Search => self.hide(window, cx),
            Mode::Providers => {
                self.switch(Mode::Settings, window, cx);
                self.cursor = self
                    .options()
                    .iter()
                    .position(|s| matches!(s, Setting::Providers))
                    .unwrap_or_default();
            }
            Mode::Capture => self.switch(Mode::Settings, window, cx),
            Mode::Actions | Mode::Settings => self.switch(Mode::Search, window, cx),
        }
    }
    pub(super) fn key(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let ctrl = mods.control;
        if matches!(self.mode, Mode::Agents | Mode::Providers) {
            if self.agent_key(key, mods, window, cx) {
                window.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if key == "escape" {
            self.back(window, cx);
        } else if self.mode == Mode::Capture {
            let Some(key) = (if matches!(key, "backspace" | "delete") {
                Some(String::new())
            } else {
                shortcut(key, mods)
            }) else {
                self.hotkey_error();
                cx.notify();
                return;
            };
            let mut next = self.config.clone();
            if matches!(self.options().get(self.cursor), Some(Setting::AgentsHotkey)) {
                next.agents_hotkey = key
            } else {
                next.hotkey = key
            }
            self.apply(next, window, cx);
        } else if let Some(index) = self.rendered_keys.index(key, mods)
            && self.rendered_keys == self.number_keys()
        {
            self.selected = index;
            cx.notify();
            self.execute(window, cx);
        } else if ctrl && key == "," && self.config.setup_step.is_none() {
            self.switch(Mode::Settings, window, cx);
        } else if ctrl && key == "k" && !self.hits.is_empty() && self.mode == Mode::Search {
            self.switch(Mode::Actions, window, cx);
        } else if matches!(key, "up" | "down" | "tab") {
            self.navigate(key == "up" || (key == "tab" && mods.shift), cx);
        } else if key == "enter" {
            if self.mode == Mode::Settings {
                self.setting(window, cx)
            } else {
                self.execute(window, cx)
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    fn navigate(&mut self, backwards: bool, cx: &mut Context<Self>) {
        if self.mode == Mode::Search
            && let Some(pending) = &mut self.pending
        {
            pending.navigate(backwards);
            return;
        }
        let len = match self.mode {
            Mode::Search => self.hits.len(),
            Mode::Actions => self.actions().len(),
            _ => self.options().len(),
        };
        if len == 0 {
            return;
        }
        let cursor = if self.mode == Mode::Search {
            &mut self.selected
        } else {
            &mut self.cursor
        };
        *cursor = (*cursor + if backwards { len - 1 } else { 1 }) % len;
        self.scroll.scroll_to_item(*cursor);
        if len > 1 {
            self.launches.dismiss();
        }
        if self.mode == Mode::Search {
            self.load_icons();
        }
        cx.notify();
    }
}

fn shortcut(key: &str, m: Modifiers) -> Option<String> {
    let mut text = String::new();
    if m.control {
        text.push_str("Ctrl+");
    }
    if m.alt {
        text.push_str("Alt+");
    }
    if m.shift {
        text.push_str("Shift+");
    }
    if key == "space" || key == " " {
        text.push_str("Space");
    } else {
        text.push_str(&key.to_ascii_uppercase());
    }
    settings::Hotkey::parse(&text).map(|_| text)
}

#[cfg(test)]
mod tests {
    use super::PendingSearch;

    #[test]
    fn quick_navigation_wraps_with_the_incoming_result_count() {
        let mut pending = PendingSearch::new();
        pending.navigate(false);
        assert_eq!(pending.selected(3), 1);
        assert_eq!(pending.selected(0), 0);
        pending.execute = true;
        pending.navigate(true);
        assert!(!pending.execute);
        pending.navigate(true);
        assert_eq!(pending.selected(3), 2);
        assert_eq!(pending.selected(1), 0);
    }
}
