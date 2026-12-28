//! Offsets and dimensions in pixels, relative to the monitor's work area.
pub(crate) const RADIUS: f32 = 16.;
pub(crate) const BAR_HEIGHT: i32 = 64;
pub(crate) const GAP: i32 = 10;
pub(crate) const SECTION_HEIGHT: i32 = 38;
pub(crate) const ROW_HEIGHT: i32 = 44;
pub(crate) const FOOTER_GAP: i32 = 6;
pub(crate) const FOOTER_HEIGHT: i32 = 44;
pub(crate) const VISIBLE_ROWS: usize = 7;
const CARD_FRAME: i32 = SECTION_HEIGHT + FOOTER_GAP + FOOTER_HEIGHT + 2; // two 1 px borders
const PANEL_HEIGHT: i32 = BAR_HEIGHT + GAP + CARD_FRAME + VISIBLE_ROWS as i32 * ROW_HEIGHT;

pub(crate) fn list_height(rows: usize) -> i32 {
    if rows == 0 {
        76 // Room for the empty-state message.
    } else {
        rows.min(VISIBLE_ROWS) as i32 * ROW_HEIGHT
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
    let width = scale(724, dpi_x).min(w - 2 * gap_x).max(1);
    let height = scale(PANEL_HEIGHT, dpi_y).min(h - 2 * gap_y).max(1);
    PanelRect {
        x: (w - width) / 2,
        y: h - gap_y - height,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_grow_by_row_until_the_list_scrolls() {
        assert_eq!(list_height(1), ROW_HEIGHT);
        assert_eq!(list_height(3), 3 * ROW_HEIGHT);
        assert_eq!(list_height(7), list_height(100));
        assert_eq!(list_height(7) + CARD_FRAME + GAP + BAR_HEIGHT, PANEL_HEIGHT);
    }

    #[test]
    fn sits_above_the_taskbar_at_each_scale() {
        for (dpi, gap, width, height) in
            [(96, 8, 724, 472), (120, 10, 905, 590), (144, 12, 1086, 708)]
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
