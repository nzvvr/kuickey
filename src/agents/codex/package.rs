//! Private Windows x64 runtime. The GitHub release, length and digest move
//! together. Never unpack a response before verifying the entire archive.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const VERSION: &str = "0.180.0";
const ARCHIVE: &str = "codex-app-server-package-x86_64-pc-windows-msvc.tar.gz";
const SIZE: u64 = 167_176_258;
const SHA256: [u8; 32] = [
    0x08, 0xbe, 0xa6, 0xb4, 0x11, 0x48, 0x35, 0x8c, 0xae, 0x01, 0xa2, 0x91, 0x58, 0xad, 0x00, 0x19,
    0xdc, 0x54, 0x23, 0x08, 0x0c, 0x97, 0x2c, 0x6e, 0xc5, 0xa8, 0x3a, 0x25, 0x92, 0x76, 0xa9, 0xf4,
];
const ENTRY: &str = "bin/codex-app-server.exe";
#[cfg(windows)]
pub const DOWNLOAD_MB: u64 = SIZE / 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    Download,
    Integrity,
    Storage,
    Extract,
}

fn directory(home: &Path) -> PathBuf {
    home.join("runtime").join(VERSION)
}

pub fn installed(home: &Path) -> Option<PathBuf> {
    entry(&directory(home))
}

fn entry(dir: &Path) -> Option<PathBuf> {
    let complete = [
        ENTRY,
        "codex-package.json",
        "bin/codex-exec-server.exe",
        "bin/codex-code-mode-host.exe",
        "codex-resources/codex-command-runner.exe",
        "codex-resources/codex-windows-sandbox-setup.exe",
        "codex-path/rg.exe",
    ]
    .iter()
    .all(|file| dir.join(file).is_file());
    complete.then(|| dir.join(ENTRY))
}

// Resolve Windows' built-in curl and tar from System32, never the current
// project or a PATH shim. Only fixed arguments and app-owned paths are used.
#[cfg(windows)]
fn system_tool(name: &str) -> std::io::Result<Command> {
    use std::os::windows::{ffi::OsStringExt, process::CommandExt};
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buf = [0u16; 1024];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(std::io::Error::last_os_error());
    }
    let dir = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
    let mut cmd = Command::new(dir.join(format!("{name}.exe")));
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    Ok(cmd)
}

#[cfg(all(test, not(windows)))]
fn system_tool(name: &str) -> std::io::Result<Command> {
    Ok(Command::new(name))
}

fn receive(
    mut source: impl Read,
    mut file: impl Write,
    size: u64,
    expected: [u8; 32],
    mut progress: impl FnMut(u8),
) -> Result<(), SetupError> {
    let mut hash = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total = 0;
    let mut previous = 0;
    loop {
        let n = source.read(&mut buf).map_err(|_| SetupError::Download)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > size {
            return Err(SetupError::Integrity);
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|_| SetupError::Storage)?;
        let percent = (total * 100 / size).min(99) as u8;
        if percent != previous {
            previous = percent;
            progress(percent);
        }
    }
    if total != size || hash.finalize()[..] != expected {
        return Err(SetupError::Integrity);
    }
    file.flush().map_err(|_| SetupError::Storage)?;
    progress(100);
    Ok(())
}

#[cfg(windows)]
fn download(file: File, progress: impl FnMut(u8)) -> Result<(), SetupError> {
    let url =
        format!("https://github.com/openai/codex/releases/download/rust-v{VERSION}/{ARCHIVE}");
    let mut child = system_tool("curl")
        .map_err(|_| SetupError::Download)?
        .args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "20",
            "--max-time",
            "900",
        ])
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| SetupError::Download)?;
    let result = receive(
        child.stdout.take().expect("piped stdout"),
        file,
        SIZE,
        SHA256,
        progress,
    );
    if result.is_err() && child.try_wait().ok().flatten().is_none() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| SetupError::Download)?;
    if !status.success() && result != Err(SetupError::Storage) {
        return Err(SetupError::Download);
    }
    result
}

fn stage(
    home: &Path,
    fetch: impl FnOnce(File) -> Result<(), SetupError>,
) -> Result<(), SetupError> {
    if installed(home).is_some() {
        return Ok(());
    }
    let dest = directory(home);
    let runtime = home.join("runtime");
    fs::create_dir_all(&runtime).map_err(|_| SetupError::Storage)?;
    let temporary = runtime.join(format!(".install-{}", std::process::id()));
    fs::create_dir(&temporary).map_err(|_| SetupError::Storage)?;
    let result = (|| {
        let archive = temporary.join(ARCHIVE);
        fetch(File::create_new(&archive).map_err(|_| SetupError::Storage)?)?;
        let unpacked = temporary.join("runtime");
        fs::create_dir(&unpacked).map_err(|_| SetupError::Storage)?;
        let status = system_tool("tar")
            .map_err(|_| SetupError::Extract)?
            .env_remove("TAR_OPTIONS")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&unpacked)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| SetupError::Extract)?;
        if !status.success() || entry(&unpacked).is_none() {
            return Err(SetupError::Extract);
        }
        // A failed download must leave any previously installed version intact.
        if dest.exists() {
            fs::rename(&dest, temporary.join("incomplete")).map_err(|_| SetupError::Storage)?;
        }
        fs::rename(unpacked, dest).map_err(|_| SetupError::Storage)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temporary);
    result
}

#[cfg(windows)]
pub fn install(home: &Path, progress: impl FnMut(u8)) -> Result<(), SetupError> {
    stage(home, |file| download(file, progress))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_verified_bytes_reach_extraction() {
        let expected: [u8; 32] = Sha256::digest(b"abc").into();
        for data in [b"ab".as_slice(), b"abd", b"abcd"] {
            let mut updates = vec![];
            assert_eq!(
                receive(data, Vec::new(), 3, expected, |n| updates.push(n)),
                Err(SetupError::Integrity)
            );
            assert!(!updates.contains(&100));
        }
        let mut updates = vec![];
        receive(&b"abc"[..], Vec::new(), 3, expected, |n| updates.push(n)).unwrap();
        assert_eq!(updates.last(), Some(&100));
    }
    #[test]
    fn failed_setup_keeps_other_versions_and_removes_partial_files() {
        let root = std::env::temp_dir().join(format!("shortcnt-failed-{}", std::process::id()));
        fs::create_dir_all(root.join("runtime/old")).unwrap();
        let result = stage(&root, |_| Err(SetupError::Download));
        assert_eq!(result, Err(SetupError::Download));
        assert!(installed(&root).is_none());
        assert!(root.join("runtime/old").is_dir());
        assert_eq!(fs::read_dir(root.join("runtime")).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "requires the pinned official Windows archive in target/"]
    fn official_package_installs_once_without_running_the_binary() {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        let home = target.join(format!("test-package-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        stage(&home, |f| {
            receive(
                File::open(target.join(ARCHIVE)).unwrap(),
                f,
                SIZE,
                SHA256,
                |_| {},
            )
        })
        .unwrap();
        assert!(installed(&home).unwrap().ends_with(ENTRY));
        stage(&home, |_| panic!("duplicate download")).unwrap();
        fs::remove_dir_all(home).unwrap();
    }
}
