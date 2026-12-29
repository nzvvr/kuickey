//! Offsets and dimensions in pixels, relative to the monitor's work area.
pub(crate) const WIDTH: i32 = 724;
pub(crate) const RADIUS: f32 = 21.;
pub(crate) const BAR_HEIGHT: i32 = 52;
pub(crate) const GAP: i32 = 4;
pub(crate) const CARD_PADDING: i32 = 8;
pub(crate) const ROW_HEIGHT: i32 = 36;
pub(crate) const SUBTITLE_HEIGHT: i32 = 16;
pub(crate) const ROW_GAP: i32 = 2;
pub(crate) const FOOTER_HEIGHT: i32 = 32;
pub(crate) const VISIBLE_ROWS: usize = 7;
const CARD_FRAME: i32 = CARD_PADDING * 2 + FOOTER_HEIGHT;
const PANEL_HEIGHT: i32 =
    BAR_HEIGHT + GAP + CARD_FRAME + VISIBLE_ROWS as i32 * (ROW_HEIGHT + SUBTITLE_HEIGHT + ROW_GAP)
        - ROW_GAP;

pub(crate) fn list_height(subtitles: impl Iterator<Item = bool>) -> i32 {
    let height = subtitles
        .take(VISIBLE_ROWS)
        .map(|sub| ROW_HEIGHT + ROW_GAP + if sub { SUBTITLE_HEIGHT } else { 0 })
        .sum::<i32>();
    if height == 0 {
        76 // Room for the empty-state message.
    } else {
        height - ROW_GAP
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PanelRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub(crate) fn bottom_center(w: i32, h: i32, dpi_x: u32, dpi_y: u32) -> PanelRect {
    let scale = |value: i32, dpi: u32| (value * dpi as i32 + 48) / 96;
    let gap_x = scale(8, dpi_x).min(w / 2);
    let gap_y = scale(8, dpi_y).min(h / 2);
    let width = scale(WIDTH, dpi_x).min(w - 2 * gap_x).max(1);
    let height = scale(PANEL_HEIGHT, dpi_y).min(h - 2 * gap_y).max(1);
    PanelRect {
        x: (w - width) / 2,
        y: h - gap_y - height,
        width,
        height,
    }
}

pub(crate) fn agent_panel(w: i32, h: i32, x: u32, _y: u32) -> PanelRect {
    let width = (960 * x as i32 / 96).min(w).max(1);
    // Agent cards include their own bottom gap so the scrim reaches the taskbar.
    PanelRect {
        width,
        x: (w - width) / 2,
        y: 0,
        height: h.max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_panel_keeps_the_composer_centered_in_the_work_area() {
        let r = agent_panel(1920, 1032, 144, 144);
        assert_eq!((r.x, r.y, r.width, r.height), (240, 0, 1440, 1032));
        assert_eq!(agent_panel(800, 620, 96, 96).width, 800);
    }

    #[test]
    fn results_grow_by_row_until_the_list_scrolls() {
        let rows = |count| list_height(std::iter::repeat_n(true, count));
        assert_eq!(list_height([false].into_iter()), ROW_HEIGHT);
        assert_eq!(
            list_height([false, true, false].into_iter()),
            3 * ROW_HEIGHT + 2 * ROW_GAP + SUBTITLE_HEIGHT
        );
        assert_eq!(rows(7), rows(100));
        assert_eq!(rows(7) + CARD_FRAME + GAP + BAR_HEIGHT, PANEL_HEIGHT);
    }

    #[test]
    fn sits_above_the_taskbar_at_each_scale() {
        for (dpi, gap, width, height) in
            [(96, 8, 724, 480), (120, 10, 905, 600), (144, 12, 1086, 720)]
        {
            let r = bottom_center(1920, 1032, dpi, dpi);
            assert_eq!((r.width, r.height), (width, height));
            assert_eq!(r.x, (1920 - width) / 2);
            assert_eq!(r.y + height, 1032 - gap);
        }
    }

    #[test]
    fn fits_small_work_areas_without_covering_the_taskbar() {
        let r = bottom_center(800, 600, 144, 144);
        assert_eq!((r.x, r.y, r.width, r.height), (12, 12, 776, 576));
    }
}
