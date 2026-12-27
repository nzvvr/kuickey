//! Owner-drawn Win32 buttons retain native keyboard, focus and accessibility behavior.
use crate::window::{ACTION, CLOSE, LANGUAGE, Page, Window, px, wide};
use std::ptr::null_mut;
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Controls::*, HiDpi::GetDpiForWindow},
    },
    core::w,
};

const ART: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/background.bgra"));
const INK: u32 = 0x31212e;
const PALE: u32 = 0xf8f7fb;

fn color(rgb: u32) -> COLORREF {
    rgb.swap_bytes() >> 8
}

struct Surface {
    dc: HDC,
    dpi: u32,
}

impl Surface {
    fn p(&self, n: i32) -> i32 {
        px(n, self.dpi)
    }

    // Use the same scaled artwork beneath the window and its child controls.
    fn background(&self, origin: POINT) {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 988,
                biHeight: -828,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            SetStretchBltMode(self.dc, HALFTONE);
            SetBrushOrgEx(self.dc, 0, 0, null_mut());
            StretchDIBits(
                self.dc,
                -origin.x,
                -origin.y,
                self.p(494),
                self.p(414),
                0,
                0,
                988,
                828,
                ART.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            SetBkMode(self.dc, TRANSPARENT as i32);
        }
    }

    fn text(&self, value: &str, rect: [i32; 4], size: i32, weight: i32, rgb: u32, align: u32) {
        let [left, top, right, bottom] = rect.map(|v| self.p(v));
        let mut bounds = RECT {
            left,
            top,
            right,
            bottom,
        };
        unsafe {
            let font = CreateFontW(
                -self.p(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                w!("Segoe UI"),
            );
            let previous = SelectObject(self.dc, font);
            SetTextColor(self.dc, color(rgb));
            let layout = if align & DT_WORDBREAK == 0 {
                DT_VCENTER | DT_SINGLELINE
            } else {
                DT_WORDBREAK
            };
            DrawTextW(
                self.dc,
                wide(value).as_ptr(),
                -1,
                &mut bounds,
                align | layout | DT_NOPREFIX,
            );
            SelectObject(self.dc, previous);
            DeleteObject(font);
        }
    }

    fn fill(&self, rect: [i32; 4], radius: i32, rgb: u32) {
        let [l, t, r, b] = rect.map(|v| self.p(v));
        let d = self.p(radius * 2);
        unsafe {
            let brush = CreateSolidBrush(color(rgb));
            let previous = SelectObject(self.dc, brush);
            let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            RoundRect(self.dc, l, t, r + 1, b + 1, d, d);
            SelectObject(self.dc, pen);
            SelectObject(self.dc, previous);
            DeleteObject(brush);
        }
    }

    fn line(&self, points: &[(i32, i32)]) {
        let points: Vec<_> = points
            .iter()
            .map(|&(x, y)| POINT {
                x: self.p(x),
                y: self.p(y),
            })
            .collect();
        unsafe {
            Polyline(self.dc, points.as_ptr(), points.len() as i32);
        }
    }

    fn controls(&self, ui: &Window, item: &DRAWITEMSTRUCT) {
        let pressed = item.itemState & ODS_SELECTED != 0;
        let hot = item.itemState & ODS_HOTLIGHT != 0;
        let pen = unsafe { CreatePen(PS_SOLID, self.p(1).max(1), color(INK)) };
        let old = unsafe { SelectObject(self.dc, pen) };
        match item.CtlID as i32 {
            LANGUAGE => {
                self.fill(
                    [0, 0, 102, 30],
                    8,
                    if pressed {
                        0xe59c89
                    } else if hot {
                        0xffceb0
                    } else {
                        0xffbc9c
                    },
                );
                self.text(
                    ui.text("Español", "English"),
                    [29, 0, 78, 30],
                    12,
                    500,
                    INK,
                    DT_CENTER,
                );
                unsafe {
                    let brush = SelectObject(self.dc, GetStockObject(HOLLOW_BRUSH));
                    for (l, r) in [(11, 25), (15, 21)] {
                        Ellipse(self.dc, self.p(l), self.p(8), self.p(r), self.p(22));
                    }
                    SelectObject(self.dc, brush);
                }
                self.line(&[(11, 15), (24, 15)]);
                self.line(&[(85, 13), (89, 17), (93, 13)]);
            }
            CLOSE => {
                if pressed || hot {
                    self.fill([2, 1, 38, 37], 10, 0xe69784);
                }
                self.line(&[(15, 14), (26, 25)]);
                self.line(&[(25, 14), (14, 25)]);
            }
            ACTION => {
                self.fill(
                    [0, 0, 274, 46],
                    11,
                    if pressed {
                        0xe2dfea
                    } else if hot {
                        0xffffff
                    } else {
                        PALE
                    },
                );
                let arrow = ui.page.get() != Page::Failed;
                let end = if arrow { 242 } else { 274 };
                self.text(ui.action(), [0, 0, end, 46], 14, 600, 0x1d1925, DT_CENTER);
                if arrow {
                    let x = if ui.page.get() == Page::Ready {
                        183
                    } else {
                        192
                    };
                    self.line(&[(x, 23), (x + 15, 23)]);
                    self.line(&[(x + 8, 17), (x + 14, 23), (x + 7, 30)]);
                }
            }
            _ => {}
        }
        unsafe {
            SelectObject(self.dc, old);
            DeleteObject(pen);
            if ui.keyboard_focus.get() && item.itemState & ODS_FOCUS != 0 {
                let mut rect = item.rcItem;
                InflateRect(&mut rect, -self.p(5), -self.p(5));
                DrawFocusRect(self.dc, &rect);
            }
        }
    }
}

pub fn button(hwnd: HWND, ui: &Window, item: &DRAWITEMSTRUCT) {
    let mut offset = POINT::default();
    unsafe {
        MapWindowPoints(item.hwndItem, hwnd, &mut offset, 1);
    }
    let surface = Surface {
        dc: item.hDC,
        dpi: unsafe { GetDpiForWindow(hwnd) },
    };
    surface.background(offset);
    surface.controls(ui, item);
}

pub fn window(hwnd: HWND, ui: &Window) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let out = BeginPaint(hwnd, &mut ps);
        let dc = CreateCompatibleDC(out);
        let s = Surface {
            dc,
            dpi: GetDpiForWindow(hwnd),
        };
        let bitmap = CreateCompatibleBitmap(out, s.p(494), s.p(414));
        let old = SelectObject(dc, bitmap);
        s.background(POINT::default());
        s.text(
            ui.text("Instalador Shortcnt", "Shortcnt installer"),
            [23, 8, 328, 46],
            12,
            500,
            INK,
            DT_LEFT,
        );
        s.text(
            &ui.version,
            [20, 373, 474, 390],
            12,
            400,
            0xb4afc3,
            DT_CENTER,
        );
        if ui.page.get() == Page::Failed {
            s.text(
                &ui.error.borrow(),
                [85, 244, 409, 305],
                14,
                400,
                0xe3dfe9,
                DT_CENTER | DT_WORDBREAK,
            );
        } else {
            let lines = if ui.page.get() == Page::Ready {
                ui.text(
                    [
                        "Shortcnt está listo. También puedes",
                        "abrirlo desde el menú Inicio.",
                    ],
                    [
                        "Shortcnt is ready. You can also",
                        "open it from the Start menu.",
                    ],
                )
            } else {
                ui.text(
                    [
                        "Abre aplicaciones, busca archivos",
                        "y haz cálculos desde el teclado.",
                    ],
                    [
                        "Open apps, find files and do",
                        "calculations from your keyboard.",
                    ],
                )
            };
            s.text(lines[0], [20, 241, 474, 263], 14, 400, 0xe3dfe9, DT_CENTER);
            s.text(lines[1], [20, 263, 474, 285], 14, 400, 0xe3dfe9, DT_CENTER);
        }
        if let Page::Installing(percent) = ui.page.get() {
            s.text(ui.action(), [110, 316, 325, 336], 13, 400, PALE, DT_LEFT);
            s.text(
                &format!("{percent}{}", ui.text(" %", "%")),
                [326, 316, 384, 336],
                13,
                400,
                PALE,
                DT_RIGHT,
            );
            s.fill([110, 346, 384, 351], 3, 0x484351);
            if percent > 0 {
                s.fill(
                    [110, 346, 110 + 274 * percent as i32 / 100, 351],
                    3,
                    0xffffff,
                );
            }
        }
        BitBlt(out, 0, 0, s.p(494), s.p(414), dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        EndPaint(hwnd, &ps);
    }
}
