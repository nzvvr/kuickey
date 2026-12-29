use super::{Context, Mode, Panel, Status, Window, agents};
use super::{Provider, State, Task};
use crate::platform::hairline::Icon;
use shortcnt::agents::{claude, codex::package::SetupError, runtime};

pub(super) fn provider_icon(provider: Provider) -> Icon {
    match provider {
        Provider::Codex => Icon::CODEX,
        Provider::Claude => Icon::CLAUDE,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Menu {
    Commands,
    Slash,
    Projects,
    Form,
    History,
    Session,
    Provider,
    Accounts,
    Models(Provider),
    Transfer(Provider, usize),
    ReviewContext,
    Effort,
    Speed,
    Approval,
    Pending,
    Question,
    Status,
}
#[derive(Clone)]
pub(super) enum Action {
    None,
    Back,
    Open(Menu),
    Move(bool, isize),
    New,
    Resume(usize),
    Select(Option<usize>),
    Add,
    Edit(usize),
    Save,
    Remove,
    Propose(bool),
    Connect,
    CancelLogin,
    ContinueSetup,
    Logout,
    Refresh,
    Client(Provider, Task),
    Model(Provider, usize),
    Transfer(bool),
    DiscardContext,
    Effort(String),
    Fast(bool),
    Ask(bool),
    Send,
    Stop,
    Question(usize),
    Answer(String),
}
pub(super) struct Row {
    pub title: String,
    pub sub: String,
    pub detail: String,
    pub action: Action,
    pub selected: bool,
    pub icon: Icon,
}
impl Row {
    fn new(label: impl Into<String>, icon: Icon, action: Action) -> Self {
        Self {
            title: label.into(),
            icon,
            action,
            sub: String::new(),
            detail: String::new(),
            selected: false,
        }
    }
    fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }
    fn sub(mut self, text: impl Into<String>) -> Self {
        self.sub = text.into();
        self
    }
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Panel {
    pub(super) fn download_status(&self, percent: u8) -> String {
        if percent == 100 {
            return self.tr("Installing…", "Instalando…").into();
        }
        format!("{} {percent}%", self.tr("Downloading", "Descargando"))
    }

    fn client_row(&self, id: Provider, menu: Menu) -> Row {
        use Action::*;
        let a = &self.agents;
        let (name, icon, client, state) = match id {
            Provider::Codex => ("OpenAI", Icon::CODEX, "Codex", a.clients.codex),
            Provider::Claude => ("Anthropic", Icon::CLAUDE, "Claude Code", a.clients.claude),
        };
        let row = |action, text: &str| Row::new(name, icon, action).detail(text);
        match state {
            State::Unknown | State::Checking => row(
                None,
                &format!("{} {client}…", self.tr("Looking for", "Buscando")),
            ),
            State::Missing => row(
                Client(id, Task::Install),
                &format!(
                    "{} {} ({} MB)",
                    self.tr("Install", "Instalar"),
                    if id == Provider::Codex {
                        "Codex App Server"
                    } else {
                        client
                    },
                    id.download_mb()
                ),
            ),
            State::Installing(percent) => row(None, &self.download_status(percent)),
            State::Failed(error) => {
                let reason = match error {
                    SetupError::Download => self.tr("Download failed", "Falló la descarga"),
                    SetupError::Integrity => {
                        self.tr("Verification failed", "Falló la verificación")
                    }
                    SetupError::Storage => self.tr("Could not save", "Error al guardar"),
                    SetupError::Extract => self.tr("Could not extract", "Error al descomprimir"),
                };
                row(
                    Client(id, Task::Install),
                    &format!("{reason}  {}", self.tr("Retry", "Reintentar")),
                )
            }
            State::Unavailable => row(
                Client(id, Task::Check),
                self.tr("Could not start, retry", "No se pudo iniciar, reintentar"),
            ),
            State::SignedOut => row(
                Client(id, Task::Login),
                self.tr("Sign in to Claude Code", "Iniciar sesión en Claude Code"),
            ),
            State::SigningIn => row(
                None,
                self.tr("Waiting for sign-in…", "Esperando inicio de sesión…"),
            ),
            State::Ready if menu == Menu::Provider || self.mode == Mode::Agents => row(
                Open(Menu::Models(id)),
                self.tr("Select model", "Elegir modelo"),
            ),
            State::Ready => row(
                Client(id, Task::Check),
                self.tr("Claude Code connected", "Claude Code conectado"),
            ),
            State::Installed if id == Provider::Claude => row(
                Client(id, Task::Check),
                self.tr(
                    "Check Claude Code sign-in",
                    "Comprobar sesión de Claude Code",
                ),
            ),
            State::Installed => match a.rpc.status {
                Status::Offline => row(
                    Client(id, Task::Check),
                    self.tr("Retry Codex connection", "Reintentar conexión con Codex"),
                ),
                Status::Connecting => row(
                    None,
                    self.tr("Connecting to Codex…", "Conectando con Codex…"),
                ),
                Status::SignedOut => row(
                    Connect,
                    self.tr("Sign in with ChatGPT", "Iniciar sesión con ChatGPT"),
                ),
                Status::WaitingForLogin => row(
                    CancelLogin,
                    self.tr("Cancel sign-in", "Cancelar inicio de sesión"),
                ),
                Status::Ready if menu == Menu::Provider || self.mode == Mode::Agents => row(
                    Open(Menu::Models(id)),
                    self.tr("Select model", "Elegir modelo"),
                ),
                Status::Ready => row(Refresh, self.tr("Refresh models", "Actualizar modelos")),
            },
        }
    }

    pub(super) fn agent_heading(&self, menu: Menu) -> &'static str {
        match menu {
            Menu::Commands => self.tr("Commands and context", "Comandos y contexto"),
            Menu::Slash | Menu::Session => self.tr("Session settings", "Ajustes de sesión"),
            Menu::Projects => self.tr("Projects", "Proyectos"),
            Menu::Form => self.tr("Project settings", "Configurar proyecto"),
            Menu::History => self.tr("Chats", "Conversaciones"),
            Menu::Provider => self.tr("Provider", "Proveedor"),
            Menu::Accounts => self.tr("Provider settings", "Configuración de proveedores"),
            Menu::Models(_) => self.tr("Model", "Modelo"),
            Menu::Transfer(Provider::Codex, _) => self.tr("Switch to Codex", "Cambiar a Codex"),
            Menu::Transfer(Provider::Claude, _) => {
                self.tr("Switch to Claude Code", "Cambiar a Claude Code")
            }
            Menu::ReviewContext => self.tr(
                "Context for the next message",
                "Contexto del próximo mensaje",
            ),
            Menu::Effort => self.tr("Reasoning", "Esfuerzo"),
            Menu::Speed => self.tr("Speed", "Velocidad"),
            Menu::Approval => self.tr("Clarifications", "Aclaraciones"),
            Menu::Pending => self.tr("Pending questions", "Preguntas pendientes"),
            Menu::Question => self.tr("Codex is asking", "Pregunta de Codex"),
            Menu::Status => self.tr("Status", "Estado"),
        }
    }
    pub(super) fn effort_label(&self, value: &str) -> String {
        match value {
            "low" => self.tr("Low", "Bajo"),
            "medium" => self.tr("Medium", "Medio"),
            "high" => self.tr("High", "Alto"),
            "xhigh" => self.tr("Very high", "Muy alto"),
            "minimal" => self.tr("Minimal", "Mínimo"),
            "none" => self.tr("None", "Ninguno"),
            _ => value,
        }
        .to_owned()
    }
    pub(super) fn agent_rows(&self) -> Vec<Row> {
        use Action::*;
        let a = &self.agents;
        let b = &a.book;
        let chat = b.chat();
        let rpc = &a.rpc;
        let model = a.model();
        let folder = Icon::FOLDER;
        let gear = Icon::SETTINGS;
        let chat_icon = Icon::CHAT;
        let provider = provider_icon(chat.provider);
        let read = self.tr("Read only", "Solo lectura");
        let propose = self.tr("Suggest changes", "Proponer cambios");
        let speed = if chat.fast {
            self.tr("Fast", "Rápida")
        } else {
            self.tr("Standard", "Estándar")
        };
        let effort = chat
            .effort
            .as_deref()
            .or_else(|| model.and_then(|m| m.default_effort.as_deref()));
        let Some(menu) = a.menu() else { return vec![] };
        let mut rows = match menu {
            Menu::Commands | Menu::Slash => {
                let rows = if menu == Menu::Commands {
                    vec![
                        Row::new("@proyecto", folder, Open(Menu::Projects))
                            .detail(self.tr("Choose project", "Elegir proyecto")),
                        Row::new("@agente", provider, Open(Menu::Provider))
                            .detail(self.tr("Provider and model", "Proveedor y modelo")),
                        Row::new("@nuevo", Icon::PLUS, New)
                            .detail(self.tr("New chat", "Nuevo chat")),
                        Row::new("@chats", chat_icon, Open(Menu::History))
                            .detail(self.tr("Chat history", "Historial")),
                        Row::new("@pendientes", chat_icon, Open(Menu::Pending))
                            .detail(rpc.questions.len().to_string()),
                        Row::new("@contexto", Icon::SHIELD, Open(Menu::Status))
                            .detail(self.tr("Context and permissions", "Contexto y permisos")),
                    ]
                } else {
                    let mut commands = vec![
                        Row::new("/estado", Icon::LANGUAGE, Open(Menu::Status)),
                        Row::new("/modelo", provider, Open(Menu::Provider)),
                    ];
                    if model.is_some_and(|m| !m.efforts.is_empty()) {
                        commands.push(Row::new("/razonamiento", gear, Open(Menu::Effort)));
                    }
                    if chat.provider == Provider::Codex {
                        commands.push(Row::new("/velocidad", Icon::BOLT, Open(Menu::Speed)));
                    }
                    commands
                };
                let prefix = agents::command(&chat.draft)
                    .map(|(i, _, _)| chat.draft[i..].to_lowercase())
                    .unwrap_or_default();
                rows.into_iter()
                    .filter(|r| r.title.starts_with(&prefix))
                    .collect()
            }
            Menu::Projects => {
                let mut rows = vec![Row::new(
                    self.tr("Create new project", "Crear nuevo proyecto"),
                    Icon::ADD_FOLDER,
                    Add,
                )];
                for (i, p) in b.projects.iter().enumerate() {
                    rows.push(
                        Row::new(&p.name, folder, Select(Some(i)))
                            .sub(p.path.display().to_string())
                            .detail(if p.propose { propose } else { read })
                            .selected(chat.project.as_ref() == Some(&p.path)),
                    );
                }
                rows.push(
                    Row::new(
                        self.tr("No project", "Sin proyecto"),
                        chat_icon,
                        Select(Option::None),
                    )
                    .sub(self.tr(
                        "Chat without a folder",
                        "Conversación sin acceso a carpetas",
                    ))
                    .selected(chat.project.is_none()),
                );
                rows
            }
            Menu::Form => {
                let Some(p) = &a.edit else { return vec![] };
                let mut rows = vec![
                    Row::new(read, Icon::SHIELD, Propose(false)).selected(!p.propose),
                    Row::new(propose, Icon::PEN, Propose(true))
                        .sub(self.tr("Text suggestions only", "Solo propuestas en texto"))
                        .selected(p.propose),
                    Row::new(
                        self.tr("Save and open project", "Guardar y abrir proyecto"),
                        folder,
                        Save,
                    ),
                ];
                if b.projects.iter().any(|v| v.path == p.path) {
                    rows.push(Row::new(
                        self.tr("Remove from list", "Quitar de la lista"),
                        Icon::TRASH,
                        Remove,
                    ))
                }
                rows
            }
            Menu::History => b
                .chats
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, c)| !c.empty())
                .map(|(i, c)| {
                    let label = c
                        .messages
                        .first()
                        .map_or(c.draft.as_str(), |m| m.question.as_str());
                    Row::new(
                        label.chars().take(90).collect::<String>(),
                        provider_icon(c.provider),
                        Resume(i),
                    )
                    .selected(i == b.active)
                    .detail(
                        c.project
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    )
                })
                .collect(),
            Menu::Session => {
                let mut rows = vec![
                    Row::new(self.tr("Model", "Modelo"), provider, Open(Menu::Provider))
                        .detail(model.map_or(chat.provider.name(), |m| &m.name)),
                ];
                if model.is_some_and(|m| !m.efforts.is_empty()) {
                    rows.push(
                        Row::new(self.tr("Reasoning", "Esfuerzo"), gear, Open(Menu::Effort))
                            .detail(self.effort_label(effort.unwrap_or("Auto"))),
                    );
                }
                if chat.provider == Provider::Codex {
                    rows.push(
                        Row::new(self.tr("Speed", "Velocidad"), Icon::BOLT, Open(Menu::Speed))
                            .detail(speed),
                    );
                }
                rows
            }
            Menu::Provider | Menu::Accounts => {
                let mut providers = vec![
                    self.client_row(Provider::Codex, menu),
                    self.client_row(Provider::Claude, menu),
                ];
                if menu == Menu::Provider {
                    providers.push(Row::new(
                        self.agent_heading(Menu::Accounts),
                        Icon::SETTINGS,
                        Open(Menu::Accounts),
                    ));
                } else if rpc.status == Status::Ready {
                    providers.push(Row::new(
                        self.tr("Sign out of ChatGPT", "Cerrar sesión de ChatGPT"),
                        Icon::STARTUP,
                        Logout,
                    ));
                }
                providers
            }
            Menu::Models(target) => a
                .models(target)
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    Row::new(&m.name, provider_icon(target), Model(target, i))
                        .selected(target == chat.provider && model.is_some_and(|v| v.id == m.id))
                })
                .collect(),
            Menu::Transfer(target, _) => vec![
                Row::new(
                    self.tr("New chat without history", "Nuevo chat sin historial"),
                    Icon::PLUS,
                    Transfer(false),
                ),
                Row::new(
                    self.tr("Continue with this context", "Continuar con este contexto"),
                    provider_icon(target),
                    Transfer(true),
                ),
            ],
            Menu::ReviewContext => vec![Row::new(
                self.tr("Remove pending context", "Descartar contexto pendiente"),
                Icon::TRASH,
                DiscardContext,
            )],
            Menu::Effort => model
                .into_iter()
                .flat_map(|m| &m.efforts)
                .map(|e| {
                    Row::new(self.effort_label(e), gear, Effort(e.clone()))
                        .selected(effort == Some(e.as_str()))
                })
                .collect(),
            Menu::Speed => {
                let mut rows = vec![
                    Row::new(self.tr("Standard", "Estándar"), Icon::BOLT, Fast(false))
                        .selected(!chat.fast),
                ];
                if model.is_some_and(|m| m.fast) {
                    rows.push(
                        Row::new(self.tr("Fast", "Rápida"), Icon::BOLT, Fast(true))
                            .selected(chat.fast),
                    )
                }
                rows
            }
            Menu::Approval => vec![
                Row::new(self.tr("Ask me", "Pregúntame"), Icon::SHIELD, Ask(true))
                    .selected(chat.ask),
                Row::new(
                    self.tr("Use judgment", "Usar criterio"),
                    Icon::SHIELD,
                    Ask(false),
                )
                .selected(!chat.ask)
                .sub(self.tr(
                    "Read-only access stays in place",
                    "Se mantiene el acceso de solo lectura",
                )),
            ],
            Menu::Pending => rpc
                .questions
                .iter()
                .map(|q| Row::new(&q.prompt, chat_icon, Question(q.chat)))
                .collect(),
            Menu::Question => a
                .question()
                .into_iter()
                .flat_map(|q| q.choices.iter())
                .map(|s| Row::new(s, chat_icon, Answer(s.clone())))
                .collect(),
            Menu::Status => {
                let mut rows = vec![
                    Row::new(read, folder, Open(Menu::Projects)).detail(
                        b.project()
                            .map(|p| p.path.display().to_string())
                            .unwrap_or_default(),
                    ),
                    Row::new(chat.provider.name(), provider, Open(Menu::Accounts))
                        .detail(model.map_or(chat.provider.name(), |m| &m.name)),
                ];
                if chat.handoff.is_some() {
                    rows.push(Row::new(
                        self.tr("Review pending context", "Revisar contexto pendiente"),
                        Icon::SHIELD,
                        Open(Menu::ReviewContext),
                    ));
                }
                rows
            }
        };
        if self.mode == Mode::Providers {
            let next = if self.config.setup_step.is_some() {
                ContinueSetup
            } else {
                Back
            };
            // Keep both providers in place while checks and downloads finish.
            let last = if a.clients.installing()
                || a.clients.claude == State::SigningIn
                || rpc.status == Status::WaitingForLogin
            {
                Row::new(
                    self.tr("Continue in the background", "Continuar en segundo plano"),
                    Icon::BACK,
                    next,
                )
            } else if rpc.status == Status::Ready || a.clients.claude == State::Ready {
                Row::new(self.tr("Done", "Listo"), Icon::TICK, next).detail(self.provider_status())
            } else {
                Row::new(
                    self.tr("Skip for now", "Omitir por ahora"),
                    Icon::BACK,
                    next,
                )
            };
            rows.push(last);
        }
        rows
    }
    pub(super) fn agent_action(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Action::*;
        if matches!(action, None) {
            return;
        }
        if self.mode == Mode::Providers && matches!(action, Back) {
            self.back(window, cx);
            return;
        }
        let es = self.es;
        let a = &mut self.agents;
        let menu = a.menu();
        if matches!(menu, Some(Menu::Commands | Menu::Slash))
            && !matches!(action, Back)
            && let Some((start, _, _)) = agents::command(&a.book.chat().draft)
        {
            a.book.chat_mut().draft.truncate(start);
        }
        a.error = Option::None;
        let old = a.book.active;
        let save = matches!(
            action,
            Save | Remove
                | Select(_)
                | Send
                | Stop
                | Model(_, _)
                | Transfer(_)
                | DiscardContext
                | Effort(_)
                | Fast(_)
                | Ask(_)
                | New
                | Resume(_)
                | Move(true, _)
        );
        let mut close = true;
        match action {
            None => return,
            ContinueSetup => {
                self.finish_provider_setup(window, cx);
                return;
            }
            Back => {
                a.menus.pop();
                close = false;
            }
            Open(m) => {
                if matches!(m, Menu::Commands | Menu::Session | Menu::Approval)
                    || matches!(menu, Some(Menu::Commands | Menu::Slash))
                {
                    a.menus.clear();
                }
                if menu != Some(m) {
                    a.menus.push(m)
                }
                close = false;
            }
            Move(horizontal, delta) => {
                if !a.book.navigate(horizontal, delta) {
                    return;
                }
            }
            New => a.book.new_chat(),
            Resume(i) => a.book.active = i,
            Select(i) => a
                .book
                .switch_project(i.map(|i| a.book.projects[i].path.clone())),
            Add => {
                self.choose_agent_folder(cx);
                return;
            }
            Edit(i) => {
                let p = a.book.projects[i].clone();
                self.edit_agent_project(p, window, cx);
                return;
            }
            Propose(enabled) => {
                if let Some(p) = &mut a.edit {
                    p.propose = enabled
                }
                close = false
            }
            Save => {
                let Some(mut project) = a.edit.clone() else {
                    return;
                };
                project.name = a.name.read(cx).value().trim().to_owned();
                if project.name.is_empty()
                    || a.book.projects.iter().any(|p| {
                        p.path != project.path && p.name.eq_ignore_ascii_case(&project.name)
                    })
                {
                    a.error = Some(
                        if es {
                            "Elige un nombre único"
                        } else {
                            "Choose a unique name"
                        }
                        .into(),
                    );
                    cx.notify();
                    return;
                }
                let path = project.path.clone();
                if let Some(p) = a.book.projects.iter_mut().find(|p| p.path == path) {
                    *p = project
                } else {
                    a.book.projects.push(project)
                }
                a.book.switch_project(Some(path));
            }
            Remove => {
                if let Some(project) = &a.edit
                    && let Some(i) = a.book.projects.iter().position(|p| p.path == project.path)
                {
                    if a.book
                        .chats
                        .iter()
                        .any(|c| c.running && c.project.as_ref() == Some(&project.path))
                    {
                        a.error = Some(
                            if es {
                                "Hay una tarea en curso"
                            } else {
                                "Task in progress"
                            }
                            .into(),
                        );
                        cx.notify();
                        return;
                    }
                    a.book.remove_project(i);
                }
                a.menus.pop();
                close = false;
            }
            Connect => {
                if a.rpc.status == Status::Offline {
                    self.connect_agents();
                    cx.notify();
                    return;
                }
                a.rpc.login()
            }
            CancelLogin => {
                if a.rpc.status == Status::WaitingForLogin {
                    self.connect_agents();
                    cx.notify();
                    return;
                }
            }
            Client(id, task) => {
                self.client_task(id, task, cx);
                return;
            }
            Logout => {
                if a.book.chats.iter().any(|c| c.running) {
                    a.error = Some(
                        if es {
                            "Hay una tarea en curso"
                        } else {
                            "Task in progress"
                        }
                        .into(),
                    );
                    close = false;
                } else {
                    // A sign-out from Settings can precede the first chat.
                    // Load saved threads so the logout response clears their IDs.
                    a.load_book(&self.dir);
                    a.rpc.logout()
                }
            }
            Refresh => a.rpc.refresh(),
            Model(target, i) => {
                if a.book.chat().running {
                    a.error = Some(
                        if es {
                            "Detén la respuesta antes de cambiar de modelo"
                        } else {
                            "Stop the response before changing models"
                        }
                        .into(),
                    );
                } else if target != a.book.chat().provider && a.book.chat().excerpt().is_some() {
                    a.menus.push(Menu::Transfer(target, i));
                    close = false;
                } else if let Some(model) = a.models(target).get(i).cloned() {
                    a.book.choose_model(target, &model, false);
                }
            }
            Transfer(share) => {
                if let Some(Menu::Transfer(target, i)) = menu
                    && let Some(model) = a.models(target).get(i).cloned()
                {
                    a.book.choose_model(target, &model, share);
                }
            }
            DiscardContext => a.book.chat_mut().handoff = Option::None,
            Effort(value) => a.book.chat_mut().effort = Some(value),
            Fast(enabled) => a.book.chat_mut().fast = enabled,
            Ask(ask) => a.book.chat_mut().ask = ask,
            Question(i) => {
                a.book.active = i;
                a.book.chat_mut().selected = a.book.chat().messages.len().saturating_sub(1);
                a.menus = vec![Menu::Question];
                close = false
            }
            Answer(text) => {
                a.rpc.answer(old, &text);
                close = a.question().is_none();
            }
            Stop if a.book.chat().provider == Provider::Claude => {
                a.claude_turns.remove(&old);
                a.book.chat_mut().finish(false);
            }
            Stop => a.rpc.stop(&mut a.book, old),
            Send => {
                if a.question().is_some() {
                    a.menus = vec![Menu::Question];
                    close = false;
                } else if match a.book.chat().provider {
                    Provider::Claude => a.clients.claude != State::Ready,
                    Provider::Codex => a.rpc.status != Status::Ready,
                } {
                    a.menus = vec![Menu::Accounts];
                    close = false;
                } else if a.book.chat().project.as_ref().is_some_and(|p| !p.is_dir()) {
                    a.error = Some(
                        if es {
                            "Carpeta no disponible"
                        } else {
                            "Folder unavailable"
                        }
                        .into(),
                    );
                } else if a.book.chat().provider == Provider::Claude {
                    if a.book.chat().running || a.book.chat().draft.trim().is_empty() {
                        return;
                    }
                    let home = self.dir.join("claude");
                    let ui = self.worker.ui.clone();
                    let turn = a.book.chat().messages.len() + 1;
                    let start = claude::Turn::start(
                        &mut a.book,
                        home.join("empty"),
                        move || runtime::executable(Provider::Claude, &home),
                        move |packet| {
                            let _ = ui.try_send(super::Event::ClaudePacket(old, turn, packet));
                        },
                    );
                    match start {
                        Ok(handle) => {
                            a.claude_turns.insert(old, handle);
                        }
                        Err(_) => a.error = Some(
                            if es {
                                "No se pudo iniciar Claude Code. Revisa el proyecto y el modelo."
                            } else {
                                "Could not start Claude Code. Check the project and model."
                            }
                            .into(),
                        ),
                    }
                } else if !a.book.chat().draft.trim().is_empty()
                    && !a.book.chat().running
                    && !a.rpc.start(&mut a.book)
                {
                    a.error = Some(
                        if es {
                            "Selecciona un modelo disponible"
                        } else {
                            "Select an available model"
                        }
                        .into(),
                    );
                    a.menus = vec![Menu::Provider];
                    close = false;
                }
            }
        }
        a.reset_list();
        a.flush();
        if self.mode == Mode::Providers {
            self.rows_revision += 1;
        } else {
            if close {
                a.menus.clear()
            }
            a.sync(es, window, cx);
        }
        if save {
            a.persist(&self.dir);
        }
        if menu != a.menu() && matches!(a.menu(), Some(Menu::Accounts | Menu::Provider)) {
            self.check_clients(cx);
        } else if old != a.book.active
            && a.book.chat().provider == Provider::Codex
            && a.rpc.status == Status::Offline
        {
            self.client_task(Provider::Codex, Task::Check, cx);
        }
        cx.notify();
    }
}
