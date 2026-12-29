//! The installer runs in its own process. The launcher saves its state, starts
//! this process and exits. Only wait for the caller, never terminate a process.
use crate::payload::{Failure, Transaction};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::Mutex,
    time::SystemTime,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, ERROR_MORE_DATA, WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    System::{
        RestartManager::*,
        Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    },
};

static UPDATE: Mutex<Option<Transaction>> = Mutex::new(None);

pub fn log(step: &str, code: i32, owners: &[u32]) {
    let Some(home) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = PathBuf::from(home).join("Shortcnt");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("update.log");
    let reset = path.metadata().is_ok_and(|m| m.len() > 65536);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .write(true)
        .append(!reset)
        .truncate(reset)
        .open(path)
    {
        let time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(
            file,
            "{time} setup={}: {step} win32={code} holders={owners:?}",
            std::process::id()
        );
    }
}

pub fn wait_for_exit(value: &str) -> bool {
    let Ok(pid) = value.parse::<u32>() else {
        return false;
    };
    if pid == 0 || pid == std::process::id() {
        return false;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            let code = io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or_default();
            if code as u32 == ERROR_INVALID_PARAMETER {
                return true;
            } // Already exited.
            log("open-process", code, &[]);
            return false;
        }
        let result = WaitForSingleObject(handle, 30000);
        let code = io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or_default();
        CloseHandle(handle);
        if result != WAIT_OBJECT_0 {
            log(
                "wait-for-exit",
                if result == WAIT_TIMEOUT { 258 } else { code },
                &[],
            );
            return false;
        }
    }
    true
}

// Restart Manager identifies processes using this specific file. Never ask
// unrelated applications or services to shut down.
fn holders(path: &Path) -> Vec<u32> {
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    let mut pids = vec![];
    unsafe {
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return pids;
        }
        if RmRegisterResources(session, 1, &path.as_ptr(), 0, null(), 0, null()) == 0 {
            let (mut count, mut needed, mut reason) = (0, 0, 0);
            if RmGetList(session, &mut needed, &mut count, null_mut(), &mut reason)
                == ERROR_MORE_DATA
            {
                count = needed.min(128);
                let mut info = vec![RM_PROCESS_INFO::default(); count as usize];
                if RmGetList(
                    session,
                    &mut needed,
                    &mut count,
                    info.as_mut_ptr(),
                    &mut reason,
                ) == 0
                {
                    pids.extend(
                        info.iter()
                            .take(count as usize)
                            .map(|p| p.Process.dwProcessId),
                    );
                }
            }
        }
        RmEndSession(session);
    }
    pids
}

fn report(e: Failure, dir: &Path) -> i32 {
    let code = e.source.raw_os_error().unwrap_or_default();
    let pids = if matches!(code, 5 | 32 | 33 | 1224) {
        holders(&dir.join("shortcnt.exe"))
    } else {
        vec![]
    };
    log(e.step, code, &pids);
    match (e.step, code) {
        ("rollback", _) => 5,
        (_, 32 | 33 | 1224) => 2,
        (_, 5) => 3,
        ("verify-package" | "verify-staged" | "verify-installed", 0) => 4,
        _ => 0,
    }
}

pub fn deploy(bundle: &Path, dir: &Path, digest: &str) -> i32 {
    let mut state = UPDATE.lock().unwrap();
    if state.is_some() {
        return 0;
    }
    match Transaction::deploy(bundle, dir, digest) {
        Ok(tx) => {
            *state = Some(tx);
            1
        }
        Err(e) => report(e, dir),
    }
}

pub fn finish(dir: &Path, success: bool) -> i32 {
    if let Some(tx) = UPDATE.lock().unwrap().take() {
        if success {
            tx.commit();
            log("installed", 0, &[]);
        } else if let Err(e) = tx.rollback() {
            return report(e, dir);
        } else {
            log("restored", 0, &[]);
        }
    }
    1
}
