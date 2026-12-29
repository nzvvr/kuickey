//! Hairline UI controls. GPUI caches each SVG mask and tints it for the current theme.
use gpui::{Styled, Svg, px, rgb, svg};

const ICON_SIZE: f32 = 14.;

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

macro_rules! agent_icon {
    ($name:literal) => {{
        let mask = include_bytes!(concat!("../../assets/agents/", $name, ".svg"));
        Icon {
            outline: mask,
            solid: mask,
        }
    }};
}
impl Icon {
    pub(super) const PLUS: Self = agent_icon!("plus");
    pub(super) const CHAT: Self = agent_icon!("chat");
    pub(super) const PEN: Self = agent_icon!("pen");
    pub(super) const MORE: Self = agent_icon!("more");
    pub(super) const BOLT: Self = Icon {
        outline: include_bytes!("../../assets/agents/bolt.svg"),
        solid: include_bytes!("../../assets/agents/bolt-solid.svg"),
    };
    pub(super) const TICK: Self = agent_icon!("tick");
    pub(super) const STOP: Self = agent_icon!("stop");
    pub(super) const CLAUDE: Self = agent_icon!("claude");
    pub(super) const CODEX: Self = agent_icon!("codex");
    pub(super) const DOWN: Self = agent_icon!("down");
    pub(super) const RIGHT: Self = agent_icon!("right");
    pub(super) const ARROW_UP: Self = agent_icon!("arrow-up");
    pub(super) const ARROW_DOWN: Self = agent_icon!("arrow-down");
    pub(super) const ARROW_RIGHT: Self = agent_icon!("arrow-right");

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
    pub(super) const FAVORITE: Self = icon!("16/star-solid");
    pub(super) const PIN: Self = icon!("pin", "pin-solid");
    pub(super) const FILE: Self = icon!("file", "file-solid");
    pub(super) const CALCULATOR: Self = icon!("calculator", "calculator-solid");
    pub(super) const APP: Self = icon!("grid", "grid-solid");

    pub(super) fn render(self, color: u32, selected: bool) -> Svg {
        svg()
            .data(if selected { self.solid } else { self.outline })
            .size(px(ICON_SIZE))
            .flex_none()
            .text_color(rgb(color))
    }
}

#[test]
fn hairline_assets_render_visible_masks_at_the_display_size() {
    use gpui::{DevicePixels, SvgRenderer, size};
    use std::{fs, path::Path, sync::Arc};

    let renderer = SvgRenderer::new(Arc::new(()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/hairline");
    for (dir, width) in [
        (root.clone(), 20),
        (root.join("16"), 16),
        (root.join("../agents"), 20),
    ] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            let image = renderer
                .render_single_frame(&bytes, ICON_SIZE / width as f32)
                .unwrap();
            let side = DevicePixels((ICON_SIZE * gpui::SMOOTH_SVG_SCALE_FACTOR) as i32);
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
