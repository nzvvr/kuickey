use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};

pub struct Transport {
    tx: mpsc::Sender<Value>,
    worker: thread::JoinHandle<()>,
}

fn executable(_home: &Path) -> io::Result<Command> {
    #[cfg(windows)]
    if let Some(server) = super::package::installed(_home) {
        // The standalone server accepts --listen directly.
        return Ok(Command::new(server));
    }
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&dirs).filter(|d| d.is_absolute()) {
        let exe = dir.join(if cfg!(windows) { "codex.exe" } else { "codex" });
        if exe.is_file() {
            let mut cmd = Command::new(exe);
            cmd.arg("app-server");
            return Ok(cmd);
        }
        // npm installs a .cmd shim on Windows. Invoke the entry point directly
        // so paths and messages never pass through cmd.exe.
        #[cfg(windows)]
        {
            let script = dir.join("node_modules/@openai/codex/bin/codex.js");
            if script.is_file()
                && let Some(node) = std::env::split_paths(&dirs)
                    .filter(|d| d.is_absolute())
                    .map(|d| d.join("node.exe"))
                    .find(|p| p.is_file())
            {
                let mut cmd = Command::new(node);
                cmd.arg(script).arg("app-server");
                return Ok(cmd);
            }
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

fn serve(
    home: &Path,
    rx: mpsc::Receiver<Value>,
    emit: impl Fn(Value) + Send + 'static,
) -> io::Result<()> {
    // Missing runtime is a normal first-run state. Probing for it should
    // not create a Codex profile when the user defers installation.
    let mut command = executable(home)?;
    let cwd = home.join("empty");
    std::fs::create_dir_all(&cwd)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .args([
            "--listen",
            "stdio://",
            "-c",
            "model_provider=\"openai\"",
            "-c",
            "sandbox_mode=\"read-only\"",
            "-c",
            "features.default_mode_request_user_input=true",
        ])
        .current_dir(cwd)
        .env("CODEX_HOME", home)
        .env_remove("OPENAI_API_KEY")
        .env_remove("CODEX_API_KEY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(packet) = serde_json::from_str(&line) {
                emit(packet)
            }
        }
    });
    let result = loop {
        match rx.recv_timeout(std::time::Duration::from_secs(1)) {
            Ok(packet) => {
                if let Err(err) = writeln!(stdin, "{packet}").and_then(|_| stdin.flush()) {
                    break Err(err);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) if reader.is_finished() => {
                break Err(io::ErrorKind::BrokenPipe.into());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break Ok(()),
        }
    };
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    result
}
impl Transport {
    pub fn start(
        home: PathBuf,
        emit: impl Fn(Result<Value, io::ErrorKind>) + Send + Sync + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let emit = std::sync::Arc::new(emit);
        let worker = thread::spawn(move || {
            let reader = emit.clone();
            if let Err(err) = serve(&home, rx, move |v| reader(Ok(v))) {
                emit(Err(err.kind()))
            }
        });
        Self { tx, worker }
    }
    pub fn send(&self, message: Value) -> bool {
        self.tx.send(message).is_ok()
    }
    /// Wait for child cleanup only outside the UI thread. Dropping is asynchronous.
    pub fn close(self) {
        drop(self.tx);
        let _ = self.worker.join();
    }
}
