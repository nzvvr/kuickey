mod hairline;
mod native;
mod papirus;
mod placement;
mod shell;
mod view;
mod worker;

use gpui::{prelude::*, *};
use gpui_base::{
    Root,
    input::{InputEvent, InputState},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use shortcnt::{
    search::{Action, SearchResult, Target},
    settings::{self, Language, Preferences, Settings, Theme, fingerprint},
};
use std::{collections::VecDeque, fs, path::PathBuf, sync::Arc, time::Instant};
use windows::Win32::{Foundation::HWND, Globalization::GetUserDefaultUILanguage};
use worker::{Index, Query, Request, Worker};

const ICON_PAGE: usize = 14;

enum Event {
    Toggle(Instant),
    Show,
    Hide,
    Settings,
    Quit,
    Refresh,
    WatchError,
    Results(u64, Vec<SearchResult>),
    Icon(Target, Option<Arc<gpui::RenderImage>>),
}

pub fn run() {
    let startup = Instant::now();
    let _instance = match native::Instance::acquire() {
        Ok(Some(instance)) => instance,
        Ok(None) => return,
        Err(e) => return native::error(&e.to_string()),
    };
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        return native::error("LOCALAPPDATA is unavailable.");
    };
    let dir = match settings::data_dir(base.as_ref()) {
        Ok(dir) => dir,
        Err(e) => return native::error(&e.to_string()),
    };
    gpui_platform::application().run(move |cx| {
        gpui_base::init(cx);
        let options = WindowOptions {
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: None,
            show: false,
            focus: false,
            window_bounds: cx.primary_display().map(|display| {
                let work = display.visible_bounds();
                let panel = placement::bottom_center(
                    work.size.width.as_f32() as i32,
                    work.size.height.as_f32() as i32,
                    96,
                    96,
                );
                WindowBounds::Windowed(Bounds::new(
                    work.origin + point(px(panel.x as f32), px(panel.y as f32)),
                    size(px(panel.width as f32), px(panel.height as f32)),
                ))
            }),
            is_resizable: false,
            is_minimizable: false,
            is_movable: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            let panel = cx.new(|cx| Panel::new(dir, window, cx));
            measure("startup", startup, window);
            cx.new(|cx| Root::new(panel, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                native::error(&e.to_string());
                cx.update(|app| app.quit());
            }
        })
        .detach();
    });
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Search,
    Actions,
    Settings,
    Capture,
}
struct Panel {
    native: native::Native,
    dir: PathBuf,
    config: Settings,
    prefs: Arc<Preferences>,
    worker: Worker,
    input: Entity<InputState>,
    focus: FocusHandle,
    mode: Mode,
    visible: bool,
    choosing: bool,
    es: bool,
    dark: bool,
    seq: u64,
    query: String,
    hits: Vec<SearchResult>,
    selected: usize,
    cursor: usize,
    scroll: ScrollHandle,
    icons: VecDeque<(Target, Option<Arc<RenderImage>>)>,
    suggestions: Vec<PathBuf>,
    status: Option<String>,
    pending: Option<Instant>,
    enter_when_ready: bool,
}

fn load_or_backup<T: serde::de::DeserializeOwned + Default>(path: &std::path::Path) -> (T, bool) {
    match settings::load(path) {
        Ok(data) => (data, false),
        Err(_) => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let _ = fs::rename(path, path.with_extension(format!("invalid-{stamp}.toml")));
            (T::default(), true)
        }
    }
}

impl Panel {
    fn new(dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let RawWindowHandle::Win32(handle) =
            HasWindowHandle::window_handle(window).unwrap().as_raw()
        else {
            unreachable!()
        };
        let (tx, rx) = async_channel::unbounded();
        let native = native::Native::attach(HWND(handle.hwnd.get() as *mut _), tx.clone());
        let file = dir.join("config.toml");
        let first = !file.exists();
        let (config, broken) = load_or_backup::<Settings>(&file);
        let (prefs, broken_prefs) = load_or_backup::<Preferences>(&dir.join("preferences.toml"));
        let worker = Worker::start(tx.clone(), cx.svg_renderer());
        let _ = worker.index.send(Index::Apps);
        worker.folders(config.folders.clone());
        let input = cx.new(|cx| InputState::new(window, cx));
        // InputState binds arrows, Enter and Escape itself. Route launcher
        // shortcuts before the editor's bindings, preserving IME composition.
        let weak = cx.weak_entity();
        cx.intercept_keystrokes(move |key, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                if this.visible
                    && !this.choosing
                    && !key.keystroke.is_modifier_key()
                    && !this.input.read(cx).is_composing()
                    && key.input_preference != InputPreference::CharacterInput
                {
                    this.key(key, window, cx);
                }
            });
        })
        .detach();
        cx.subscribe_in(&input, window, |panel, field, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) && panel.visible && panel.mode == Mode::Search {
                let text = field.read(cx).value().to_string();
                if text != panel.query {
                    panel.query = text;
                    panel.status = None;
                    panel.search(cx);
                }
            }
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && this.visible && !this.choosing {
                this.hide(window, cx)
            }
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| this.appearance(window, cx))
            .detach();
        cx.spawn_in(window, async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                if cx
                    .update(|window, cx| weak.update(cx, |this, cx| this.event(event, window, cx)))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let mut this = Self {
            native,
            dir,
            worker,
            config,
            prefs: Arc::new(prefs),
            input,
            focus: cx.focus_handle(),
            mode: Mode::Search,
            visible: false,
            choosing: false,
            es: false,
            dark: false,
            seq: 0,
            query: String::new(),
            hits: vec![],
            selected: 0,
            cursor: 0,
            scroll: ScrollHandle::new(),
            icons: VecDeque::new(),
            suggestions: shell::suggested(),
            status: None,
            pending: None,
            enter_when_ready: false,
        };
        this.appearance(window, cx);
        if broken || broken_prefs {
            this.note(
                "Invalid TOML. Defaults restored.",
                "TOML inválido. Se restauraron los valores iniciales.",
            );
        }
        if (first || broken) && settings::save(&file, &this.config).is_err() {
            this.write_error();
        }
        if this.config.start_at_login && shell::set_startup(true).is_err() {
            this.write_error();
        }
        let registered = this.native.register(&this.config.hotkey);
        if !registered {
            this.hotkey_error();
        }
        if first || broken || broken_prefs || !registered {
            let _ = tx.try_send(Event::Settings);
        } else if !std::env::args_os().any(|s| s == "--background") {
            let _ = tx.try_send(Event::Show);
        }
        this
    }

    fn tr(&self, en: &'static str, es: &'static str) -> &'static str {
        if self.es { es } else { en }
    }
    fn note(&mut self, en: &'static str, es: &'static str) {
        self.status = Some(self.tr(en, es).into());
    }
    fn write_error(&mut self) {
        self.note(
            "Could not save changes",
            "No se pudieron guardar los cambios",
        );
    }
    fn hotkey_error(&mut self) {
        self.note(
            "Shortcut unavailable. Choose another.",
            "Atajo no disponible. Elige otro.",
        );
    }

    fn appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.es = match self.config.language {
            Language::Es => true,
            Language::En => false,
            Language::System => unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x0a },
        };
        native::language(self.es);
        self.dark = match self.config.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        let theme = gpui_base::Theme::global_mut(cx);
        theme.appearance = if self.dark {
            gpui_base::ThemeAppearance::Dark
        } else {
            gpui_base::ThemeAppearance::Light
        };
        theme.tokens.colors = if self.dark {
            gpui_base::ColorTokens::dark()
        } else {
            gpui_base::ColorTokens::light()
        };
        let placeholder = self.tr(
            "Search apps, files or calculate…",
            "Buscar aplicaciones, archivos o calcular…",
        );
        self.input.update(cx, |field, cx| {
            field.set_placeholder(placeholder, window, cx)
        });
        cx.notify();
    }

    fn event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Show => self.show(false, Instant::now(), window, cx),
            Event::Settings => self.show(true, Instant::now(), window, cx),
            Event::Toggle(t) if !self.visible => self.show(false, t, window, cx),
            Event::Toggle(_) | Event::Hide => self.hide(window, cx),
            Event::Quit => cx.quit(),
            Event::Refresh => {
                let _ = self.worker.index.send(Index::Refresh);
            }
            Event::WatchError => {
                self.note(
                    "Folder unavailable. Check settings.",
                    "Carpeta no disponible. Revisa los ajustes.",
                );
                cx.notify();
            }
            Event::Results(seq, hits) => {
                if seq != self.seq || !self.visible || self.mode != Mode::Search {
                    return;
                }
                let was_pending = self.pending.take();
                // Preserve the selection on index refreshes, not on a new query.
                self.selected = if was_pending.is_some() {
                    0
                } else {
                    self.hits
                        .get(self.selected)
                        .and_then(|old| hits.iter().position(|h| h.target == old.target))
                        .unwrap_or_default()
                };
                self.hits = hits;
                if let Some(start) = was_pending
                    && !self.query.trim().is_empty()
                {
                    measure("search", start, window);
                }
                self.load_icons();
                cx.notify();
                if std::mem::take(&mut self.enter_when_ready) {
                    self.execute(window, cx);
                }
            }
            Event::Icon(target, image) => {
                if !self.visible
                    || !self.hits.iter().any(|hit| hit.target == target)
                    || self.icons.iter().any(|(key, _)| *key == target)
                {
                    return;
                }
                self.icons.push_back((target, image));
                self.trim_icons(2 * ICON_PAGE, window, cx);
                cx.notify();
            }
        }
    }

    fn trim_icons(&mut self, limit: usize, window: &mut Window, cx: &mut Context<Self>) {
        while self.icons.len() > limit {
            if let Some((_, Some(old))) = self.icons.pop_front()
                && !self
                    .icons
                    .iter()
                    .any(|(_, icon)| icon.as_ref().is_some_and(|other| Arc::ptr_eq(other, &old)))
            {
                cx.drop_image(old, Some(window));
            }
        }
    }

    fn load_icons(&self) {
        self.icons_from(self.selected.saturating_sub(6));
    }

    fn icons_from(&self, start: usize) {
        let missing: Vec<_> = self
            .hits
            .iter()
            .skip(start)
            .take(ICON_PAGE)
            .filter(|hit| {
                !matches!(hit.target, Target::Calculation(_))
                    && !self.icons.iter().any(|(k, _)| k == &hit.target)
            })
            .cloned()
            .collect();
        if !missing.is_empty() {
            let _ = self.worker.icons.force_send(missing);
        }
    }

    fn show(
        &mut self,
        settings: bool,
        start: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.visible = true;
        self.native.show();
        self.appearance(window, cx);
        let _ = self.worker.index.send(Index::Opened);
        self.switch(
            if settings {
                Mode::Settings
            } else {
                Mode::Search
            },
            window,
            cx,
        );
        measure("open", start, window);
    }

    fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visible {
            return;
        }
        self.visible = false;
        let _ = self.worker.icons.force_send(Vec::new());
        self.trim_icons(ICON_PAGE, window, cx);
        self.mode = Mode::Search;
        self.selected = 0;
        self.seq += 1;
        self.status = None;
        self.pending = None;
        self.enter_when_ready = false;
        self.query.clear();
        self.hits.clear();
        let _ = self.worker.search.send(Request::Query(None));
        window.blur(cx);
        self.input
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.native.hide();
        cx.notify();
    }

    fn switch(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        if mode == Mode::Actions && (self.pending.is_some() || self.hits.is_empty()) {
            return;
        }
        self.mode = mode;
        self.cursor = 0;
        self.scroll = ScrollHandle::new();
        if mode == Mode::Search {
            self.input.update(cx, |field, cx| field.focus(window, cx));
            self.search(cx);
        } else {
            self.focus.focus(window, cx);
            self.enter_when_ready = false;
            let _ = self.worker.search.send(Request::Query(None));
        }
        cx.notify();
    }
    fn search(&mut self, cx: &mut Context<Self>) {
        self.seq += 1;
        // Keep the last card visible until the worker replaces it to avoid
        // collapsing and expanding the window region on every keystroke.
        self.selected = 0;
        self.pending = Some(Instant::now());
        self.enter_when_ready = false;
        self.scroll.set_offset(point(px(0.), px(0.)));
        let _ = self.worker.search.send(Request::Query(Some(Query {
            seq: self.seq,
            text: self.query.clone(),
            prefs: self.prefs.clone(),
        })));
        cx.notify();
    }

    fn save_preferences(&mut self) {
        if settings::save(&self.dir.join("preferences.toml"), &*self.prefs).is_err() {
            self.write_error();
        }
    }
    fn actions(&self) -> Vec<Action> {
        self.hits
            .get(self.selected)
            .map(|hit| hit.actions(&self.query))
            .unwrap_or_default()
    }
    fn execute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Search && self.pending.is_some() {
            self.enter_when_ready = true;
            return;
        }
        let index = if self.mode == Mode::Actions {
            self.cursor
        } else {
            0
        };
        let Some(&action) = self.actions().get(index) else {
            return;
        };
        let target = self.hits[self.selected].target.clone();
        let id = target.id();
        let query_id = fingerprint(&self.query);
        let ok = match action {
            Action::Open | Action::Elevate => {
                let ok = shell::launch(self.native.hwnd, &target, action == Action::Elevate);
                if ok {
                    Arc::make_mut(&mut self.prefs).opened(&id, &self.query);
                    self.save_preferences();
                }
                ok
            }
            Action::CopyValue | Action::CopyPath => {
                let text = match &target {
                    Target::Calculation(value) => value.clone(),
                    _ => target.path().unwrap().to_string_lossy().into_owned(),
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                true
            }
            Action::Reveal => shell::reveal(target.path().unwrap()),
            Action::Favorite | Action::Pin => {
                let prefs = Arc::make_mut(&mut self.prefs);
                if action == Action::Favorite {
                    if !prefs.favorites.remove(&id) {
                        prefs.favorites.insert(id);
                    }
                } else if prefs.pins.get(&query_id) == Some(&id) {
                    prefs.pins.remove(&query_id);
                } else {
                    prefs.pins.insert(query_id, id);
                }
                self.save_preferences();
                self.switch(Mode::Search, window, cx);
                return;
            }
        };
        if ok {
            self.hide(window, cx)
        } else {
            self.note(
                "Could not open the selection.",
                "No se pudo abrir la selección.",
            );
            let _ = self.worker.index.send(Index::Refresh);
            cx.notify();
        }
    }
}

// Optional instrumentation. Queue file I/O outside the GPUI thread.
fn measure(label: &'static str, start: Instant, window: &Window) {
    if std::env::var_os("SHORTCNT_BENCH").is_none() {
        return;
    }
    window.on_next_frame(move |_, cx| {
        let elapsed = start.elapsed();
        cx.background_executor()
            .spawn(async move {
                record(label, elapsed);
            })
            .detach();
    });
}

fn record(label: &str, elapsed: std::time::Duration) {
    use std::io::Write;
    if std::env::var_os("SHORTCNT_BENCH").is_some()
        && let Some(base) = std::env::var_os("LOCALAPPDATA")
        && let Ok(mut log) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(PathBuf::from(base).join("Shortcnt/timings.csv"))
    {
        let row = format!("{label},{}\n", elapsed.as_micros());
        let _ = log.write_all(row.as_bytes());
    }
}
