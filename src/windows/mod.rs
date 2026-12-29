mod agents;
mod hairline;
mod interaction;
mod native;
mod number_keys;
mod papirus;
mod placement;
mod rows;
mod setup;
mod shell;
mod ui;
mod updates;
mod view;
mod worker;

use crate::launch::{Launch, Launches};
use gpui::{prelude::*, *};
use gpui_base::{
    Root,
    input::{InputEvent, InputState},
};
use interaction::PendingSearch;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use shortcnt::{
    search::{Action, SearchResult, Target},
    settings::{self, Language, Preferences, Profile, Settings, Theme, fingerprint},
};
use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HWND, Globalization::GetUserDefaultUILanguage};
use worker::{Index, Query, Request, Worker};

const ICON_PAGE: usize = 14;

enum Event {
    Toggle(Instant),
    Agents,
    ToggleAgents,
    AgentPacket(u64, Result<serde_json::Value, std::io::ErrorKind>),
    Client(agents::ClientEvent),
    ClaudePacket(usize, usize, shortcnt::agents::claude::Packet),
    AgentFolder(Result<Option<Vec<PathBuf>>, ()>),
    Show,
    Hide,
    Settings,
    Quit,
    Update(updates::State),
    Refresh,
    WatchError,
    FoldersChosen(Result<Option<Vec<PathBuf>>, ()>),
    ShellFinished(Launch, bool),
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
    let profile = match Profile::open_with_language(base.as_ref(), shell::installer_language) {
        Ok(profile) => profile,
        Err(e) => return native::error(&format!("Could not open the Shortcnt profile. {e}")),
    };
    install_panic_log(profile.dir.join("last-panic.log"));
    gpui_platform::application().run(move |cx| {
        ui::register_fonts(cx);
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
            let panel = cx.new(|cx| Panel::new(profile, window, cx));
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

// The Windows subsystem has no console. Keep a single local diagnostic,
// omitting panic payloads, paths, search terms and command lines.
fn install_panic_log(path: PathBuf) {
    use std::{panic, thread, time::SystemTime};
    let previous = panic::take_hook();
    let main_thread = thread::current().id();
    panic::set_hook(Box::new(move |info| {
        let time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let thread = if thread::current().id() == main_thread {
            "ui"
        } else {
            "worker"
        };
        let location = info
            .location()
            .map(|loc| {
                let file = loc.file().rsplit(['/', '\\']).next().unwrap_or("unknown");
                format!("{file}:{}:{}", loc.line(), loc.column())
            })
            .unwrap_or_default();
        let version = env!("CARGO_PKG_VERSION");
        let _ = fs::write(
            &path,
            format!("shortcnt={version} unix={time} thread={thread} source={location}\n"),
        );
        previous(info);
    }));
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Agents,
    Search,
    Actions,
    Settings,
    Providers,
    Capture,
}
struct Panel {
    _events: Task<()>,
    native: native::Native,
    agents: agents::Agents,
    update: updates::State,
    dir: PathBuf,
    config: Settings,
    prefs: Arc<Preferences>,
    worker: Worker,
    input: Entity<InputState>,
    setup_name: Option<Entity<InputState>>,
    focus: FocusHandle,
    mode: Mode,
    visible: bool,
    choosing: bool,
    es: bool,
    dark: bool,
    seq: u64,
    rows_revision: u64,
    query: String,
    hits: Vec<SearchResult>,
    selected: usize,
    cursor: usize,
    scroll: ScrollHandle,
    rendered_keys: number_keys::NumberKeys,
    icons: VecDeque<(Target, Option<Arc<RenderImage>>)>,
    suggestions: Vec<PathBuf>,
    status: Option<String>,
    pending: Option<PendingSearch>,
    launches: Launches,
}

impl Panel {
    fn new(profile: Profile, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let RawWindowHandle::Win32(handle) =
            HasWindowHandle::window_handle(window).unwrap().as_raw()
        else {
            unreachable!()
        };
        let (tx, rx) = async_channel::unbounded();
        let native = native::Native::attach(HWND(handle.hwnd.get() as *mut _), tx.clone());
        let Profile {
            dir,
            config,
            prefs,
            first_run,
            recovered,
        } = profile;
        let worker = Worker::start(tx.clone(), cx.svg_renderer());
        let _ = worker.index.send(Index::Apps);
        worker.folders(config.folders.clone());
        let input = cx.new(|cx| InputState::new(window, cx));
        let agents = agents::Agents::new(window, cx);
        // InputState binds arrows, Enter and Escape itself. Route launcher
        // shortcuts before the editor's bindings, preserving IME composition.
        let weak = cx.weak_entity();
        cx.intercept_keystrokes(move |key, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                if this.visible
                    && !this.choosing
                    && !key.keystroke.is_modifier_key()
                    && !this.input.read(cx).is_composing()
                    && !this.agents.input.read(cx).is_composing()
                    && !this.agents.name.read(cx).is_composing()
                    && !this
                        .setup_name
                        .as_ref()
                        .is_some_and(|name| name.read(cx).is_composing())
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
            // Win32 activation callbacks are deferred. The panel may already
            // have regained focus since this deactivation was queued.
            if !window.is_window_active()
                && this.visible
                && !this.choosing
                && !this.native.is_foreground()
            {
                this.hide(window, cx)
            }
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| this.appearance(window, cx))
            .detach();
        let events = cx.spawn_in(window, async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                // A nested Win32 message loop can temporarily find GPUI
                // borrowed. Keep the event and the hotkey listener alive.
                let mut pending = Some(event);
                while cx
                    .update(|window, cx| {
                        weak.update(cx, |panel, cx| {
                            if let Some(event) = pending.take() {
                                panel.event(event, window, cx);
                            }
                        })
                    })
                    .is_err()
                {
                    cx.background_executor()
                        .timer(Duration::from_millis(10))
                        .await;
                }
            }
        });
        let mut this = Self {
            _events: events,
            update: updates::State::Idle,
            agents,
            native,
            dir,
            worker,
            config,
            prefs: Arc::new(prefs),
            input,
            setup_name: None,
            focus: cx.focus_handle(),
            mode: Mode::Search,
            visible: false,
            choosing: false,
            es: false,
            dark: false,
            seq: 0,
            rows_revision: 0,
            query: String::new(),
            hits: vec![],
            selected: 0,
            cursor: 0,
            scroll: ScrollHandle::new(),
            rendered_keys: number_keys::NumberKeys::default(),
            icons: VecDeque::new(),
            suggestions: shell::suggested(),
            status: None,
            pending: None,
            launches: Launches::default(),
        };
        this.appearance(window, cx);
        if recovered {
            this.note(
                "Invalid TOML. Defaults restored.",
                "TOML inválido. Se restauraron los valores iniciales.",
            );
        }
        if this.config.start_at_login && shell::set_startup(true).is_err() {
            this.write_error();
        }
        let registered = this.native.register(&this.config.hotkey, false)
            & this
                .native
                .register(this.config.active_agents_hotkey(), true);
        if !registered {
            this.hotkey_error();
        }
        let update_failed = std::env::args_os().any(|a| a == "--update-failed");
        if update_failed {
            this.update = updates::State::Failed;
        }
        if first_run
            || this.config.setup_step.is_some()
            || recovered
            || !registered
            || update_failed
        {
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
        native::menu_preferences(
            self.es,
            self.config.agents_enabled && self.config.setup_step.is_none(),
        );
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
            Event::Show
            | Event::Settings
            | Event::Toggle(_)
            | Event::ToggleAgents
            | Event::Agents
            | Event::Hide
                if self.choosing => {}
            Event::AgentPacket(epoch, packet) => self.agent_packet(epoch, packet, window, cx),
            Event::ClaudePacket(index, turn, packet) => self.claude_packet(index, turn, packet, cx),
            Event::Client(event) => self.client_event(event, window, cx),
            Event::AgentFolder(result) => self.agent_folder(result, window, cx),
            Event::Agents | Event::ToggleAgents
                if !self.config.agents_enabled || self.config.setup_step.is_some() =>
            {
                self.show(true, Instant::now(), window, cx)
            }
            Event::Agents => self.show_agents(window, cx),
            Event::ToggleAgents | Event::Toggle(_) if self.mode == Mode::Capture => {
                let agents = matches!(
                    self.options().get(self.cursor),
                    Some(interaction::Setting::AgentsHotkey)
                );
                if agents == matches!(event, Event::ToggleAgents) {
                    self.status = None;
                } else {
                    self.hotkey_error();
                }
                self.switch(Mode::Settings, window, cx);
            }
            Event::ToggleAgents if self.visible && self.mode == Mode::Agents => {
                self.hide(window, cx)
            }
            Event::ToggleAgents => self.show_agents(window, cx),
            Event::FoldersChosen(result) => self.folders_chosen(result, window, cx),
            Event::Show => self.show(false, Instant::now(), window, cx),
            Event::Settings => self.show(true, Instant::now(), window, cx),
            Event::Toggle(t) if !self.visible || self.mode == Mode::Agents => {
                self.show(false, t, window, cx)
            }
            Event::Toggle(_) | Event::Hide => self.hide(window, cx),
            Event::Quit => self.quit_or_update(false, window, cx),
            Event::Update(state) => self.receive_update(state, cx),
            Event::ShellFinished(launch, ok) => {
                if ok && self.launches.record_success(&launch, &mut self.prefs) {
                    self.save_preferences();
                }
                if self.launches.finish(&launch) {
                    if ok {
                        self.hide(window, cx);
                    } else {
                        self.open_error(cx);
                    }
                }
            }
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
                let pending = self.pending.take();
                if pending.is_some()
                    || self
                        .hits
                        .iter()
                        .map(|h| &h.target)
                        .ne(hits.iter().map(|h| &h.target))
                {
                    self.rows_revision += 1;
                }
                // Preserve the selection on index refreshes, not on a new query.
                let previous = self.selected;
                self.selected = if let Some(request) = &pending {
                    request.selected(hits.len())
                } else {
                    self.hits
                        .get(self.selected)
                        .and_then(|old| hits.iter().position(|h| h.target == old.target))
                        .unwrap_or_default()
                };
                if !hits.is_empty() && (pending.is_some() || self.selected != previous) {
                    self.scroll.scroll_to_item(self.selected);
                }
                self.hits = hits;
                if let Some(request) = &pending
                    && !self.query.trim().is_empty()
                {
                    measure("search", request.started, window);
                }
                self.load_icons();
                cx.notify();
                if pending.is_some_and(|request| request.execute) {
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

    fn present(&mut self, agents: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.visible = true;
        self.native.show(agents);
        // SetWindowPos delivers WM_SIZE synchronously while this GPUI window
        // is already borrowed. Read back its new viewport and DPI before
        // laying out the cards and computing their Win32 hit region.
        window.bounds_changed(cx);
        self.appearance(window, cx);
    }

    fn show(
        &mut self,
        settings: bool,
        start: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode == Mode::Agents {
            self.agents.persist(&self.dir);
        }
        self.present(false, window, cx);
        if let Some(step) = self.config.setup_step {
            self.enter_setup(step, window, cx);
            return;
        }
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
        if self.mode == Mode::Agents {
            self.agents.persist(&self.dir);
        }
        self.visible = false;
        self.rows_revision += 1;
        let _ = self.worker.icons.force_send(Vec::new());
        self.trim_icons(ICON_PAGE, window, cx);
        self.mode = Mode::Search;
        self.selected = 0;
        self.seq += 1;
        self.status = None;
        self.pending = None;
        self.launches.dismiss();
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
        self.rows_revision += 1;
        self.launches.dismiss();
        self.cursor = 0;
        self.scroll = ScrollHandle::new();
        if mode == Mode::Search {
            self.input.update(cx, |field, cx| field.focus(window, cx));
            self.search(cx);
        } else {
            self.focus.focus(window, cx);
            self.pending = None;
            let _ = self.worker.search.send(Request::Query(None));
        }
        cx.notify();
    }
    fn search(&mut self, cx: &mut Context<Self>) {
        self.seq += 1;
        // Keep the last card visible until the worker replaces it to avoid
        // collapsing and expanding the window region on every keystroke.
        self.selected = 0;
        self.pending = Some(PendingSearch::new());
        self.launches.dismiss();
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
        if self.mode == Mode::Search
            && let Some(pending) = &mut self.pending
        {
            pending.execute = true;
            return;
        }
        let Some(hit) = self.hits.get(self.selected) else {
            return;
        };
        let action = if self.mode == Mode::Actions {
            let Some(&action) = hit.actions(&self.query).get(self.cursor) else {
                return;
            };
            action
        } else {
            hit.primary_action()
        };
        let target = &hit.target;
        match action {
            Action::Open | Action::Elevate | Action::Reveal => {
                if let Some(launch) = self.launches.begin(target, action, &self.query)
                    && self.worker.launch(launch).is_err()
                {
                    self.launches.dismiss();
                    self.open_error(cx);
                }
            }
            Action::CopyValue | Action::CopyPath => {
                let text = match target {
                    Target::Calculation(value) => value.clone(),
                    Target::Program(p) | Target::File(p) | Target::Folder(p) => {
                        p.to_string_lossy().into_owned()
                    }
                    Target::Packaged(_) => return,
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.hide(window, cx);
            }
            Action::Favorite | Action::Pin => {
                let id = target.id();
                let query_id = fingerprint(&self.query);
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
            }
        }
    }
    fn open_error(&mut self, cx: &mut Context<Self>) {
        self.note(
            "Could not open the selection.",
            "No se pudo abrir la selección.",
        );
        let _ = self.worker.index.send(Index::Refresh);
        cx.notify();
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
