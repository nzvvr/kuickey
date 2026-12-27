//! Keyboard navigation, shortcut capture and changes to launcher settings.
use super::{Mode, Panel, shell};
use gpui::{Context, KeystrokeEvent, Modifiers, PathPromptOptions, Window};
use shortcnt::settings::{self, Language, Settings, Theme};
use std::{path::PathBuf, sync::Arc};

#[derive(Clone)]
pub(super) enum Setting {
    Hotkey,
    Theme,
    Language,
    Startup,
    Clear,
    Add,
    Folder(PathBuf),
}

impl Panel {
    pub(super) fn options(&self) -> Vec<Setting> {
        let mut rows = vec![
            Setting::Hotkey,
            Setting::Theme,
            Setting::Language,
            Setting::Startup,
            Setting::Clear,
            Setting::Add,
        ];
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

    fn apply(&mut self, next: Settings, window: &mut Window, cx: &mut Context<Self>) {
        let key_changed = next.hotkey != self.config.hotkey;
        if key_changed && !self.native.register(&next.hotkey) {
            self.hotkey_error();
            cx.notify();
            return;
        }
        let startup = next.start_at_login != self.config.start_at_login;
        if startup && shell::set_startup(next.start_at_login).is_err() {
            self.write_error();
            cx.notify();
            return;
        }
        if settings::save(&self.dir.join("config.toml"), &next).is_err() {
            if key_changed {
                self.native.register(&self.config.hotkey);
            }
            if startup {
                let _ = shell::set_startup(self.config.start_at_login);
            }
            self.write_error();
            cx.notify();
            return;
        }
        if self.config.folders != next.folders {
            self.worker.folders(next.folders.clone());
        }
        self.config = next;
        self.cursor = self.cursor.min(self.options().len() - 1);
        self.status = None;
        self.appearance(window, cx);
    }

    pub(super) fn setting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.config.clone();
        let Some(option) = self.options().get(self.cursor).cloned() else {
            return;
        };
        match option {
            Setting::Hotkey => {
                self.mode = Mode::Capture;
                self.status = None;
                cx.notify();
                return;
            }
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
                Arc::make_mut(&mut self.prefs).clear_learning();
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
                cx.spawn_in(window, async move |weak, cx| {
                    let result = prompt.await;
                    let _ = weak.update_in(cx, |panel, window, cx| {
                        panel.choosing = false;
                        if let Ok(Ok(Some(paths))) = result {
                            for path in paths {
                                if !next.folders.contains(&path) {
                                    next.folders.push(path);
                                }
                            }
                            panel.apply(next, window, cx);
                        }
                        panel.focus.focus(window, cx);
                    });
                })
                .detach();
                return;
            }
        }
        self.apply(next, window, cx);
    }

    pub(super) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = None;
        match self.mode {
            Mode::Search => self.hide(window, cx),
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
        if key == "escape" {
            self.back(window, cx);
        } else if self.mode == Mode::Capture {
            let Some(key) = shortcut(key, mods) else {
                self.hotkey_error();
                cx.notify();
                return;
            };
            self.mode = Mode::Settings;
            self.apply(
                Settings {
                    hotkey: key,
                    ..self.config.clone()
                },
                window,
                cx,
            );
        } else if ctrl && key == "," {
            self.switch(Mode::Settings, window, cx);
        } else if ctrl && key == "k" && !self.hits.is_empty() && self.mode == Mode::Search {
            self.switch(Mode::Actions, window, cx);
        } else if matches!(key, "up" | "down" | "tab") {
            let len = match self.mode {
                Mode::Search => self.hits.len(),
                Mode::Actions => self.actions().len(),
                _ => self.options().len(),
            };
            if len != 0 {
                let cursor = if self.mode == Mode::Search {
                    &mut self.selected
                } else {
                    &mut self.cursor
                };
                if key == "up" || (key == "tab" && mods.shift) {
                    *cursor = (*cursor + len - 1) % len;
                } else {
                    *cursor = (*cursor + 1) % len;
                }
                self.scroll.scroll_to_item(*cursor);
                if self.mode == Mode::Search {
                    self.load_icons();
                }
                cx.notify();
            }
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
