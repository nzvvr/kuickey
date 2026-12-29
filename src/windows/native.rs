//! Single-instance guard, global shortcut and notification area.
//! The GPUI window owns the subclass. The callback only queues messages.
use super::Event;
use async_channel::Sender;
use gpui::{Bounds, Pixels};
use shortcnt::settings::Hotkey;
use std::{
    cell::{Cell, RefCell},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{
            Controls::{LIM_SMALL, LoadIconMetric},
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, Owned, PCWSTR, w},
};

const TRAY: u32 = WM_APP + 47;
const SHOW: u32 = WM_APP + 48;
thread_local! {
    static SENDER: RefCell<Option<Sender<Event>>> = const {RefCell::new(None)};
    static AGENTS_ENABLED: Cell<bool> = const {Cell::new(false)};
    static SPANISH: Cell<bool> = const {Cell::new(false)};
    static TASKBAR: Cell<u32> = const {Cell::new(0)};
}
pub fn menu_preferences(es: bool, agents_enabled: bool) {
    AGENTS_ENABLED.set(agents_enabled);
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
            let guard = Self(CreateMutexW(None, false, w!("Local\\Shortcnt.Launcher"))?);
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(window) = FindWindowW(None, w!("Shortcnt")) {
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
            w!("Shortcnt"),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub struct Native {
    hwnd: HWND,
    keys: [Option<(Hotkey, i32)>; 2],
    shape: RefCell<(Vec<Bounds<Pixels>>, f32)>,
}
impl Native {
    pub fn attach(hwnd: HWND, tx: Sender<Event>) -> Self {
        SENDER.with_borrow_mut(|s| *s = Some(tx));
        unsafe {
            let _ = SetWindowTextW(hwnd, w!("Shortcnt"));
            TASKBAR.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            if !SetWindowSubclass(hwnd, Some(callback), 1, 0).as_bool() {
                error("Shortcnt could not attach its window handler.");
                std::process::exit(1);
            }
        }
        tray(hwnd, NIM_ADD);
        Self {
            hwnd,
            keys: [None, None],
            shape: RefCell::default(),
        }
    }

    // GPUI draws relative to the client area. SetWindowPos and SetWindowRgn
    // both work relative to the outer window, including invisible frame edges.
    fn frame(&self) -> RECT {
        let (mut outer, mut client, mut origin) =
            (RECT::default(), RECT::default(), POINT::default());
        unsafe {
            if GetWindowRect(self.hwnd, &mut outer).is_err()
                || GetClientRect(self.hwnd, &mut client).is_err()
                || !ClientToScreen(self.hwnd, &mut origin).as_bool()
            {
                return RECT::default();
            }
        }
        RECT {
            left: origin.x - outer.left,
            top: origin.y - outer.top,
            right: outer.right - origin.x - client.right,
            bottom: outer.bottom - origin.y - client.bottom,
        }
    }

    // A transparent HWND still intercepts clicks. Only the two visible surfaces
    // should belong to the launcher, even when the results list is short.
    pub fn clip_to_cards(&self, cards: Vec<Bounds<Pixels>>, scale: f32) {
        let shape = (cards, scale);
        if *self.shape.borrow() == shape {
            return;
        }
        let Some(region) = Self::card_region(&shape.0, scale) else {
            return;
        };
        let frame = self.frame();
        unsafe {
            if OffsetRgn(*region, frame.left, frame.top) != RGN_ERROR
                && SetWindowRgn(self.hwnd, Some(*region), true) != 0
            {
                // Windows owns the region after a successful call.
                std::mem::forget(region);
                self.shape.replace(shape);
            }
        }
    }

    fn card_region(cards: &[Bounds<Pixels>], scale: f32) -> Option<Owned<HRGN>> {
        // GPUI draws the visible curve. Allow for both its half-pixel fade
        // and GDI's integer ellipse rounding, then trim the straight edges.
        const BLEED: i32 = 2;
        let diameter = (2. * super::placement::RADIUS * scale).round() as i32 + 2 * BLEED;
        unsafe {
            let region = Owned::new(CreateRectRgn(0, 0, 0, 0));
            if region.is_invalid() {
                return None;
            }
            for card in cards {
                let left = (card.left().as_f32() * scale).floor() as i32;
                let top = (card.top().as_f32() * scale).floor() as i32;
                let right = (card.right().as_f32() * scale).ceil() as i32;
                let bottom = (card.bottom().as_f32() * scale).ceil() as i32;
                // Keep the entire gap between the two cards click-through.
                let bounds = Owned::new(CreateRectRgn(left, top, right, bottom));
                let part = Owned::new(CreateRoundRectRgn(
                    left - BLEED,
                    top - BLEED,
                    right + BLEED + 1,
                    bottom + BLEED + 1,
                    diameter,
                    diameter,
                ));
                if bounds.is_invalid()
                    || part.is_invalid()
                    || CombineRgn(Some(*part), Some(*part), Some(*bounds), RGN_AND) == RGN_ERROR
                    || CombineRgn(Some(*region), Some(*region), Some(*part), RGN_OR) == RGN_ERROR
                {
                    return None;
                }
            }
            Some(region)
        }
    }

    pub fn register(&mut self, text: &str, agents: bool) -> bool {
        if text.is_empty() {
            if let Some((_, id)) = self.keys[usize::from(agents)].take() {
                unsafe {
                    let _ = UnregisterHotKey(Some(self.hwnd), id);
                }
            }
            return true;
        }
        let Some(key) = Hotkey::parse(text) else {
            return false;
        };
        if self.keys[usize::from(!agents)]
            .as_ref()
            .is_some_and(|(old, _)| *old == key)
        {
            return false;
        }
        let slot = &mut self.keys[usize::from(agents)];
        if slot.as_ref().is_some_and(|(old, _)| *old == key) {
            return true;
        }
        let base = if agents { 3 } else { 1 };
        let id = base + i32::from(slot.as_ref().is_some_and(|(_, n)| *n == base));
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
            if let Some((_, old)) = slot.replace((key, id)) {
                let _ = UnregisterHotKey(Some(self.hwnd), old);
            }
        }
        true
    }
    pub fn question(&self, es: bool) {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_INFO,
            ..Default::default()
        };
        for (dest, src) in data.szInfoTitle.iter_mut().zip("Shortcnt".encode_utf16()) {
            *dest = src
        }
        let message = if es {
            "Codex espera tu respuesta"
        } else {
            "Codex needs your input"
        };
        for (dest, src) in data.szInfo.iter_mut().zip(message.encode_utf16()) {
            *dest = src
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    pub fn is_foreground(&self) -> bool {
        unsafe { GetForegroundWindow() == self.hwnd }
    }
    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub fn show(&self, agents: bool) {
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
                let layout = if agents {
                    super::placement::agent_panel
                } else {
                    super::placement::bottom_center
                };
                let panel = layout(rect.right - rect.left, rect.bottom - rect.top, x, y);
                let frame = self.frame();
                let dpi = GetDpiForWindow(self.hwnd).max(1) as i32;
                let scale = |n: i32, target: u32| (n * target as i32 + dpi / 2) / dpi;
                let left = scale(frame.left, x);
                let top = scale(frame.top, y);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    rect.left + panel.x - left,
                    rect.top + panel.y - top,
                    panel.width + left + scale(frame.right, x),
                    panel.height + top + scale(frame.bottom, y),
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
        tray(self.hwnd, NIM_DELETE);
        unsafe {
            for (_, id) in self.keys.iter().flatten() {
                let _ = UnregisterHotKey(Some(self.hwnd), *id);
            }
            let _ = RemoveWindowSubclass(self.hwnd, Some(callback), 1);
        }
        SENDER.with_borrow_mut(|s| *s = None);
    }
}

fn tray(hwnd: HWND, message: NOTIFY_ICON_MESSAGE) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    for (unit, value) in data.szTip.iter_mut().zip("Shortcnt".encode_utf16()) {
        *unit = value;
    }
    unsafe {
        if message == NIM_DELETE {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            return;
        }
        // The taskbar follows the Windows theme even if the panel overrides it.
        let light = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_u32("SystemUsesLightTheme"))
            .is_ok_and(|value| value != 0);
        let resource = PCWSTR(std::ptr::without_provenance(if light { 2 } else { 1 }));
        if let Ok(icon) = GetModuleHandleW(None)
            .and_then(|module| LoadIconMetric(Some(module.into()), resource, LIM_SMALL))
        {
            data.hIcon = icon;
            let _ = Shell_NotifyIconW(message, &data);
            let _ = DestroyIcon(icon);
        }
    }
}
fn menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let labels = if SPANISH.get() {
            [
                "Abrir Shortcnt",
                "Agentes",
                "Configuración",
                "Actualizar índice",
                "Salir",
            ]
        } else {
            [
                "Open Shortcnt",
                "Agents",
                "Settings",
                "Refresh index",
                "Quit",
            ]
        };
        for (i, label) in labels.iter().enumerate() {
            if i == 1 && !AGENTS_ENABLED.get() {
                continue;
            }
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
            2 => send(Event::Agents),
            3 => send(Event::Settings),
            4 => send(Event::Refresh),
            5 => send(Event::Quit),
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
        WM_HOTKEY if w.0 == 3 || w.0 == 4 => send(Event::ToggleAgents),
        WM_CLOSE => send(Event::Hide),
        SHOW => send(Event::Show),
        TRAY => match l.0 as u32 {
            WM_LBUTTONUP => send(Event::Show),
            NIN_BALLOONUSERCLICK => send(Event::Agents),
            WM_RBUTTONUP => menu(hwnd),
            _ => (),
        },
        WM_SETTINGCHANGE => {
            tray(hwnd, NIM_MODIFY);
            return unsafe { DefSubclassProc(hwnd, msg, w, l) };
        }
        _ if msg != 0 && msg == TASKBAR.get() => tray(hwnd, NIM_ADD),
        _ => return unsafe { DefSubclassProc(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    #[test]
    fn card_mask_keeps_soft_edges_but_excludes_the_gap() {
        use super::super::placement::{BAR_HEIGHT, GAP};
        let height = BAR_HEIGHT as f32;
        let gap = GAP as f32;
        let cards = [0., height + gap]
            .map(|y| Bounds::new(point(px(0.), px(y)), size(px(100.), px(height))));
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let region = Native::card_region(&cards, scale).unwrap();
            let contains = |x, y| unsafe { PtInRegion(*region, x, y).as_bool() };
            let middle = (50. * scale) as i32;
            assert!(!contains(0, 0));
            assert!(contains(middle, 0));
            assert!(!contains(middle, ((height + gap / 2.) * scale) as i32));
            assert!(contains(middle, ((height + gap + 12.) * scale) as i32));

            // GPUI shades samples up to half a pixel beyond the curve.
            let radius = super::super::placement::RADIUS * scale;
            let right = (100. * scale) as i32 - 1;
            let bottom = (height * scale) as i32 - 1;
            for y in 0..radius as i32 {
                for x in 0..radius as i32 {
                    let dx = radius - x as f32 - 0.5;
                    let dy = radius - y as f32 - 0.5;
                    if dx.hypot(dy) < radius + 0.5 {
                        for col in [x, right - x] {
                            for row in [y, bottom - y] {
                                assert!(contains(col, row), "clipped ({col}, {row}) at {scale}x");
                            }
                        }
                    }
                }
            }
        }
    }
}
