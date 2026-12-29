//! Native Windows clients. Probe on a worker, never while painting a menu.
//! User installations take priority over private, versioned downloads.
use super::codex::package::{self, SetupError};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
};

use super::Provider;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    Missing,
    Installing(u8),
    Failed(SetupError),
    Installed,
    SignedOut,
    SigningIn,
    Ready,
    Unavailable,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Task {
    Check,
    Install,
    Login,
}

impl State {
    /// Ignore stale menu actions and keep one worker per provider.
    pub fn begin(self, task: Task) -> Option<Self> {
        use State::*;
        match (self, task) {
            (Checking | Installing(_) | SigningIn, _) => None,
            (Missing | Failed(_), Task::Install) => Some(Installing(0)),
            (SignedOut, Task::Login) => Some(SigningIn),
            (_, Task::Check) => Some(Checking),
            _ => None,
        }
    }
}

impl Provider {
    #[cfg(windows)]
    pub fn download_mb(self) -> u64 {
        match self {
            Self::Codex => package::DOWNLOAD_MB,
            Self::Claude => CLAUDE_SIZE / 1_000_000,
        }
    }
}

// Published in https://downloads.claude.ai/claude-code-releases/2.1.352/manifest.json (win32-x64).
const CLAUDE_VERSION: &str = "2.1.352";
const CLAUDE_SIZE: u64 = 321_807_008;
const CLAUDE_SHA256: [u8; 32] = [
    0x43, 0x02, 0xcb, 0xd6, 0x69, 0x7c, 0xfa, 0x9e, 0x0d, 0x91, 0xc2, 0x68, 0x09, 0x29, 0x68, 0xc0,
    0xb1, 0xb0, 0xb4, 0xe4, 0xa3, 0x86, 0x50, 0x00, 0xd8, 0x7e, 0x0d, 0x8c, 0x83, 0x81, 0xa7, 0xe7,
];

fn claude_path(home: &Path) -> PathBuf {
    home.join("runtime").join(CLAUDE_VERSION).join("claude.exe")
}

fn claude_installed(home: &Path) -> Option<PathBuf> {
    let path = claude_path(home);
    let metadata = path.metadata().ok()?;
    (metadata.is_file() && metadata.len() == CLAUDE_SIZE).then_some(path)
}

fn stage_claude(
    home: &Path,
    fetch: impl FnOnce(File) -> Result<(), SetupError>,
) -> Result<(), SetupError> {
    if claude_installed(home).is_some() {
        return Ok(());
    }
    let dest = claude_path(home);
    fs::create_dir_all(dest.parent().unwrap()).map_err(|_| SetupError::Storage)?;
    // The final executable name only becomes visible after the digest matches.
    let tmp = dest.with_file_name(format!(".claude-{}.part", std::process::id()));
    let file = File::create_new(&tmp).map_err(|_| SetupError::Storage)?;
    let result = fetch(file).and_then(|()| fs::rename(&tmp, dest).map_err(|_| SetupError::Storage));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn resolve(id: Provider, home: &Path, dirs: &[PathBuf]) -> Option<Command> {
    let (exe, module, entry) = match id {
        Provider::Codex => ("codex.exe", "@openai/codex", "bin/codex.js"),
        Provider::Claude => ("claude.exe", "@anthropic-ai/claude-code", "cli.js"),
    };
    let paths = || dirs.iter().filter(|d| d.is_absolute());
    for dir in paths() {
        let binary = dir.join(exe);
        if binary.is_file() {
            let mut command = Command::new(binary);
            if id == Provider::Codex {
                command.arg("app-server");
            }
            return Some(command);
        }
        // New Claude npm packages ship a native entry. Older versions use
        // cli.js. Neither requires invoking a .cmd shim through a shell.
        let module_dir = dir.join("node_modules").join(module);
        if id == Provider::Claude {
            let native = module_dir.join("bin/claude.exe");
            if native.is_file() {
                return Some(Command::new(native));
            }
        }
        let script = module_dir.join(entry);
        if script.is_file()
            && let Some(node) = paths().map(|p| p.join("node.exe")).find(|p| p.is_file())
        {
            let mut command = Command::new(node);
            command.arg(script);
            if id == Provider::Codex {
                command.arg("app-server");
            }
            return Some(command);
        }
    }
    // The standalone Codex App Server doesn't take the CLI's app-server subcommand.
    match id {
        Provider::Codex => package::installed(home),
        Provider::Claude => claude_installed(home),
    }
    .map(Command::new)
}

#[cfg(windows)]
pub fn executable(id: Provider, home: &Path) -> Option<Command> {
    let mut dirs: Vec<_> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    if let Some(user) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        dirs.push(user.join(".local/bin"));
        if id == Provider::Codex {
            dirs.push(user.join(".codex/bin"));
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        dirs.push(appdata.join("npm"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        dirs.push(local.join("Microsoft/WinGet/Links"));
    }
    resolve(id, home, &dirs)
}

#[cfg(windows)]
pub fn install(id: Provider, home: &Path, progress: impl FnMut(u8)) -> Result<(), SetupError> {
    // A CLI may have been installed externally since the menu was opened.
    if executable(id, home).is_some() {
        return Ok(());
    }
    match id {
        Provider::Codex => package::install(home, progress),
        Provider::Claude => {
            let url = format!(
                "https://downloads.claude.ai/claude-code-releases/{CLAUDE_VERSION}/win32-x64/claude.exe"
            );
            stage_claude(home, |file| {
                package::download(file, &url, CLAUDE_SIZE, CLAUDE_SHA256, progress)
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(test: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("shortcnt-{test}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn checking_signing_in_and_retries_never_trigger_a_second_download() {
        use State::*;
        assert_eq!(Unknown.begin(Task::Check), Some(Checking));
        for state in [
            Unknown,
            Checking,
            Installing(51),
            Installed,
            SignedOut,
            SigningIn,
            Ready,
            Unavailable,
        ] {
            assert_eq!(state.begin(Task::Install), None);
        }
        for state in [Missing, Failed(SetupError::Integrity)] {
            assert_eq!(state.begin(Task::Install), Some(Installing(0)));
        }
        assert_eq!(Installing(19).begin(Task::Check), None);
        assert_eq!(SignedOut.begin(Task::Login), Some(SigningIn));
        assert_eq!(SigningIn.begin(Task::Login), None);
        assert_eq!(Ready.begin(Task::Check), Some(Checking));
    }

    #[test]
    fn native_install_wins_and_incomplete_download_is_ignored() {
        let home = root("clients");
        let user = home.join("user dir");
        fs::create_dir_all(&user).unwrap();
        let managed = claude_path(&home);
        fs::create_dir_all(managed.parent().unwrap()).unwrap();
        fs::write(&managed, b"partial").unwrap();
        assert!(resolve(Provider::Claude, &home, &[]).is_none());
        File::create(&managed)
            .unwrap()
            .set_len(CLAUDE_SIZE)
            .unwrap();
        assert_eq!(
            resolve(Provider::Claude, &home, &[]).unwrap().get_program(),
            managed
        );
        for id in [Provider::Codex, Provider::Claude] {
            let exe = user.join(format!("{}.exe", id.client()));
            fs::write(&exe, b"fixture").unwrap();
            let cmd = resolve(id, &home, std::slice::from_ref(&user)).unwrap();
            assert_eq!(cmd.get_program(), exe);
            assert_eq!(cmd.get_args().count(), usize::from(id == Provider::Codex));
        }
        stage_claude(&home, |_| panic!("unexpected reinstall")).unwrap();
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn npm_uses_local_entry_point_without_a_shell() {
        let home = root("npm-client");
        for (id, path) in [
            (Provider::Codex, "node_modules/@openai/codex/bin/codex.js"),
            (
                Provider::Claude,
                "node_modules/@anthropic-ai/claude-code/cli.js",
            ),
        ] {
            let script = home.join(path);
            fs::create_dir_all(script.parent().unwrap()).unwrap();
            fs::write(&script, b"fixture").unwrap();
            fs::write(home.join("node.exe"), b"fixture").unwrap();
            let cmd = resolve(id, &home, std::slice::from_ref(&home)).unwrap();
            assert_eq!(cmd.get_program(), home.join("node.exe"));
            assert_eq!(cmd.get_args().next().unwrap(), script);
        }
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn claude_npm_binary_needs_no_node_or_shell() {
        let home = root("npm-native");
        let prefix = home.join("roaming/npm");
        let dirs = std::slice::from_ref(&prefix);
        let native = prefix.join("node_modules/@anthropic-ai/claude-code/bin/claude.exe");
        fs::create_dir_all(native.parent().unwrap()).unwrap();
        fs::write(prefix.join("claude.cmd"), b"fixture").unwrap();
        assert!(resolve(Provider::Claude, &home, dirs).is_none());
        fs::write(&native, b"fixture").unwrap();
        let cmd = resolve(Provider::Claude, &home, dirs).unwrap();
        assert_eq!(cmd.get_program(), native);
        assert_eq!(cmd.get_args().count(), 0);
        assert!(resolve(Provider::Codex, &home, dirs).is_none());
        assert!(!home.join("runtime").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn partial_claude_never_becomes_executable() {
        let home = root("claude-failed");
        let result = stage_claude(&home, |f| {
            package::receive(&b"short"[..], f, CLAUDE_SIZE, CLAUDE_SHA256, |_| {})
        });
        assert_eq!(result, Err(SetupError::Integrity));
        assert!(!claude_path(&home).exists());
        assert_eq!(
            fs::read_dir(claude_path(&home).parent().unwrap())
                .unwrap()
                .count(),
            0
        );
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    #[ignore = "requires the official pinned Claude Code executable in target/"]
    fn official_claude_installs_once_without_running_the_binary() {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        let home = target.join(format!("test-claude-{}", std::process::id()));
        let original = target.join(format!("claude-code-{CLAUDE_VERSION}-win32-x64.exe"));
        stage_claude(&home, |f| {
            package::receive(
                File::open(original).unwrap(),
                f,
                CLAUDE_SIZE,
                CLAUDE_SHA256,
                |_| {},
            )
        })
        .unwrap();
        assert_eq!(claude_installed(&home), Some(claude_path(&home)));
        stage_claude(&home, |_| panic!("duplicate download")).unwrap();
        fs::remove_dir_all(home).unwrap();
    }
}
