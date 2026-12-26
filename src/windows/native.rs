//! Single-instance guard, global shortcut and notification area.
//! The GPUI window owns the subclass. The callback only queues messages.
use super::Event;
use async_channel::Sender;
use kuickey::settings::Hotkey;
use std::{
    cell::{Cell, RefCell},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Threading::CreateMutexW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, w},
};

const TRAY: u32 = WM_APP + 47;
const SHOW: u32 = WM_APP + 48;
thread_local! {
    static SENDER: RefCell<Option<Sender<Event>>> = const {RefCell::new(None)};
    static SPANISH: Cell<bool> = const {Cell::new(false)};
    static TASKBAR: Cell<u32> = const {Cell::new(0)};
}
pub fn language(es: bool) {
    SPANISH.set(es)
}

fn send(event: Event) {
    SENDER.with_borrow(|sender| {
        if let Some(tx) = sender {
            let _ = tx.try_send(event);
        }
    });
}

pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> windows::core::Result<Option<Self>> {
        unsafe {
            let guard = Self(CreateMutexW(None, false, w!("Local\\Kuickey.Launcher"))?);
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(window) = FindWindowW(None, w!("Kuickey")) {
                    let _ = PostMessageW(Some(window), SHOW, WPARAM(0), LPARAM(0));
                }
                return Ok(None);
            }
            Ok(Some(guard))
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn error(text: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Kuickey"),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub struct Native {
    pub hwnd: HWND,
    key: Option<(Hotkey, i32)>,
}
impl Native {
    pub fn attach(hwnd: HWND, tx: Sender<Event>) -> Self {
        SENDER.with_borrow_mut(|s| *s = Some(tx));
        unsafe {
            let _ = SetWindowTextW(hwnd, w!("Kuickey"));
            TASKBAR.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            if !SetWindowSubclass(hwnd, Some(callback), 1, 0).as_bool() {
                error("Kuickey could not attach its window handler.");
                std::process::exit(1);
            }
        }
        tray(hwnd, true);
        Self { hwnd, key: None }
    }

    pub fn register(&mut self, text: &str) -> bool {
        let Some(key) = Hotkey::parse(text) else {
            return false;
        };
        if self.key.as_ref().is_some_and(|(old, _)| *old == key) {
            return true;
        }
        let id = if matches!(self.key, Some((_, 1))) {
            2
        } else {
            1
        };
        let mut flags = MOD_NOREPEAT;
        if key.alt {
            flags |= MOD_ALT
        }
        if key.shift {
            flags |= MOD_SHIFT
        }
        if key.ctrl {
            flags |= MOD_CONTROL
        }
        unsafe {
            if RegisterHotKey(Some(self.hwnd), id, flags, key.key.into()).is_err() {
                return false;
            }
            if let Some((_, old)) = self.key.replace((key, id)) {
                let _ = UnregisterHotKey(Some(self.hwnd), old);
            }
        }
        true
    }
    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub fn show(&self) {
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                let rect = info.rcWork;
                let (mut x, mut y) = (96, 96);
                let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                let width = (724 * x as i32 / 96).min(w - 16);
                let height = (472 * y as i32 / 96).min(h - 16);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    rect.left + (w - width) / 2,
                    rect.top + (h - height) / 2,
                    width,
                    height,
                    SWP_SHOWWINDOW,
                );
            }
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        tray(self.hwnd, false);
        unsafe {
            if let Some((_, id)) = self.key {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
            let _ = RemoveWindowSubclass(self.hwnd, Some(callback), 1);
        }
        SENDER.with_borrow_mut(|s| *s = None);
    }
}

fn tray(hwnd: HWND, add: bool) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    for (unit, value) in data.szTip.iter_mut().zip("Kuickey".encode_utf16()) {
        *unit = value;
    }
    unsafe {
        if !add {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            return;
        }
        // Small angled K on a jade tile. The XOR plane is bottom-up BGRA.
        let mut pixels = [0u32; 32 * 32];
        for row in 0..32i32 {
            for col in 0..32i32 {
                let ink = (6..=9).contains(&col)
                    || (5..=13).contains(&(col - (row - 15).abs())) && col >= 10;
                let corner = (col - 15).abs() > 12 && (row - 15).abs() > 12;
                pixels[(row * 32 + col) as usize] = if corner {
                    0
                } else if ink && (6..=25).contains(&row) {
                    0xff102722
                } else {
                    0xff67e4ba
                };
            }
        }
        if let Ok(icon) = CreateIcon(
            None,
            32,
            32,
            1,
            32,
            [0u8; 128].as_ptr(),
            pixels.as_ptr().cast(),
        ) {
            data.hIcon = icon;
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            let _ = DestroyIcon(icon);
        }
    }
}
fn menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let labels = if SPANISH.get() {
            [
                "Abrir Kuickey",
                "Configuración",
                "Actualizar índice",
                "Salir",
            ]
        } else {
            ["Open Kuickey", "Settings", "Refresh index", "Quit"]
        };
        for (i, label) in labels.iter().enumerate() {
            let _ = AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(*label));
        }
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            None,
            hwnd,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        match selected {
            1 => send(Event::Show),
            2 => send(Event::Settings),
            3 => send(Event::Refresh),
            4 => send(Event::Quit),
            _ => (),
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_HOTKEY if w.0 == 1 || w.0 == 2 => send(Event::Toggle(Instant::now())),
        WM_CLOSE => send(Event::Hide),
        SHOW => send(Event::Show),
        TRAY => match l.0 as u32 {
            WM_LBUTTONUP => send(Event::Show),
            WM_RBUTTONUP => menu(hwnd),
            _ => (),
        },
        _ if msg != 0 && msg == TASKBAR.get() => tray(hwnd, true),
        _ => return unsafe { DefSubclassProc(hwnd, msg, w, l) },
    }
    LRESULT(0)
}
