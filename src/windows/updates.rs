//! Explicit, background update checks. The downloaded NSIS process hosts the
//! Rust installer, so the running app never overwrites or terminates itself.
use super::{Event, Mode, Panel, settings, shell};
use crate::update::{INSTALLER, LIMIT, Package};
use gpui::{Context, Window};
use shortcnt::system_tool::system_tool;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(super) enum State {
    Idle,
    Checking,
    Downloading,
    Current,
    Ready(Prepared),
    Failed,
}

pub(super) struct Prepared {
    pub version: String,
    path: PathBuf,
    // Keep the verified image open with no write/delete sharing until spawn.
    _guard: File,
    pub on_exit: bool,
}

fn fetch(url: &str, limit: usize) -> io::Result<Vec<u8>> {
    let mut child = system_tool("curl")?
        .args([
            "-q",
            "--silent",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            "--user-agent",
            concat!("Shortcnt/", env!("CARGO_PKG_VERSION")),
        ])
        .arg(url)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut data = vec![];
    let read = child
        .stdout
        .take()
        .unwrap()
        .take((limit + 1) as u64)
        .read_to_end(&mut data);
    if read.is_err() || data.len() > limit {
        let _ = child.kill();
    }
    let status = child.wait()?;
    read?;
    if !status.success() || data.len() > limit {
        return Err(io::Error::other("download"));
    }
    Ok(data)
}

fn prepare(dir: &Path, downloading: impl FnOnce()) -> Result<Option<Prepared>, &'static str> {
    let data = fetch(
        "https://api.github.com/repos/nzvvr/shortcnt/releases?per_page=30",
        2_000_000,
    )
    .map_err(|_| "check")?;
    let Some(package) = Package::select(&data, env!("CARGO_PKG_VERSION"))? else {
        return Ok(None);
    };
    downloading();
    let url = format!(
        "https://github.com/nzvvr/shortcnt/releases/download/v{}/{INSTALLER}",
        package.version
    );
    let bytes = fetch(&url, LIMIT).map_err(|_| "download")?;
    if !package.verify(&bytes) {
        return Err("verify-download");
    }
    cache(dir, package, &bytes).map(Some)
}

fn cache(dir: &Path, package: Package, bytes: &[u8]) -> Result<Prepared, &'static str> {
    let folder = dir.join("updates");
    fs::create_dir_all(&folder).map_err(|_| "cache")?;
    let path = folder.join("Shortcnt-setup.exe");
    let temp = folder.join(format!("download-{}.part", std::process::id()));
    let mut out = File::create_new(&temp).map_err(|_| "create")?;
    let saved = out.write_all(bytes).and_then(|_| out.sync_all());
    drop(out);
    if saved.and_then(|_| fs::rename(&temp, &path)).is_err() {
        let _ = fs::remove_file(temp);
        return Err("save");
    }
    let mut guard = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .map_err(|_| "open")?;
    let mut stored = vec![];
    (&mut guard)
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut stored)
        .map_err(|_| "read")?;
    if !package.verify(&stored) {
        return Err("verify-cache");
    }
    Ok(Prepared {
        version: format!("v{}", package.version),
        path,
        _guard: guard,
        on_exit: false,
    })
}

fn log(dir: &Path, step: &str, code: Option<i32>) {
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("update.log"))
    {
        let _ = writeln!(
            file,
            "shortcnt={} step={step} win32={}",
            env!("CARGO_PKG_VERSION"),
            code.unwrap_or(-1)
        );
    }
}

impl Panel {
    pub(super) fn check_update(&mut self, cx: &mut Context<Self>) {
        if matches!(self.update, State::Checking | State::Downloading) {
            return;
        }
        if !shell::installed_launcher() {
            cx.open_url("https://github.com/nzvvr/shortcnt/releases");
            return;
        }
        self.update = State::Checking;
        self.status = None;
        let send = self.worker.ui.clone();
        let dir = self.dir.clone();
        let task = std::thread::Builder::new()
            .name("shortcnt-update".into())
            .spawn(move || {
                let result = prepare(&dir, || {
                    let _ = send.try_send(Event::Update(State::Downloading));
                });
                let state = match result {
                    Ok(Some(ready)) => State::Ready(ready),
                    Ok(None) => State::Current,
                    Err(step) => {
                        log(&dir, step, None);
                        State::Failed
                    }
                };
                let _ = send.try_send(Event::Update(state));
            });
        if let Err(e) = task {
            log(&self.dir, "start-worker", e.raw_os_error());
            self.update = State::Failed;
        }
        cx.notify();
    }

    pub(super) fn quit_or_update(
        &mut self,
        restart: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let State::Ready(ready) = &self.update else {
            self.agents.shutdown(&self.dir);
            cx.quit();
            return;
        };
        if !restart && !ready.on_exit {
            self.agents.shutdown(&self.dir);
            cx.quit();
            return;
        }
        if self.choosing || self.agents.busy_for_update() {
            self.show(true, std::time::Instant::now(), window, cx);
            self.note(
                "Finish active work before updating",
                "Termina las tareas activas antes de actualizar",
            );
            cx.notify();
            return;
        }
        if !self.agents.save_for_update(&self.dir)
            || settings::save(&self.dir.join("config.toml"), &self.config).is_err()
            || settings::save(&self.dir.join("preferences.toml"), &*self.prefs).is_err()
        {
            log(&self.dir, "save-state", None);
            self.show(true, std::time::Instant::now(), window, cx);
            self.write_error();
            cx.notify();
            return;
        }
        let result = Command::new(&ready.path)
            .arg("/S")
            .arg(format!("/SHORTCNT-PID={}", std::process::id()))
            .arg(format!("/SHORTCNT-RESTART={}", u8::from(restart)))
            .current_dir(&self.dir)
            .spawn();
        match result {
            Ok(_) => cx.quit(),
            Err(e) => {
                log(&self.dir, "start-setup", e.raw_os_error());
                self.update = State::Failed;
                self.rows_revision += 1;
                self.show(true, std::time::Instant::now(), window, cx);
                self.note("Could not start setup", "No se pudo iniciar el instalador");
                cx.notify();
            }
        }
    }

    pub(super) fn receive_update(&mut self, state: State, cx: &mut Context<Self>) {
        if matches!(state, State::Ready(_)) {
            self.rows_revision += 1;
            if matches!(self.mode, Mode::Settings | Mode::Capture)
                && let Some(index) = self
                    .options()
                    .iter()
                    .position(|s| matches!(s, super::interaction::Setting::Update))
                && self.cursor > index
            {
                self.cursor += 1;
            }
        }
        self.update = state;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_setup_is_verified_and_locked_until_handoff() {
        let dir = std::env::temp_dir().join(format!("shortcnt-update-{}", std::process::id()));
        let list = br#"[{"tag_name":"v0.1.0-alpha.10","draft":false,"prerelease":true,"assets":[
            {"name":"shortcnt-windows-x64-setup.exe","size":3,
             "digest":"sha256:a3bd788ccdb968f5c1d674c899a4b2fb5aa052ff41772ea2b9a26c38dbb9c134"}
        ]}]"#;
        let package = || Package::select(list, "0.1.0-alpha.4").unwrap().unwrap();
        assert!(cache(&dir, package(), b"MZ2").is_err());
        let ready = cache(&dir, package(), b"MZ1").unwrap();
        assert_eq!(ready.version, "v0.1.0-alpha.10");
        assert!(!ready.on_exit);
        assert!(fs::write(&ready.path, b"changed").is_err());
        assert!(fs::remove_file(&ready.path).is_err());
        drop(ready);
        fs::remove_dir_all(dir).unwrap();
    }
}
