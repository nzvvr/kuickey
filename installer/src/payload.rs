//! Prepare an entire, verified bundle before touching a working installation.
//! Keep the backup until NSIS has also verified the per-user registration.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug)]
pub struct Failure {
    pub step: &'static str,
    pub source: io::Error,
}

type Result<T> = std::result::Result<T, Failure>;

fn at<T>(step: &'static str, result: io::Result<T>) -> Result<T> {
    result.map_err(|source| Failure { step, source })
}

fn retry<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut delay = Duration::from_millis(100);
    loop {
        match operation() {
            // Windows may still be releasing the image after the tray icon disappears.
            Err(e)
                if matches!(e.raw_os_error(), Some(5 | 32 | 33 | 1224))
                    && Instant::now() < deadline =>
            {
                thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(600));
            }
            other => return other,
        }
    }
}

fn verify(path: &Path, expected: &str) -> io::Result<()> {
    let mut file = retry(|| File::open(path))?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    let actual = hash.finalize();
    if expected.len() != 64
        || !expected.is_ascii()
        || actual.iter().enumerate().any(|(i, byte)| {
            u8::from_str_radix(&expected[2 * i..2 * i + 2], 16).ok() != Some(*byte)
        })
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

#[derive(Debug)]
pub struct Transaction {
    scratch: PathBuf,
    changed: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Transaction {
    pub fn deploy(bundle: &Path, dir: &Path, expected: &str) -> Result<Self> {
        at(
            "verify-package",
            verify(&bundle.join("shortcnt.exe"), expected),
        )?;
        at("install-directory", fs::create_dir_all(dir))?;
        let scratch = dir.join(format!(".update-{}", std::process::id()));
        at("workspace", fs::create_dir(&scratch))?;
        let mut tx = Self {
            scratch,
            changed: vec![],
        };
        if let Err(failure) = tx.apply(bundle, dir, expected) {
            tx.rollback()?;
            return Err(failure);
        }
        Ok(tx)
    }

    fn apply(&mut self, bundle: &Path, dir: &Path, expected: &str) -> Result<()> {
        let mut names: Vec<PathBuf> = ["LICENSE", "Geist-OFL.txt", "Uninstall.exe"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let icons = Path::new("papirus");
        for entry in at("list-icons", fs::read_dir(bundle.join(icons)))? {
            let entry = at("read-icon", entry)?;
            if !at("icon-type", entry.file_type())?.is_file() {
                return at("icon-type", Err(io::ErrorKind::InvalidData.into()));
            }
            names.push(icons.join(entry.file_name()));
        }
        names.push("shortcnt.exe".into());
        // Work on the install volume even when %TEMP% is on a different drive.
        for (i, name) in names.iter().enumerate() {
            let staged = self.scratch.join(format!("new-{i}"));
            at("stage", retry(|| fs::copy(bundle.join(name), &staged)))?;
        }
        let icon_dir = dir.join(icons);
        at("icon-directory", fs::create_dir_all(&icon_dir))?;
        if at("icon-directory", icon_dir.symlink_metadata())?
            .file_type()
            .is_symlink()
        {
            return at("icon-directory", Err(io::ErrorKind::InvalidInput.into()));
        }
        for (i, name) in names.iter().enumerate() {
            let dest = dir.join(name);
            let exe = name == Path::new("shortcnt.exe");
            let staged = self.scratch.join(format!("new-{i}"));
            if exe {
                at("verify-staged", verify(&staged, expected))?;
            }
            let backup = if at("inspect", dest.try_exists())? {
                if !at("inspect", dest.symlink_metadata())?.is_file() {
                    return at("inspect", Err(io::ErrorKind::InvalidInput.into()));
                }
                let old = self.scratch.join(format!("old-{i}"));
                // Move the previous image aside first. Do not overwrite an image in use.
                at(
                    if exe {
                        "backup-launcher"
                    } else {
                        "backup-resource"
                    },
                    retry(|| fs::rename(&dest, &old)),
                )?;
                Some(old)
            } else {
                None
            };
            self.changed.push((dest.clone(), backup));
            at(
                if exe {
                    "install-launcher"
                } else {
                    "install-resource"
                },
                retry(|| fs::rename(&staged, &dest)),
            )?;
        }
        at(
            "verify-installed",
            verify(&dir.join("shortcnt.exe"), expected),
        )
    }

    pub fn rollback(self) -> Result<()> {
        let mut failed = None;
        for (dest, old) in self.changed.iter().rev() {
            let result = match old {
                Some(path) => retry(|| fs::rename(path, dest)),
                None => retry(|| fs::remove_file(dest)).or_else(|e| {
                    if e.kind() == io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(e)
                    }
                }),
            };
            if let Err(e) = result {
                failed = Some(e);
            }
        }
        // Never delete an unrestored backup.
        if let Some(source) = failed {
            return Err(Failure {
                step: "rollback",
                source,
            });
        }
        self.commit();
        Ok(())
    }

    pub fn commit(self) {
        let _ = fs::remove_dir_all(self.scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SHA: &str = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("ocaso-{name}-{}", std::process::id()));
        let dir = root.join("Shortcnt");
        let bundle = root.join("new version");
        fs::create_dir_all(bundle.join("papirus")).unwrap();
        fs::create_dir_all(dir.join("papirus")).unwrap();
        for path in [
            "LICENSE",
            "Geist-OFL.txt",
            "Uninstall.exe",
            "papirus/icon.svg",
            "shortcnt.exe",
        ] {
            fs::write(bundle.join(path), b"abc").unwrap();
        }
        for path in [
            "LICENSE",
            "papirus/icon.svg",
            "shortcnt.exe",
            "papirus/custom.svg",
        ] {
            fs::write(dir.join(path), b"alpha.4").unwrap();
        }
        (root, dir, bundle)
    }

    #[test]
    fn invalid_payload_never_touches_the_installation() {
        let (root, dir, bundle) = fixture("verify");
        for digest in ["", &"0".repeat(64)] {
            let failure = Transaction::deploy(&bundle, &dir, digest).unwrap_err();
            assert_eq!(failure.step, "verify-package");
            assert_eq!(failure.source.kind(), io::ErrorKind::InvalidData);
            assert_eq!(fs::read(dir.join("shortcnt.exe")).unwrap(), b"alpha.4");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_registration_rolls_back_resources_and_executable() {
        let (root, dir, bundle) = fixture("rollback");
        let tx = Transaction::deploy(&bundle, &dir, SHA).unwrap();
        assert_eq!(fs::read(dir.join("shortcnt.exe")).unwrap(), b"abc");
        tx.rollback().unwrap();
        for path in [
            "shortcnt.exe",
            "LICENSE",
            "papirus/icon.svg",
            "papirus/custom.svg",
        ] {
            assert_eq!(fs::read(dir.join(path)).unwrap(), b"alpha.4");
        }
        assert!(!dir.join("Geist-OFL.txt").exists());
        Transaction::deploy(&bundle, &dir, SHA).unwrap().commit();
        assert_eq!(fs::read(dir.join("shortcnt.exe")).unwrap(), b"abc");
        assert_eq!(
            fs::read(dir.join("papirus/custom.svg")).unwrap(),
            b"alpha.4"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failure_midway_restores_already_changed_files() {
        let (root, dir, bundle) = fixture("partial");
        fs::create_dir(dir.join("Uninstall.exe")).unwrap();
        assert!(Transaction::deploy(&bundle, &dir, SHA).is_err());
        assert_eq!(fs::read(dir.join("LICENSE")).unwrap(), b"alpha.4");
        assert!(!dir.join("Geist-OFL.txt").exists());
        assert!(dir.join("Uninstall.exe").is_dir());
        fs::remove_dir_all(root).unwrap();
    }
}
