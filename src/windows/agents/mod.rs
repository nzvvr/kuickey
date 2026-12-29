//! Native agent panel. The launcher never starts the provider on its own.
mod clients;
mod menu;
mod view;

use super::{Event, Mode, Panel};
pub(super) use clients::ClientEvent;
use clients::Clients;
use gpui::{AppContext, Context, Entity, Modifiers, PathPromptOptions, ScrollHandle, Window};
use gpui_base::input::{InputEvent, InputState, TextareaState};
use menu::{Action, Menu};
use shortcnt::agents::{
    self, Book, Project, Provider, claude,
    codex::{Codex, Model, Status, Transport},
    runtime::{State, Task},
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
    clients: Clients,
    claude_turns: HashMap<usize, claude::Turn>,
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
            clients: Clients::default(),
            claude_turns: HashMap::new(),
            epoch: 0,
            menus: vec![],
            cursor: 0,
            scroll: ScrollHandle::new(),
            reading: HashMap::new(),
            edit: None,
            error: None,
        }
    }
    fn models(&self, provider: Provider) -> &[Model] {
        match provider {
            Provider::Claude => claude::models(),
            Provider::Codex => &self.rpc.models,
        }
    }
    fn model(&self) -> Option<&Model> {
        let c = self.book.chat();
        if c.provider == Provider::Codex {
            return self.rpc.model(c);
        }
        self.models(c.provider)
            .iter()
            .find(|m| m.id == c.model.as_deref().unwrap_or("default"))
    }
    fn prefer_available_client(&mut self) -> bool {
        // Never reroute a draft or a saved chat because a client went offline.
        let c = self.book.chat();
        if c.provider == Provider::Codex
            && c.empty()
            && c.model.is_none()
            && self.clients.claude == State::Ready
            && (self.clients.codex == State::Missing || self.rpc.status == Status::SignedOut)
        {
            return self
                .book
                .choose_model(Provider::Claude, &claude::models()[0], false);
        }
        false
    }
    fn reset_list(&mut self) {
        self.scroll = ScrollHandle::new();
        self.cursor = match self.menu() {
            // Back and Create precede the folders. No project is last.
            Some(Menu::Projects) => {
                let active = self.book.chat().project.as_ref();
                let projects = &self.book.projects;
                let index = projects
                    .iter()
                    .position(|p| Some(&p.path) == active)
                    .unwrap_or(projects.len());
                self.scroll.scroll_to_item(index + 2);
                index + 2
            }
            // Default to Back when the only other action would discard the context.
            Some(Menu::ReviewContext) => 0,
            _ => 1,
        };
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
        self.clients.reset();
        self.claude_turns.clear();
        self.transport = None;
        self.rpc = Codex::default();
        self.menus.clear();
        self.error = None;
    }

    pub(super) fn shutdown(&mut self, dir: &Path) {
        // All chats stop in parallel. Give the supervisors a chance to reap
        // their processes before Windows terminates the UI's worker threads.
        for (&index, turn) in &self.claude_turns {
            turn.cancel();
            self.book.chats[index].finish(false);
        }
        self.persist(dir);
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while self.claude_turns.values().any(|turn| !turn.finished())
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        self.claude_turns.clear();
    }

    pub(super) fn busy_for_update(&self) -> bool {
        self.clients.installing()
            || self.clients.claude == State::SigningIn
            || self.book.chats.iter().any(|c| c.running)
            || !self.rpc.questions.is_empty()
            || self.rpc.status == Status::WaitingForLogin
    }

    pub(super) fn save_for_update(&mut self, dir: &Path) -> bool {
        self.persist(dir);
        !self.store_error
    }

    fn sync(&self, es: bool, window: &mut Window, cx: &mut Context<Panel>) {
        let text = if self.menu() == Some(Menu::Question) {
            self.question().map_or("", |q| q.draft.as_str())
        } else {
            self.book.chat().draft.as_str()
        };
        let placeholder = match (es, self.book.chat().provider) {
            (true, Provider::Claude) => "Trabaja con Claude Code",
            (false, Provider::Claude) => "Work with Claude Code",
            (true, Provider::Codex) => "Trabaja con Codex",
            (false, Provider::Codex) => "Work with Codex",
        };
        self.input.update(cx, |field, cx| {
            field.set_placeholder(placeholder, window, cx);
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
    // Reuse the account menu without opening the composer or loading a chat.
    pub(super) fn configure_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switch(Mode::Providers, window, cx);
        self.agents.menus = vec![Menu::Accounts];
        self.agents.reset_list();
        self.check_clients(cx);
    }

    pub(super) fn show_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.present(true, window, cx);
        self.switch(Mode::Agents, window, cx);
        let a = &mut self.agents;
        a.load_book(&self.dir);
        a.prefer_available_client();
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
        a.sync(self.es, window, cx);
        if self.agents.book.chat().provider == Provider::Codex
            && self.agents.rpc.status == Status::Offline
        {
            self.client_task(Provider::Codex, Task::Check, cx);
        }
        if self.agents.clients.claude == State::Unknown
            || self.agents.book.chat().provider == Provider::Claude
                && self.agents.clients.claude != State::Ready
        {
            self.client_task(Provider::Claude, Task::Check, cx);
        }
        cx.notify()
    }
    fn connect_agents(&mut self) {
        let a = &mut self.agents;
        if matches!(a.clients.codex, State::Installing(_)) {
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
                        a.sync(self.es, window, cx);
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
                for c in a
                    .book
                    .chats
                    .iter_mut()
                    .filter(|c| c.provider == Provider::Codex)
                {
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
        if self.mode == Mode::Agents
            && a.menu().is_none()
            && previous != a.rpc.status
            && a.prefer_available_client()
        {
            a.sync(self.es, window, cx);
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
                a.sync(self.es, window, cx)
            }
        }
        if matches!(self.mode, Mode::Agents | Mode::Providers | Mode::Settings) {
            cx.notify()
        }
    }

    pub(super) fn claude_packet(
        &mut self,
        index: usize,
        turn: usize,
        packet: claude::Packet,
        cx: &mut Context<Self>,
    ) {
        let a = &mut self.agents;
        if !a.claude_turns.contains_key(&index) || a.book.chats[index].messages.len() != turn {
            return;
        }
        let done = matches!(packet, claude::Packet::Done(_));
        let error = packet.apply(&mut a.book, index, turn);
        if done {
            a.claude_turns.remove(&index);
            if error == Some(claude::Failure::Auth) {
                a.clients.claude = State::SignedOut;
            }
            if error == Some(claude::Failure::Start) {
                a.clients.claude = State::Unavailable;
            }
            a.persist(&self.dir);
        }
        if self.mode == Mode::Agents && a.book.active == index
            || done && matches!(self.mode, Mode::Providers | Mode::Settings)
        {
            cx.notify();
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
        self.agents.sync(self.es, window, cx);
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
                let extra = a.cursor > 0
                    && matches!(
                        menu,
                        Some(Menu::Form | Menu::Question | Menu::ReviewContext)
                    );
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
