//! Native agent panel. The launcher never starts the provider on its own.
mod menu;
mod view;

use super::{Event, Mode, Panel};
use gpui::{AppContext, Context, Entity, Modifiers, PathPromptOptions, ScrollHandle, Window};
use gpui_base::input::{InputEvent, InputState, TextareaState};
use menu::{Action, Menu};
use shortcnt::agents::{
    self, Book, Project,
    codex::{
        Codex, Status, Transport,
        package::{self, SetupError},
    },
};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

pub(super) struct Agents {
    pub(super) input: Entity<TextareaState>,
    pub(super) name: Entity<InputState>,
    book: Book,
    loaded: bool,
    store_error: bool,
    rpc: Codex,
    transport: Option<Transport>,
    installing: Option<u8>,
    epoch: u64,
    menus: Vec<Menu>,
    cursor: usize,
    scroll: ScrollHandle,
    reading: HashMap<(usize, usize), ScrollHandle>,
    edit: Option<Project>,
    error: Option<String>,
}

impl Agents {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Panel>) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6));
        let name = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&input, window, |panel, field, event: &InputEvent, _, cx| {
            if !matches!(event, InputEvent::Change) || panel.mode != Mode::Agents {
                return;
            }
            let value = field.read(cx).value().to_string();
            let a = &mut panel.agents;
            if a.menu() == Some(Menu::Question) {
                if let Some(q) = a.rpc.questions.iter_mut().find(|q| q.chat == a.book.active) {
                    q.draft = value;
                }
            } else if value != a.book.chat().draft {
                a.book.chat_mut().draft = value;
                a.menus.clear();
                if let Some((_, prefix, _)) = agents::command(&a.book.chat().draft) {
                    a.menus.push(if prefix == '@' {
                        Menu::Commands
                    } else {
                        Menu::Slash
                    });
                }
                a.reset_list();
            }
            cx.notify()
        })
        .detach();
        Self {
            input,
            name,
            loaded: false,
            store_error: false,
            book: Book::default(),
            rpc: Codex::default(),
            transport: None,
            installing: None,
            epoch: 0,
            menus: vec![],
            cursor: 0,
            scroll: ScrollHandle::new(),
            reading: HashMap::new(),
            edit: None,
            error: None,
        }
    }
    fn reset_list(&mut self) {
        self.cursor = 1;
        self.scroll = ScrollHandle::new();
    }
    fn menu(&self) -> Option<Menu> {
        self.menus.last().copied()
    }
    fn question(&self) -> Option<&shortcnt::agents::codex::Question> {
        self.rpc
            .questions
            .iter()
            .find(|q| q.chat == self.book.active)
    }
    fn load_book(&mut self, dir: &Path) {
        if !self.loaded {
            match Book::load(&dir.join("agents.json")) {
                Ok(book) => {
                    self.book = book;
                    self.loaded = true;
                    self.store_error = false;
                }
                Err(_) => self.store_error = true,
            }
        }
    }

    pub(super) fn persist(&mut self, dir: &Path) {
        if self.loaded {
            self.store_error = self.book.save(&dir.join("agents.json")).is_err();
        }
    }
    pub(super) fn disconnect(&mut self) {
        // Ignore late messages from the old server. Dropping the transport
        // disconnects its worker without waiting in the UI thread.
        self.epoch += 1;
        self.transport = None;
        self.rpc = Codex::default();
        self.menus.clear();
        self.error = None;
    }

    pub(super) fn busy_for_update(&self) -> bool {
        self.installing.is_some()
            || self.book.chats.iter().any(|c| c.running)
            || !self.rpc.questions.is_empty()
            || self.rpc.status == Status::WaitingForLogin
    }

    pub(super) fn save_for_update(&mut self, dir: &Path) -> bool {
        self.persist(dir);
        !self.store_error
    }

    fn sync(&self, window: &mut Window, cx: &mut Context<Panel>) {
        let text = if self.menu() == Some(Menu::Question) {
            self.question().map_or("", |q| q.draft.as_str())
        } else {
            self.book.chat().draft.as_str()
        };
        self.input.update(cx, |field, cx| {
            if field.value().as_ref() != text {
                field.set_value(text.to_owned(), window, cx)
            }
            if self.menu() != Some(Menu::Form) {
                field.focus(window, cx)
            }
        });
    }
    fn flush(&mut self) {
        if let Some(transport) = &self.transport {
            for message in self.rpc.outbox.drain(..) {
                if !transport.send(message) {
                    self.rpc.status = Status::Offline;
                    break;
                }
            }
        }
    }
}

impl Panel {
    pub(super) fn provider_status(&self) -> &'static str {
        if self.agents.installing.is_some() {
            return self.tr("Installing Codex…", "Instalando Codex…");
        }
        match self.agents.rpc.status {
            Status::Ready => self.tr("OpenAI connected", "OpenAI conectado"),
            Status::WaitingForLogin => self.tr("Waiting for sign-in", "Esperando inicio de sesión"),
            Status::SignedOut => self.tr("Sign in with ChatGPT", "Iniciar sesión con ChatGPT"),
            Status::Connecting => self.tr("Connecting…", "Conectando…"),
            Status::Offline => self.tr("Set up OpenAI (optional)", "Configurar OpenAI (opcional)"),
        }
    }

    // Reuse the account menu without opening the composer or loading a chat.
    pub(super) fn configure_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switch(Mode::Providers, window, cx);
        self.agents.menus = vec![Menu::Accounts];
        self.agents.reset_list();
        if self.agents.transport.is_none() && self.agents.installing.is_none() {
            self.connect_agents();
        }
    }

    pub(super) fn show_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.present(true, window, cx);
        self.switch(Mode::Agents, window, cx);
        let placeholder = self.tr("Work with Codex", "Trabaja con Codex");
        let a = &mut self.agents;
        a.input.update(cx, |field, cx| {
            field.set_placeholder(placeholder, window, cx)
        });
        a.load_book(&self.dir);
        a.menus.clear();
        if let Some(q) = a.rpc.questions.last() {
            a.book.active = q.chat;
            a.book.chat_mut().selected = a.book.chat().messages.len().saturating_sub(1);
            a.menus.push(Menu::Question);
        } else if let Some((_, prefix, _)) = agents::command(&a.book.chat().draft) {
            a.menus.push(if prefix == '@' {
                Menu::Commands
            } else {
                Menu::Slash
            });
        }
        a.reset_list();
        a.sync(window, cx);
        if self.agents.transport.is_none() && self.agents.installing.is_none() {
            self.connect_agents()
        }
        cx.notify()
    }
    fn connect_agents(&mut self) {
        let a = &mut self.agents;
        if a.installing.is_some() {
            return;
        }
        a.epoch += 1;
        let epoch = a.epoch;
        let ui = self.worker.ui.clone();
        a.transport = Some(Transport::start(self.dir.join("codex"), move |packet| {
            let _ = ui.try_send(Event::AgentPacket(epoch, packet));
        }));
        a.rpc = Codex::default();
        a.rpc.initialize();
        a.flush();
    }
    fn install_codex(&mut self, cx: &mut Context<Self>) {
        let a = &mut self.agents;
        if a.installing.is_some() || a.rpc.status != Status::Offline {
            return;
        }
        a.epoch += 1;
        a.transport = None;
        a.rpc = Codex::default();
        if self.mode != Mode::Providers {
            a.menus.clear();
        }
        a.installing = Some(0);
        let home = self.dir.join("codex");
        let ui = self.worker.ui.clone();
        let launch = std::thread::Builder::new()
            .name("codex-setup".into())
            .spawn(move || {
                let result = package::install(&home, |percent| {
                    let _ = ui.try_send(Event::AgentDownload(percent));
                });
                let _ = ui.try_send(Event::AgentInstalled(result));
            });
        if launch.is_err() {
            self.agent_installed(Err(SetupError::Download), cx);
        }
        cx.notify();
    }
    pub(super) fn agent_progress(&mut self, percent: u8, cx: &mut Context<Self>) {
        self.agents.installing = Some(percent);
        if matches!(self.mode, Mode::Agents | Mode::Providers | Mode::Settings) {
            cx.notify()
        }
    }
    pub(super) fn agent_installed(
        &mut self,
        result: Result<(), SetupError>,
        cx: &mut Context<Self>,
    ) {
        self.agents.installing = None;
        match result {
            Ok(()) => self.connect_agents(),
            Err(error) => {
                let note = match error {
                    SetupError::Download => self.tr(
                        "Could not download Codex. Retry",
                        "No se pudo descargar Codex. Reintentar",
                    ),
                    SetupError::Integrity => self.tr(
                        "Invalid Codex download. Retry",
                        "La descarga de Codex no pasó la verificación. Reintentar",
                    ),
                    SetupError::Storage => self.tr(
                        "Check free space and retry",
                        "Comprueba el espacio libre y vuelve a intentarlo",
                    ),
                    SetupError::Extract => self.tr(
                        "Could not unpack Codex. Retry",
                        "No se pudo descomprimir Codex. Reintentar",
                    ),
                };
                self.agents.error = Some(note.into());
            }
        }
        if matches!(self.mode, Mode::Agents | Mode::Providers | Mode::Settings) {
            cx.notify();
        }
    }
    pub(super) fn agent_packet(
        &mut self,
        epoch: u64,
        packet: Result<serde_json::Value, io::ErrorKind>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if epoch != self.agents.epoch {
            return;
        }
        let a = &mut self.agents;
        let previous = a.rpc.status;
        let pending = a.rpc.questions.len();
        match packet {
            Ok(v) => {
                let was_connected = a.rpc.status == Status::Connecting;
                a.rpc.receive(&mut a.book, &v);
                if let Some(url) = a.rpc.login_url.take() {
                    cx.open_url(&url)
                }
                a.flush();
                if a.rpc.questions.len() > pending {
                    self.native.question(self.es);
                    if self.mode == Mode::Agents
                        && a.menu().is_none()
                        && a.question().is_some()
                        && a.book.chat().draft.is_empty()
                    {
                        a.menus.push(Menu::Question);
                        a.reset_list();
                        a.sync(window, cx);
                    }
                }
                if v["method"] == "turn/completed"
                    || v.get("error").is_some()
                    || (was_connected && a.rpc.status == Status::SignedOut)
                {
                    a.persist(&self.dir)
                }
            }
            Err(_) => {
                for c in &mut a.book.chats {
                    c.finish(false)
                }
                a.transport = None;
                a.rpc = Codex::default();
                a.persist(&self.dir);
            }
        }
        if !self.visible
            && self.config.setup_step == Some(shortcnt::settings::SetupStep::Provider)
            && previous == Status::WaitingForLogin
            && a.rpc.status != previous
        {
            // Opening the browser hides the popup. Bring the pending setup
            // back on completion without stealing focus during normal chats.
            self.show(true, std::time::Instant::now(), window, cx);
            return;
        }
        if self.mode == Mode::Providers && previous != a.rpc.status {
            // Discard the previous selection and any in-flight mouse press
            // when a sign-in or connection replaces the available actions.
            a.reset_list();
            self.rows_revision += 1;
        }
        if a.menu() == Some(Menu::Question) && a.question().is_none() {
            a.menus.clear();
            if self.mode == Mode::Agents {
                a.sync(window, cx)
            }
        }
        if matches!(self.mode, Mode::Agents | Mode::Providers | Mode::Settings) {
            cx.notify()
        }
    }

    fn choose_agent_folder(&mut self, cx: &mut Context<Self>) {
        self.choosing = true;
        let result = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        let ui = self.worker.ui.clone();
        cx.spawn(async move |_, _| {
            let paths = result.await.map_err(|_| ()).and_then(|v| v.map_err(|_| ()));
            let _ = ui.try_send(Event::AgentFolder(paths));
        })
        .detach();
    }
    pub(super) fn agent_folder(
        &mut self,
        result: Result<Option<Vec<PathBuf>>, ()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choosing = false;
        match result {
            Ok(Some(paths)) => {
                if let Some(path) = paths.into_iter().next() {
                    if let Some(index) = self
                        .agents
                        .book
                        .projects
                        .iter()
                        .position(|p| p.path == path)
                    {
                        self.agent_action(Action::Edit(index), window, cx);
                        return;
                    }
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy()
                        .into_owned();
                    self.edit_agent_project(
                        Project {
                            path,
                            name,
                            propose: false,
                        },
                        window,
                        cx,
                    );
                    return;
                }
            }
            Err(_) => {
                self.agents.error = Some(
                    self.tr("Cannot open folder picker", "No se pudo abrir el selector")
                        .into(),
                )
            }
            _ => (),
        }
        self.agents.sync(window, cx);
        cx.notify()
    }
    fn edit_agent_project(&mut self, p: Project, window: &mut Window, cx: &mut Context<Self>) {
        let a = &mut self.agents;
        a.name.update(cx, |field, cx| {
            field.set_value(p.name.clone(), window, cx);
            field.focus(window, cx)
        });
        a.edit = Some(p);
        a.menus.push(Menu::Form);
        a.reset_list();
        a.cursor = 3; // Enter saves the name. The back row still handles Enter when selected.
        cx.notify()
    }

    fn agent_selection(&self) -> Action {
        let a = &self.agents;
        if a.cursor != 0
            && a.menu() == Some(Menu::Question)
            && let Some(q) = a.question()
            && !q.draft.trim().is_empty()
        {
            return Action::Answer(q.draft.clone());
        }
        match a.menu() {
            None => Action::Send,
            Some(_) if a.cursor == 0 => Action::Back,
            _ => self
                .agent_rows()
                .get(a.cursor - 1)
                .map_or(Action::None, |r| r.action.clone()),
        }
    }

    pub(super) fn agent_key(
        &mut self,
        key: &str,
        mods: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let a = &self.agents;
        let menu = a.menu();
        if key == "escape" {
            if menu.is_none() {
                self.hide(window, cx)
            } else {
                self.agent_action(Action::Back, window, cx)
            }
            return true;
        }
        if self.mode == Mode::Agents && mods.control && key == "n" {
            self.agent_action(Action::New, window, cx);
            return true;
        }
        if menu.is_some() {
            if mods == Modifiers::alt()
                && let Ok(n) = key.parse::<usize>()
                && let Some((_, row)) = self
                    .agent_rows()
                    .into_iter()
                    .enumerate()
                    .find(|(i, _)| self.agent_digit(*i) == Some(n))
            {
                self.agent_action(row.action, window, cx);
                return true;
            }
            if matches!(key, "up" | "down") && !mods.shift && !mods.control {
                let count = self.agent_rows().len() + 1;
                let a = &mut self.agents;
                a.cursor = (a.cursor + if key == "up" { count - 1 } else { 1 }) % count;
                let extra = a.cursor > 0 && matches!(menu, Some(Menu::Form | Menu::Question));
                a.scroll.scroll_to_item(a.cursor + usize::from(extra));
                cx.notify();
                return true;
            }
        } else if !mods.shift
            && !mods.control
            && (mods.alt || a.book.chat().draft.is_empty())
            && matches!(key, "left" | "right" | "up" | "down")
        {
            let horizontal = matches!(key, "left" | "right");
            let delta = if matches!(key, "left" | "up") { -1 } else { 1 };
            self.agent_action(Action::Move(horizontal, delta), window, cx);
            return true;
        }
        if key == "enter" && !mods.shift {
            self.agent_action(self.agent_selection(), window, cx);
            return true;
        }
        false
    }
}
