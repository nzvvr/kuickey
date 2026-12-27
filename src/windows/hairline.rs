//! Hairline UI controls. GPUI caches each SVG mask and tints it for the current theme.
use gpui::{Styled, Svg, px, rgb, svg};

#[derive(Clone, Copy)]
pub(super) struct Icon {
    outline: &'static [u8],
    solid: &'static [u8],
}

// Some Hairline drawings are identical in both states.
macro_rules! icon {
    ($name:literal) => {
        icon!($name, $name)
    };
    ($outline:literal, $solid:literal) => {
        Icon {
            outline: include_bytes!(concat!("../../assets/hairline/", $outline, ".svg")),
            solid: include_bytes!(concat!("../../assets/hairline/", $solid, ".svg")),
        }
    };
}

impl Icon {
    pub(super) const SEARCH: Self = icon!("search");
    pub(super) const SETTINGS: Self = icon!("settings");
    pub(super) const BACK: Self = icon!("arrow-left");
    pub(super) const KEYBOARD: Self = icon!("keyboard", "keyboard-solid");
    pub(super) const APPEARANCE: Self = icon!("contrast");
    pub(super) const LANGUAGE: Self = icon!("globe", "globe-solid");
    pub(super) const STARTUP: Self = icon!("power");
    pub(super) const TRASH: Self = icon!("trash", "trash-solid");
    pub(super) const ADD_FOLDER: Self = icon!("folder-plus", "folder-plus-solid");
    pub(super) const FOLDER: Self = icon!("folder", "folder-solid");
    pub(super) const OPEN: Self = icon!("external-link");
    pub(super) const COPY: Self = icon!("copy", "copy-solid");
    pub(super) const SHIELD: Self = icon!("shield", "shield-solid");
    pub(super) const STAR: Self = icon!("star", "star-solid");
    pub(super) const PIN: Self = icon!("pin", "pin-solid");
    pub(super) const FILE: Self = icon!("file", "file-solid");
    pub(super) const CALCULATOR: Self = icon!("calculator", "calculator-solid");
    pub(super) const APP: Self = icon!("grid", "grid-solid");

    pub(super) fn render(self, color: u32, selected: bool) -> Svg {
        svg()
            .data(if selected { self.solid } else { self.outline })
            .size(px(20.))
            .flex_none()
            .text_color(rgb(color))
    }
}

pub(super) fn favorite_badge(color: u32) -> Svg {
    svg()
        .data(include_bytes!("../../assets/hairline/16/star-solid.svg"))
        .size(px(16.))
        .flex_none()
        .text_color(rgb(color))
}

#[test]
fn hairline_assets_render_visible_masks_at_their_design_size() {
    use gpui::{DevicePixels, SvgRenderer, size};
    use std::{fs, path::Path, sync::Arc};

    let renderer = SvgRenderer::new(Arc::new(()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/hairline");
    for (dir, width) in [(root.clone(), 20), (root.join("16"), 16)] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            let image = renderer.render_single_frame(&bytes, 1.).unwrap();
            let side = DevicePixels(width * gpui::SMOOTH_SVG_SCALE_FACTOR as i32);
            assert_eq!(image.size(0), size(side, side), "{}", path.display());
            let (pixels, _) = image.as_bytes(0).unwrap().as_chunks::<4>();
            assert!(
                pixels.iter().any(|p| p[3] > 0) && pixels.iter().any(|p| p[3] == 0),
                "{}",
                path.display()
            );
        }
    }
}
