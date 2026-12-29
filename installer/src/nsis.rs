use crate::{plan::Plan, update, window};
use std::{
    ffi::c_void,
    sync::{Mutex, mpsc},
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const STEP: u32 = WM_APP + 1;
pub const FINISH: u32 = WM_APP + 2;
pub const SPANISH: u32 = 1034;
pub const ENGLISH: u32 = 1033;

// NSIS drives setup. A separate message loop keeps the window responsive
// during decompression. Join it before NSIS can unload the plug-in.
struct Session {
    hwnd: isize,
    result: mpsc::Sender<String>,
    thread: JoinHandle<Option<(bool, u32)>>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn start(language: u32, target: String, installed: String) -> i32 {
    let plan = Plan::detect(&installed, &target);
    let version = plan.version_label(&installed, &target);
    let (tx, rx) = mpsc::channel();
    let (result, completed) = mpsc::channel();
    let Ok(thread) =
        thread::Builder::new().spawn(move || window::run(language, plan, version, tx, completed))
    else {
        return -1;
    };
    match rx.recv() {
        Ok((hwnd, selected)) => {
            *SESSION.lock().unwrap() = Some(Session {
                hwnd,
                result,
                thread,
            });
            selected as i32
        }
        Err(_) => match thread.join() {
            Ok(Some(_)) => 0, // Closed before installation.
            _ => -1,          // Use the native wizard if the window could not open.
        },
    }
}

fn read(register: &[u16]) -> String {
    let len = register
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(register.len());
    String::from_utf16_lossy(&register[..len])
}

fn write(register: &mut [u16], value: i32) {
    for (dest, ch) in register
        .iter_mut()
        .zip(value.to_string().encode_utf16().chain([0]))
    {
        *dest = ch;
    }
}

/// NSIS Unicode plug-in entry point. $0 selects the operation, $1 carries
/// the version, percentage or error message. $2 holds the language ID and
/// $3 holds the installed version for start and check.
/// For install, $1 is the staging path, $2 the destination and $3 the expected digest.
///
/// # Safety
/// NSIS passes at least four writable UTF-16 registers of `size` units each.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Page(
    _: HWND,
    size: i32,
    registers: *mut u16,
    _: *mut c_void,
    _: *mut c_void,
) {
    if registers.is_null() || size < 8 {
        return;
    }
    let size = size as usize;
    let registers = unsafe { std::slice::from_raw_parts_mut(registers, 4 * size) };
    let (command, rest) = registers.split_at_mut(size);
    let (detail, rest) = rest.split_at_mut(size);
    let (language, installed) = rest.split_at_mut(size);
    match read(command).as_str() {
        "start" => {
            let selected = start(
                read(language).parse().unwrap_or(ENGLISH),
                read(detail),
                read(installed),
            );
            write(command, selected);
        }
        "check" => {
            let plan = Plan::detect(&read(installed), &read(detail));
            write(command, i32::from(plan.allowed()));
        }
        "wait" => write(command, i32::from(update::wait_for_exit(&read(detail)))),
        "log" => update::log(
            &read(detail),
            read(language).parse().unwrap_or_default(),
            &[],
        ),
        "install" => {
            let result = update::deploy(
                read(detail).as_ref(),
                read(language).as_ref(),
                &read(installed),
            );
            write(command, result);
        }
        "commit" | "rollback" => {
            let result = update::finish(read(detail).as_ref(), read(command) == "commit");
            write(command, result);
        }
        "step" => {
            if let Some(session) = SESSION.lock().unwrap().as_ref() {
                let percent = read(detail).parse::<usize>().unwrap_or(0).min(100);
                unsafe { PostMessageW(session.hwnd as HWND, STEP, percent, 0) };
            }
        }
        "finish" => {
            write(command, 0);
            if let Some(session) = SESSION.lock().unwrap().take() {
                let _ = session.result.send(read(detail));
                unsafe { PostMessageW(session.hwnd as HWND, FINISH, 0, 0) };
                if let Ok(Some((launch, selected))) = session.thread.join() {
                    write(command, i32::from(launch));
                    write(language, selected as i32);
                }
            }
        }
        _ => {}
    }
}
