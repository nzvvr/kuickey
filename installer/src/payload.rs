//! Verify the staged binary before replacing a working installation. NSIS
//! registers the version only after we also verify the final destination.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

fn verify(path: &Path, expected: &str) -> io::Result<()> {
    let mut file = File::open(path)?;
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

pub fn install(staged: &Path, destination: &Path, expected: &str) -> io::Result<()> {
    verify(staged, expected)?;
    // Both paths are in the same folder. A locked destination must not be
    // deleted, truncated, or scheduled for replacement at next boot.
    fs::rename(staged, destination)?;
    verify(destination, expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_rejects_a_wrong_payload_then_replaces_the_previous_copy() {
        let dir = std::env::temp_dir().join(format!("ocaso-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let staged = dir.join("stage.tmp");
        let dest = dir.join("shortcnt.exe");
        fs::write(&dest, b"previous version").unwrap();
        fs::write(&staged, b"ab").unwrap();
        let digest = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
        assert!(install(&staged, &dest, digest).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"previous version");
        fs::write(&staged, b"abc").unwrap();
        assert!(install(&staged, &dest, "").is_err());
        install(&staged, &dest, digest).unwrap();
        assert!(!staged.exists());
        assert_eq!(fs::read(&dest).unwrap(), b"abc");
        fs::remove_dir_all(dir).unwrap();
    }
}
