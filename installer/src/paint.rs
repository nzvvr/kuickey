//! Owner-drawn Win32 buttons retain native keyboard, focus and accessibility behavior.
use crate::{
    corners::{self, Frame, px},
    fonts::{Face, Fonts},
    window::{ACTION, BUTTONS, CLOSE, LANGUAGE, Page, Window, wide},
};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        Controls::*,
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
    },
};

const ART: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/background.bgra"));
const INK: u32 = 0x31212e;
const PALE: u32 = 0xf8f7fb;

fn color(rgb: u32) -> COLORREF {
    rgb.swap_bytes() >> 8
}

struct Surface<'a> {
    fonts: &'a Fonts,
    frame: Frame,
    dc: HDC,
    dpi: u32,
    origin: POINT,
    bits: *mut u32,
}

impl Surface<'_> {
    fn p(&self, n: i32) -> i32 {
        px(n, self.dpi)
    }

    fn pixels(&mut self) -> &mut [u32] {
        // The selected 32-bit DIB has exactly one u32 per pixel and no row
        // padding. Finish all GDI writes before borrowing its backing storage.
        let count = self.frame.width as usize * self.frame.height as usize;
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, count)
        }
    }

    fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
        BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn background(&self) {
        unsafe {
            SetStretchBltMode(self.dc, HALFTONE);
            SetBrushOrgEx(self.dc, 0, 0, null_mut());
            StretchDIBits(
                self.dc,
                0,
                0,
                self.p(494),
                self.p(414),
                0,
                0,
                988,
                828,
                ART.as_ptr().cast(),
                &Self::bitmap_info(988, 828),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            SetBkMode(self.dc, TRANSPARENT as i32);
        }
    }

    fn text(
        &self,
        value: &str,
        rect: [i32; 4],
        size: i32,
        face: Face,
        rgb: u32,
        align: u32,
    ) -> i32 {
        let [left, top, right, bottom] = rect.map(|v| self.p(v));
        let mut bounds = RECT {
            left,
            top,
            right,
            bottom,
        };
        unsafe {
            let font = self.fonts.create(face, self.p(size));
            let previous = SelectObject(self.dc, font);
            SetTextColor(self.dc, color(rgb));
            let layout = if align & DT_WORDBREAK == 0 {
                DT_VCENTER | DT_SINGLELINE
            } else {
                DT_WORDBREAK
            };
            let value = wide(value);
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(self.dc, value.as_ptr(), value.len() as i32 - 1, &mut extent);
            DrawTextW(
                self.dc,
                value.as_ptr(),
                -1,
                &mut bounds,
                align | layout | DT_NOPREFIX,
            );
            SelectObject(self.dc, previous);
            DeleteObject(font);
            (extent.cx * 96 + self.dpi as i32 / 2) / self.dpi as i32
        }
    }

    fn fill(&mut self, rect: [i32; 4], radius: i32, rgb: u32) {
        let [l, t, r, b] = rect.map(|v| self.p(v));
        let POINT { x, y } = self.origin;
        let bounds = [x + l, y + t, x + r, y + b].map(|n| n as usize);
        let stride = self.frame.width as usize;
        let radius = self.p(radius) as usize;
        corners::fill(self.pixels(), stride, bounds, radius, rgb);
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

    fn button(&mut self, ui: &Window, id: i32, state: u32, mut rect: RECT) {
        let pressed = state & ODS_SELECTED != 0;
        let hot = state & ODS_HOTLIGHT != 0;
        let pen = unsafe { CreatePen(PS_SOLID, self.p(1).max(1), color(INK)) };
        let old = unsafe { SelectObject(self.dc, pen) };
        match id {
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
                    [27, 0, 82, 30],
                    12,
                    Face::Medium,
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
                let arrow = ui.plan.allowed() && ui.page.get() != Page::Failed;
                let end = if arrow { 242 } else { 274 };
                let width = self.text(
                    ui.action(),
                    [0, 0, end, 46],
                    14,
                    Face::SemiBold,
                    0x1d1925,
                    DT_CENTER,
                );
                if arrow {
                    let x = (end + width) / 2 + 14;
                    self.line(&[(x, 23), (x + 15, 23)]);
                    self.line(&[(x + 8, 17), (x + 14, 23), (x + 7, 30)]);
                }
            }
            _ => {}
        }
        unsafe {
            SelectObject(self.dc, old);
            DeleteObject(pen);
            if ui.keyboard_focus.get() && state & ODS_FOCUS != 0 {
                InflateRect(&mut rect, -self.p(5), -self.p(5));
                DrawFocusRect(self.dc, &rect);
            }
        }
    }
}

// The window and its controls share one top-down, per-pixel-alpha surface.
// Return false on startup failure so NSIS can switch to the standard wizard.
pub fn render(hwnd: HWND, ui: &Window) -> bool {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            return false;
        }
        let frame = Frame::new(dpi);
        let size = SIZE {
            cx: frame.width,
            cy: frame.height,
        };
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return false;
        }
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(
            dc,
            &Surface::bitmap_info(size.cx, size.cy),
            DIB_RGB_COLORS,
            &mut bits,
            null_mut(),
            0,
        );
        if bitmap.is_null() || bits.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            return false;
        }
        // GDI only paints the card. Initialize the surrounding shadow margin
        // before borrowing the complete bitmap as a slice of pixels.
        bits.cast::<u32>()
            .write_bytes(0, size.cx as usize * size.cy as usize);
        let old = SelectObject(dc, bitmap);
        if old.is_null() {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return false;
        }
        let mut s = Surface {
            dc,
            dpi,
            frame,
            fonts: &ui.fonts,
            origin: POINT {
                x: frame.inset,
                y: frame.inset,
            },
            bits: bits.cast(),
        };
        SetViewportOrgEx(dc, frame.inset, frame.inset, null_mut());
        s.background();
        s.text(
            ui.text("Instalador Shortcnt", "Shortcnt installer"),
            [23, 8, 328, 46],
            12,
            Face::Medium,
            INK,
            DT_LEFT,
        );
        s.text(
            &ui.version,
            [20, 373, 474, 390],
            12,
            Face::Mono,
            0xb4afc3,
            DT_CENTER,
        );
        if ui.page.get() == Page::Failed {
            s.text(
                &ui.error.borrow(),
                [85, 244, 409, 305],
                14,
                Face::Regular,
                0xe3dfe9,
                DT_CENTER | DT_WORDBREAK,
            );
        } else {
            let lines = ui.description();
            s.text(
                lines[0],
                [20, 241, 474, 263],
                14,
                Face::Regular,
                0xe3dfe9,
                DT_CENTER,
            );
            s.text(
                lines[1],
                [20, 263, 474, 285],
                14,
                Face::Regular,
                0xe3dfe9,
                DT_CENTER,
            );
        }
        if let Page::Installing(percent) = ui.page.get() {
            s.text(
                ui.action(),
                [110, 316, 325, 336],
                13,
                Face::Regular,
                PALE,
                DT_LEFT,
            );
            s.text(
                &format!("{percent}{}", ui.text(" %", "%")),
                [326, 316, 384, 336],
                13,
                Face::Mono,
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
        for ((id, x, y, w, h), state) in BUTTONS.into_iter().zip(&ui.button_states) {
            if id == ACTION && matches!(ui.page.get(), Page::Installing(_)) {
                continue;
            }
            s.origin = POINT {
                x: frame.inset + s.p(x),
                y: frame.inset + s.p(y),
            };
            SetViewportOrgEx(dc, s.origin.x, s.origin.y, null_mut());
            let rect = RECT {
                left: 0,
                top: 0,
                right: s.p(w),
                bottom: s.p(h),
            };
            s.button(ui, id, state.get(), rect);
        }
        SetViewportOrgEx(dc, 0, 0, null_mut());
        frame.composite(s.pixels());
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let ok = UpdateLayeredWindow(
            hwnd,
            null_mut(),
            null(),
            &size,
            dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ok != 0
    }
}
