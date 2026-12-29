use crate::{
    corners::{Frame, px},
    fonts::Fonts,
    nsis::{ENGLISH, FINISH, SPANISH, STEP},
    paint,
    plan::Plan,
};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
        },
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
pub const BUTTONS: [(i32, i32, i32, i32, i32); 3] = [
    (LANGUAGE, 337, 12, 102, 30),
    (CLOSE, 445, 8, 40, 38),
    (ACTION, 110, 311, 274, 46),
];
const CLASS: *const u16 = w!("Shortcnt.Ocaso");

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Start,
    LauncherRunning,
    Installing(usize),
    Ready,
    Failed,
}

pub struct Window {
    pub fonts: Fonts,
    pub plan: Plan,
    pub version: String,
    pub button_states: [Cell<u32>; BUTTONS.len()],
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

// Keep NSIS in .onInit so the user can quit from the tray and retry in place.
// The setup section checks again before writing, including for silent installs.
fn launcher_running() -> bool {
    unsafe {
        let handle = OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE,
            0,
            w!("Local\\Shortcnt.Launcher"),
        );
        if handle.is_null() {
            return false;
        }
        CloseHandle(handle);
        true
    }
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
        match (self.page.get(), self.plan) {
            (Page::Ready, _) => self.text("Abrir Shortcnt", "Open Shortcnt"),
            (Page::LauncherRunning, _) => self.text("Reintentar", "Retry"),
            (Page::Failed, _) | (_, Plan::NewerInstalled | Plan::UnknownVersion) => {
                self.text("Cerrar", "Close")
            }
            (Page::Start, Plan::Install) => self.text("Instalar Shortcnt", "Install Shortcnt"),
            (Page::Start, Plan::Update) => self.text("Actualizar Shortcnt", "Update Shortcnt"),
            (Page::Start, Plan::Reinstall) => {
                self.text("Reinstalar Shortcnt", "Reinstall Shortcnt")
            }
            (Page::Installing(_), Plan::Install) => {
                self.text("Instalando Shortcnt…", "Installing Shortcnt…")
            }
            (Page::Installing(_), Plan::Update) => {
                self.text("Actualizando Shortcnt…", "Updating Shortcnt…")
            }
            (Page::Installing(_), Plan::Reinstall) => {
                self.text("Reinstalando Shortcnt…", "Reinstalling Shortcnt…")
            }
        }
    }

    pub fn description(&self) -> [&'static str; 2] {
        if self.page.get() == Page::LauncherRunning {
            return self.text(
                [
                    "Shortcnt sigue abierto. Junto al reloj, haz clic",
                    "derecho en su icono y elige «Salir».",
                ],
                [
                    "Shortcnt is still running. Right-click its icon",
                    "in the system tray and choose Quit.",
                ],
            );
        }
        if self.page.get() == Page::Ready && self.plan == Plan::Install {
            return self.text(
                [
                    "Instalación completada. Abre Shortcnt",
                    "para configurar tus preferencias.",
                ],
                [
                    "Installation complete. Open Shortcnt",
                    "to set up your preferences.",
                ],
            );
        }
        if self.page.get() == Page::Ready {
            return self.text(
                [
                    "Shortcnt está listo. También puedes",
                    "abrirlo desde el menú Inicio.",
                ],
                [
                    "Shortcnt is ready. You can also",
                    "open it from the Start menu.",
                ],
            );
        }
        match self.plan {
            Plan::Install => self.text(
                [
                    "Abre aplicaciones, busca archivos",
                    "y haz cálculos desde el teclado.",
                ],
                [
                    "Open apps, find files and do",
                    "calculations from your keyboard.",
                ],
            ),
            Plan::Update => self.text(
                [
                    "Hay una nueva versión de Shortcnt.",
                    "Conservarás tus ajustes y favoritos.",
                ],
                [
                    "A new version of Shortcnt is available.",
                    "Your settings and favorites will be kept.",
                ],
            ),
            Plan::Reinstall => self.text(
                [
                    "Ya tienes instalada esta versión.",
                    "Conservarás tus ajustes y favoritos.",
                ],
                [
                    "This version is already installed.",
                    "Your settings and favorites will be kept.",
                ],
            ),
            Plan::NewerInstalled => self.text(
                [
                    "Ya tienes una versión más reciente.",
                    "Shortcnt seguirá sin cambios.",
                ],
                [
                    "A newer version is already installed.",
                    "Shortcnt will remain unchanged.",
                ],
            ),
            Plan::UnknownVersion => self.text(
                [
                    "No se pudo verificar la versión.",
                    "Shortcnt seguirá sin cambios.",
                ],
                [
                    "The version could not be verified.",
                    "Shortcnt will remain unchanged.",
                ],
            ),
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
            ACTION
                if matches!(page, Page::Start | Page::LauncherRunning) && self.plan.allowed() =>
            {
                if launcher_running() {
                    self.page.set(Page::LauncherRunning);
                    self.refresh(hwnd);
                    return;
                }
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

fn layout(hwnd: HWND, origin: Option<POINT>) {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        let p = |v| px(v, dpi);
        let Frame {
            width,
            height,
            inset,
            ..
        } = Frame::new(dpi);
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
        for (id, x, y, w, h) in BUTTONS {
            MoveWindow(
                GetDlgItem(hwnd, id),
                inset + p(x),
                inset + p(y),
                p(w),
                p(h),
                1,
            );
        }
        InvalidateRect(hwnd, null(), 0);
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
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                if !Frame::new(GetDpiForWindow(hwnd)).contains(pt.x, pt.y) {
                    return HTTRANSPARENT as LRESULT;
                }
                return DefWindowProcW(hwnd, msg, w, l);
            }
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
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                paint::render(hwnd, ui);
                EndPaint(hwnd, &ps);
            }
            WM_DRAWITEM => {
                // Native controls own input and accessibility. Composite their
                // current appearance into the parent's single layered bitmap.
                let item = &*(l as *const DRAWITEMSTRUCT);
                if let Some(state) = ui
                    .button_states
                    .get((item.CtlID as i32 - LANGUAGE) as usize)
                    && state.replace(item.itemState) != item.itemState
                {
                    InvalidateRect(hwnd, null(), 0);
                }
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
    plan: Plan,
    version: String,
    begin: mpsc::Sender<(isize, u32)>,
    completed: mpsc::Receiver<String>,
) -> Option<(bool, u32)> {
    let ui = Window {
        fonts: Fonts::load(),
        plan,
        version,
        button_states: Default::default(),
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
            hIcon: LoadIconW(instance, 103 as *const u16),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_LAYERED,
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
        if !paint::render(hwnd, &ui) {
            DestroyWindow(hwnd);
            UnregisterClassW(CLASS, instance);
            return None;
        }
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
