use super::{ENGLISH, FINISH, SPANISH, STEP, paint};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{DRAWITEMSTRUCT, WC_BUTTONW},
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub const LANGUAGE: i32 = 10;
pub const CLOSE: i32 = 11;
pub const ACTION: i32 = 12;
const CLASS: *const u16 = w!("Shortcnt.Ocaso");

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Start,
    Installing(usize),
    Ready,
    Failed,
}

pub struct Window {
    pub version: String,
    language: Cell<u32>,
    pub keyboard_focus: Cell<bool>,
    pub page: Cell<Page>,
    pub error: RefCell<String>,
    launch: Cell<bool>,
    begin: mpsc::Sender<(isize, u32)>,
    completed: mpsc::Receiver<String>,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

impl Window {
    pub fn text<T>(&self, es: T, en: T) -> T {
        if self.language.get() == SPANISH {
            es
        } else {
            en
        }
    }

    pub fn action(&self) -> &'static str {
        match self.page.get() {
            Page::Start => self.text("Instalar Shortcnt", "Install Shortcnt"),
            Page::Installing(_) => self.text("Instalando Shortcnt…", "Installing Shortcnt…"),
            Page::Ready => self.text("Abrir Shortcnt", "Open Shortcnt"),
            Page::Failed => self.text("Cerrar", "Close"),
        }
    }

    fn refresh(&self, hwnd: HWND) {
        let busy = matches!(self.page.get(), Page::Installing(_));
        unsafe {
            SetWindowTextW(
                hwnd,
                wide(self.text("Instalador Shortcnt", "Shortcnt installer")).as_ptr(),
            );
            for (id, label) in [
                (LANGUAGE, self.text("Idioma: Español", "Language: English")),
                (CLOSE, self.text("Cerrar", "Close")),
                (ACTION, self.action()),
            ] {
                let button = GetDlgItem(hwnd, id);
                SetWindowTextW(button, wide(label).as_ptr());
                EnableWindow(
                    button,
                    i32::from(!busy && !(id == LANGUAGE && self.page.get() == Page::Failed)),
                );
                InvalidateRect(button, null(), 0);
            }
            ShowWindow(
                GetDlgItem(hwnd, ACTION),
                if busy { SW_HIDE } else { SW_SHOWNA },
            );
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn choose_language(&self, hwnd: HWND) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            for (id, name) in [(SPANISH, "Español"), (ENGLISH, "English")] {
                let state = if self.language.get() == id {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                AppendMenuW(menu, MF_STRING | state, id as usize, wide(name).as_ptr());
            }
            let mut rect = RECT::default();
            GetWindowRect(GetDlgItem(hwnd, LANGUAGE), &mut rect);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTALIGN,
                rect.right,
                rect.bottom,
                0,
                hwnd,
                null(),
            ) as u32;
            DestroyMenu(menu);
            if matches!(choice, SPANISH | ENGLISH) {
                self.language.set(choice);
                self.refresh(hwnd);
            }
        }
    }

    fn command(&self, hwnd: HWND, id: i32) {
        let page = self.page.get();
        if matches!(page, Page::Installing(_)) {
            return;
        }
        match id {
            LANGUAGE if page != Page::Failed => self.choose_language(hwnd),
            ACTION if page == Page::Start => {
                self.page.set(Page::Installing(0));
                self.refresh(hwnd);
                let _ = self.begin.send((hwnd as isize, self.language.get()));
            }
            CLOSE | ACTION => unsafe {
                self.launch.set(id == ACTION && page == Page::Ready);
                DestroyWindow(hwnd);
            },
            _ => {}
        }
    }
}

pub fn px(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

fn layout(hwnd: HWND, origin: Option<POINT>) {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        let p = |v| px(v, dpi);
        let (width, height) = (p(494), p(414));
        let at = origin.unwrap_or_else(|| {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info);
            let r = info.rcWork;
            POINT {
                x: (r.left + r.right - width) / 2,
                y: (r.top + r.bottom - height) / 2,
            }
        });
        SetWindowPos(
            hwnd,
            null_mut(),
            at.x,
            at.y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, p(36), p(36));
        if SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
        for (id, x, y, w, h) in [
            (LANGUAGE, 337, 12, 102, 30),
            (CLOSE, 445, 8, 40, 38),
            (ACTION, 110, 311, 274, 46),
        ] {
            MoveWindow(GetDlgItem(hwnd, id), p(x), p(y), p(w), p(h), 1);
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // The window and every callback live on the same thread. The shared state
    // outlives DestroyWindow, including reentrant messages from child controls.
    unsafe {
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Window;
        let Some(ui) = state.as_ref() else {
            return DefWindowProcW(hwnd, msg, w, l);
        };
        match msg {
            WM_COMMAND => ui.command(hwnd, (w & 0xffff) as i32),
            WM_CLOSE => ui.command(hwnd, CLOSE),
            WM_LBUTTONDOWN => {
                ReleaseCapture();
                SendMessageW(
                    hwnd,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
            }
            WM_DPICHANGED => {
                let rect = &*(l as *const RECT);
                layout(
                    hwnd,
                    Some(POINT {
                        x: rect.left,
                        y: rect.top,
                    }),
                );
            }
            WM_PAINT => paint::window(hwnd, ui),
            WM_DRAWITEM => {
                paint::button(hwnd, ui, &*(l as *const DRAWITEMSTRUCT));
                return 1;
            }
            STEP if matches!(ui.page.get(), Page::Installing(_)) => {
                ui.page.set(Page::Installing(w.min(100)));
                InvalidateRect(hwnd, null(), 0);
            }
            FINISH => {
                if let Ok(error) = ui.completed.try_recv() {
                    ui.page.set(if error.is_empty() {
                        Page::Ready
                    } else {
                        Page::Failed
                    });
                    ui.error.replace(error);
                    ui.refresh(hwnd);
                    SetFocus(GetDlgItem(hwnd, ACTION));
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
        0
    }
}

pub fn run(
    language: u32,
    version: String,
    begin: mpsc::Sender<(isize, u32)>,
    completed: mpsc::Receiver<String>,
) -> Option<(bool, u32)> {
    let ui = Window {
        version: format!("v{version}"),
        language: Cell::new(if language == SPANISH {
            SPANISH
        } else {
            ENGLISH
        }),
        page: Cell::new(Page::Start),
        keyboard_focus: Cell::new(false),
        error: RefCell::default(),
        launch: Cell::new(false),
        begin,
        completed,
    };
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(procedure),
            lpszClassName: CLASS,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            style: CS_DROPSHADOW,
            hIcon: LoadIconW(instance, 103 as *const u16),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            null(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            UnregisterClassW(CLASS, instance);
            return None;
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &ui as *const Window as _);
        for id in [LANGUAGE, CLOSE, ACTION] {
            if CreateWindowExW(
                0,
                WC_BUTTONW,
                null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                0,
                0,
                1,
                1,
                hwnd,
                id as HMENU,
                instance,
                null(),
            )
            .is_null()
            {
                DestroyWindow(hwnd);
                UnregisterClassW(CLASS, instance);
                return None;
            }
        }
        layout(hwnd, None);
        ui.refresh(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(GetDlgItem(hwnd, ACTION));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_LBUTTONDOWN {
                ui.keyboard_focus.set(false);
            }
            if msg.message == WM_KEYDOWN {
                match msg.wParam as u16 {
                    VK_ESCAPE => {
                        ui.command(hwnd, CLOSE);
                        continue;
                    }
                    VK_RETURN => {
                        ui.command(hwnd, GetDlgCtrlID(GetFocus()));
                        continue;
                    }
                    VK_TAB => {
                        ui.keyboard_focus.set(true);
                        SetFocus(GetNextDlgTabItem(
                            hwnd,
                            GetFocus(),
                            i32::from(GetKeyState(VK_SHIFT as i32) < 0),
                        ));
                        continue;
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
        UnregisterClassW(CLASS, instance);
    }
    Some((ui.launch.get(), ui.language.get()))
}
