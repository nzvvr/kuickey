//! The unmodified Claude Code CLI owns authentication and session transcripts.
//! Shortcnt supplies one prompt on stdin and only displays assistant text.
use super::{Book, Model, Provider};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// Stable CLI aliases leave version resolution to the installed client.
pub fn models() -> &'static [Model] {
    static MODELS: LazyLock<Vec<Model>> = LazyLock::new(|| {
        [
            ("default", "Claude Code"),
            ("sonnet", "Claude Sonnet"),
            ("opus", "Claude Opus"),
            ("haiku", "Claude Haiku"),
        ]
        .into_iter()
        .map(|(id, name)| Model {
            id: id.into(),
            name: name.into(),
            fast: false,
            default: id == "default",
            default_effort: None,
            efforts: if id == "haiku" {
                vec![]
            } else {
                ["low", "medium", "high"].map(String::from).to_vec()
            },
        })
        .collect()
    });
    &MODELS
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Failure {
    Start,
    Auth,
    Limit,
    Session,
    Response,
    Cancelled,
}

#[derive(Debug)]
pub enum Packet {
    Delta(String),
    Done(Result<(String, String), Failure>),
}

struct Request {
    directory: PathBuf,
    project: bool,
    session: Option<String>,
    model: String,
    effort: Option<String>,
    instructions: String,
    prompt: String,
}

fn session_id(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

impl Request {
    fn prepare(book: &Book, empty: PathBuf) -> Result<Self, Failure> {
        let c = book.chat();
        let project = book.project();
        if c.provider != Provider::Claude
            || c.running
            || c.draft.trim().is_empty()
            || c.project.is_some() && project.is_none_or(|p| !p.path.is_dir())
        {
            return Err(Failure::Start);
        }
        if c.thread.as_ref().is_some_and(|s| !session_id(s)) {
            return Err(Failure::Session);
        }
        let model = models()
            .iter()
            .find(|m| m.id == c.model.as_deref().unwrap_or("default"))
            .ok_or(Failure::Start)?;
        if c.effort
            .as_ref()
            .is_some_and(|e| !model.efforts.contains(e))
        {
            return Err(Failure::Start);
        }
        let mut instructions = "Read only. Never modify files or execute commands.".to_string();
        if project.is_some_and(|p| p.propose) {
            instructions.push_str(" Propose changes as textual diffs.");
        }
        if c.ask {
            instructions
                .push_str(" If clarification is needed, ask the user in your reply and wait.");
        }
        Ok(Self {
            directory: c.project.clone().unwrap_or(empty),
            project: project.is_some(),
            session: c.thread.clone(),
            model: model.id.clone(),
            effort: c.effort.clone(),
            instructions,
            prompt: c.prompt(&c.draft),
        })
    }

    fn configure(&self, cmd: &mut Command) {
        // Never downgrade protection for older CLIs. In particular a project's
        // hooks, plugins and MCP servers must not run just by selecting a folder.
        cmd.current_dir(&self.directory).args([
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--restricted",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--settings",
            r#"{"disableAllHooks":true,"autoMemoryEnabled":false}"#,
            "--permission-mode",
            "dontAsk",
            "--tools",
            if self.project { "Read,Glob,Grep" } else { "" },
            "--append-system-prompt",
            &self.instructions,
        ]);
        if self.project {
            cmd.args(["--allowedTools", "Read,Glob,Grep"]);
        }
        if self.model != "default" {
            cmd.args(["--model", &self.model]);
        }
        if let Some(e) = &self.effort {
            cmd.args(["--effort", e]);
        }
        if let Some(id) = &self.session {
            cmd.args(["--resume", id]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
    }
}

fn read_stream(
    mut input: impl BufRead,
    emit: impl Fn(Packet),
) -> Result<(String, String), Failure> {
    use std::io::Read;
    let mut line = Vec::new();
    let mut error = None;
    let mut answer = None;
    loop {
        line.clear();
        let n = (&mut input)
            .take(8 * 1024 * 1024)
            .read_until(b'\n', &mut line)
            .map_err(|_| Failure::Response)?;
        if n == 0 {
            break;
        }
        if n == 8 * 1024 * 1024 {
            return Err(Failure::Response);
        }
        let v: Value = serde_json::from_slice(&line).map_err(|_| Failure::Response)?;
        match v["type"].as_str() {
            Some("stream_event") if v["event"]["delta"]["type"] == "text_delta" => {
                if let Some(delta) = v["event"]["delta"]["text"].as_str() {
                    emit(Packet::Delta(delta.to_owned()));
                }
            }
            Some("assistant") if v["error"].is_string() => {
                error = Some(match v["error"].as_str() {
                    Some("authentication_failed" | "invalid_api_key") => Failure::Auth,
                    Some("rate_limit" | "billing_error") => Failure::Limit,
                    _ => Failure::Response,
                });
            }
            Some("result") => {
                if v["is_error"] != false || v["subtype"] != "success" {
                    return Err(error.unwrap_or(Failure::Response));
                }
                let id = v["session_id"]
                    .as_str()
                    .filter(|s| session_id(s))
                    .ok_or(Failure::Session)?;
                let text = v["result"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or(Failure::Response)?;
                answer = Some((id.to_owned(), text.to_owned()));
            }
            _ => {}
        }
    }
    answer.ok_or(error.unwrap_or(Failure::Response))
}

fn run(
    mut cmd: Command,
    request: Request,
    stop: &AtomicBool,
    emit: &(impl Fn(Packet) + Sync),
) -> Result<(String, String), Failure> {
    if !request.project {
        std::fs::create_dir_all(&request.directory).map_err(|_| Failure::Start)?;
    }
    request.configure(&mut cmd);
    if stop.load(Ordering::Relaxed) {
        return Err(Failure::Cancelled);
    }
    let mut child = cmd.spawn().map_err(|_| Failure::Start)?;
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    thread::scope(|scope| {
        // Drain stdout even during a large stdin write. The supervising worker
        // can still terminate a stalled process when the panel cancels a turn.
        let writer = scope.spawn(move || input.write_all(request.prompt.as_bytes()));
        let reader = scope.spawn(move || read_stream(BufReader::new(output), emit));
        let mut closed = None;
        let status = loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Cancelled);
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    // A client that closed stdout or sent malformed events
                    // must not strand the worker or disable cancellation.
                    if reader.is_finished()
                        && closed.get_or_insert_with(std::time::Instant::now).elapsed()
                            > Duration::from_secs(2)
                    {
                        let _ = child.kill();
                        break child.wait().map_err(|_| Failure::Response)?;
                    }
                    thread::sleep(Duration::from_millis(50))
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Failure::Response);
                }
            }
        };
        let result = reader.join().map_err(|_| Failure::Response)??;
        writer
            .join()
            .map_err(|_| Failure::Start)?
            .map_err(|_| Failure::Start)?;
        if !status.success() {
            return Err(Failure::Response);
        }
        if request.session.is_some_and(|id| id != result.0) {
            return Err(Failure::Session);
        }
        Ok(result)
    })
}

/// Dropping this handle on exit or cancellation stops only this chat's process.
pub struct Turn {
    stop: Arc<AtomicBool>,
    worker: thread::JoinHandle<()>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Turn {
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn finished(&self) -> bool {
        self.worker.is_finished()
    }

    pub fn start(
        book: &mut Book,
        empty: PathBuf,
        command: impl FnOnce() -> Option<Command> + Send + 'static,
        emit: impl Fn(Packet) + Send + Sync + 'static,
    ) -> Result<Self, Failure> {
        let request = Request::prepare(book, empty)?;
        let stop = Arc::new(AtomicBool::new(false));
        let token = stop.clone();
        let worker = thread::Builder::new()
            .name("claude-turn".into())
            .spawn(move || {
                let result = command()
                    .ok_or(Failure::Start)
                    .and_then(|cmd| run(cmd, request, &token, &emit));
                emit(Packet::Done(result));
            })
            .map_err(|_| Failure::Start)?;
        book.chat_mut().submit();
        Ok(Self { stop, worker })
    }
}

impl Packet {
    /// The originating chat and message count identify the turn even after
    /// navigation, cancellation or a new message in that chat.
    pub fn apply(self, book: &mut Book, index: usize, turn: usize) -> Option<Failure> {
        let c = book.chats.get_mut(index)?;
        if !c.running || c.provider != Provider::Claude || turn != c.messages.len() {
            return None;
        }
        let message = c.messages.last_mut()?;
        match self {
            Self::Delta(delta) => message.answer.push_str(&delta),
            Self::Done(Ok((id, text))) => {
                message.answer = text;
                c.thread = Some(id);
                c.finish(true);
            }
            Self::Done(Err(error)) => {
                message.failure = Some(error);
                c.finish(false);
                return Some(error);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
