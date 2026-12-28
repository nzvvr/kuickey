//! Private fonts for the lifetime of the interactive installer.
use std::ptr::null;
use windows_sys::{
    Win32::{Foundation::HANDLE, Graphics::Gdi::*},
    core::w,
};

#[derive(Clone, Copy)]
pub enum Face {
    Regular,
    Medium,
    SemiBold,
    Mono,
}

pub struct Fonts([HANDLE; 4]);

impl Fonts {
    pub fn load() -> Self {
        let files: [&[u8]; 4] = [
            include_bytes!("../../assets/fonts/Geist-Regular.ttf"),
            include_bytes!("../../assets/fonts/Geist-Medium.ttf"),
            include_bytes!("../../assets/fonts/Geist-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/GeistMono-Regular.ttf"),
        ];
        Self(files.map(|bytes| unsafe {
            let mut count = 0;
            AddFontMemResourceEx(
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                null(),
                &raw mut count,
            )
        }))
    }

    pub fn create(&self, face: Face, size: i32) -> HFONT {
        // GDI uses the legacy family name of each static weight.
        let (name, weight) = match face {
            Face::Regular => (w!("Geist"), 400),
            Face::Medium => (w!("Geist Medium"), 500),
            Face::SemiBold => (w!("Geist SemiBold"), 600),
            Face::Mono => (w!("Geist Mono"), 400),
        };
        let family = if self.0[face as usize].is_null() {
            if matches!(face, Face::Mono) {
                w!("Consolas")
            } else {
                w!("Segoe UI")
            }
        } else {
            name
        };
        unsafe {
            CreateFontW(
                -size,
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
                ANTIALIASED_QUALITY as u32,
                0,
                family,
            )
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for handle in self.0 {
            if !handle.is_null() {
                unsafe { RemoveFontMemResourceEx(handle) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;

    #[test]
    fn gdi_selects_the_embedded_faces() {
        let fonts = Fonts::load();
        assert!(fonts.0.iter().all(|h| !h.is_null()));
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            for (face, expected) in [
                (Face::Regular, "Geist"),
                (Face::Medium, "Geist Medium"),
                (Face::SemiBold, "Geist SemiBold"),
                (Face::Mono, "Geist Mono"),
            ] {
                let font = fonts.create(face, 14);
                let old = SelectObject(dc, font);
                let mut name = [0; 64];
                GetTextFaceW(dc, name.len() as i32, name.as_mut_ptr());
                SelectObject(dc, old);
                DeleteObject(font);
                assert_eq!(
                    String::from_utf16_lossy(&name).trim_end_matches('\0'),
                    expected
                );
            }
            DeleteDC(dc);
        }
    }
}
