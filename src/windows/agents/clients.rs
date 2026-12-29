//! Local CLI discovery and opt-in installation. Workers carry a generation so
//! leaving setup or disabling agents cannot revive a stale connection.
use super::{Context, Event, Mode, Panel, Status};
use shortcnt::agents::{
    Provider,
    runtime::{self, State, Task},
};
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Clients {
    pub codex: State,
    pub claude: State,
    generation: u64,
}

impl Clients {
    fn state(&mut self, id: Provider) -> &mut State {
        match id {
            Provider::Codex => &mut self.codex,
            Provider::Claude => &mut self.claude,
        }
    }
    pub fn installing(&self) -> bool {
        matches!(self.codex, State::Installing(_)) || matches!(self.claude, State::Installing(_))
    }
    pub fn reset(&mut self) {
        *self = Self {
            generation: self.generation + 1,
            ..Default::default()
        };
    }
}

pub(in crate::platform) struct ClientEvent {
    id: Provider,
    generation: u64,
    state: State,
}

fn wait_for_exit(child: &mut std::process::Child, timeout: Duration) -> Option<i32> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn claude_status(mut cmd: Command) -> State {
    // Don't read the credentials file or keep the JSON response. Claude's
    // official status command supplies a documented signed-in exit code.
    let Ok(mut child) = cmd
        .args(["auth", "status"])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return State::Unavailable;
    };
    match wait_for_exit(&mut child, Duration::from_secs(12)) {
        Some(0) => State::Ready,
        Some(1) => State::SignedOut,
        _ => State::Installed,
    }
}

fn run(id: Provider, home: &Path, task: Task, progress: impl FnMut(u8)) -> State {
    if task == Task::Install
        && let Err(error) = runtime::install(id, home, progress)
    {
        return State::Failed(error);
    }
    let Some(mut command) = runtime::executable(id, home) else {
        return State::Missing;
    };
    if id == Provider::Codex {
        return State::Installed;
    }
    // Sign-in and status checks must never run inside a selected repository.
    let cwd = home.join("empty");
    if std::fs::create_dir_all(&cwd).is_err() {
        return State::Unavailable;
    }
    command.current_dir(&cwd);
    if task == Task::Login {
        let Ok(mut child) = command
            .args(["auth", "login"])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return State::Unavailable;
        };
        wait_for_exit(&mut child, Duration::from_secs(300));
        return runtime::executable(id, home).map_or(State::Missing, |mut cli| {
            cli.current_dir(cwd);
            claude_status(cli)
        });
    }
    claude_status(command)
}

impl Panel {
    pub(super) fn check_clients(&mut self, cx: &mut Context<Self>) {
        if self.agents.rpc.status == Status::Offline {
            self.client_task(Provider::Codex, Task::Check, cx);
        }
        self.client_task(Provider::Claude, Task::Check, cx);
    }

    pub(super) fn client_task(&mut self, id: Provider, task: Task, cx: &mut Context<Self>) {
        let clients = &mut self.agents.clients;
        let generation = clients.generation;
        let slot = clients.state(id);
        let previous = *slot;
        let Some(next) = previous.begin(task) else {
            return;
        };
        *slot = next;
        let home = self.dir.join(id.client());
        let ui = self.worker.ui.clone();
        let worker = thread::Builder::new()
            .name(format!("{}-setup", id.client()))
            .spawn(move || {
                let notify = |state| {
                    let _ = ui.try_send(Event::Client(ClientEvent {
                        id,
                        generation,
                        state,
                    }));
                };
                let result = run(id, &home, task, |percent| {
                    notify(State::Installing(percent))
                });
                notify(result);
            });
        if worker.is_err() {
            *slot = State::Unavailable
        }
        self.rows_revision += 1;
        cx.notify();
    }

    pub(in crate::platform) fn client_event(
        &mut self,
        event: ClientEvent,
        window: &mut super::Window,
        cx: &mut Context<Self>,
    ) {
        let clients = &mut self.agents.clients;
        if clients.generation != event.generation {
            return;
        }
        let previous = std::mem::replace(clients.state(event.id), event.state);
        if previous == State::SigningIn
            && !self.visible
            && self.config.setup_step == Some(shortcnt::settings::SetupStep::Provider)
        {
            self.show(true, Instant::now(), window, cx);
            return;
        }
        if event.id == Provider::Codex
            && event.state == State::Installed
            && self.agents.rpc.status == Status::Offline
            && self.config.agents_enabled
        {
            self.connect_agents();
        }
        if !matches!(event.state, State::Installing(_)) {
            if self.mode == Mode::Agents
                && self.agents.menu().is_none()
                && self.agents.prefer_available_client()
            {
                self.agents.sync(self.es, window, cx);
            }
            self.rows_revision += 1;
        }
        if matches!(self.mode, Mode::Agents | Mode::Providers | Mode::Settings) {
            cx.notify()
        }
    }

    pub(in crate::platform) fn provider_status(&self) -> &'static str {
        let a = &self.agents;
        if a.clients.installing() {
            return self.tr("Installing…", "Instalando…");
        }
        match (a.rpc.status, a.clients.claude) {
            (Status::Ready, State::Ready) => "OpenAI, Anthropic",
            (Status::Ready, _) => self.tr("OpenAI connected", "OpenAI conectado"),
            (_, State::Ready) => self.tr("Claude Code connected", "Claude Code conectado"),
            (Status::WaitingForLogin, _) | (_, State::SigningIn) => {
                self.tr("Waiting for sign-in", "Esperando inicio de sesión")
            }
            _ => "OpenAI, Anthropic",
        }
    }
}
