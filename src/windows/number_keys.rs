//! The labels and keyboard handler use the same set of visible results.
use super::{Mode, Panel, placement};
use gpui::Modifiers;
use shortcnt::settings::Hotkey;
use std::ops::Range;

#[derive(Default, PartialEq, Eq, Debug)]
pub(super) struct NumberKeys {
    revision: u64,
    rows: Range<usize>,
    reserved: [Option<usize>; 2],
}

impl Panel {
    pub(super) fn agent_digit(&self, index: usize) -> Option<usize> {
        NumberKeys::for_rows(0, 0..9, [&self.config.hotkey, &self.config.agents_hotkey])
            .digit(index)
    }

    pub(super) fn number_keys(&self) -> NumberKeys {
        if !self.config.quick_select || self.mode != Mode::Search || self.pending.is_some() {
            return NumberKeys::default();
        }
        NumberKeys::new(
            self.rows_revision,
            self.hits.len(),
            -f32::from(self.scroll.offset().y),
            f32::from(self.scroll.bounds().size.height),
            [&self.config.hotkey, &self.config.agents_hotkey],
        )
    }
}

impl NumberKeys {
    fn new(revision: u64, count: usize, offset: f32, viewport: f32, hotkeys: [&str; 2]) -> Self {
        // Scroll events can stop between rows or overshoot either end. Only
        // number rows whose center is inside the viewport.
        let height = placement::ROW_HEIGHT as f32;
        let full = count.min(placement::VISIBLE_ROWS) as f32 * height;
        let visible = if viewport > 0. {
            viewport.min(full)
        } else {
            full
        };
        let top = offset.clamp(0., count as f32 * height - visible);
        let first = (top / height).round() as usize;
        let end = ((top + visible) / height).round() as usize;
        Self::for_rows(revision, first..end, hotkeys)
    }

    fn for_rows(revision: u64, rows: Range<usize>, hotkeys: [&str; 2]) -> Self {
        // Windows handles the global shortcut before the focused window.
        let reserved = hotkeys.map(|hotkey| {
            Hotkey::parse(hotkey)
                .filter(|k| k.alt && !k.ctrl && !k.shift && matches!(k.key, b'1'..=b'9'))
                .map(|k| (k.key - b'0') as usize)
        });
        Self {
            revision,
            rows,
            reserved,
        }
    }

    pub(super) fn digit(&self, index: usize) -> Option<usize> {
        if !self.rows.contains(&index) {
            return None;
        }
        (1..=9)
            .filter(|d| !self.reserved.contains(&Some(*d)))
            .nth(index - self.rows.start)
    }

    pub(super) fn index(&self, key: &str, mods: Modifiers) -> Option<usize> {
        let [digit @ b'1'..=b'9'] = *key.as_bytes() else {
            return None;
        };
        if mods != Modifiers::alt() {
            return None;
        }
        self.rows
            .clone()
            .find(|&i| self.digit(i) == Some((digit - b'0') as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_alt_and_an_assigned_digit_execute() {
        let keys = NumberKeys::new(1, 3, 0., 0., ["Alt+Space", ""]);
        assert_eq!(keys.index("2", Modifiers::alt()), Some(1));
        for key in ["0", "4", "9", "12", "f1"] {
            assert_eq!(keys.index(key, Modifiers::alt()), None);
        }
        for mods in [
            Modifiers::none(),
            Modifiers::control(),
            Modifiers {
                control: true,
                ..Modifiers::alt()
            },
            Modifiers {
                shift: true,
                ..Modifiers::alt()
            },
        ] {
            assert_eq!(keys.index("1", mods), None);
        }
        assert_eq!(NumberKeys::default().index("1", Modifiers::alt()), None);
    }

    #[test]
    fn numbering_tracks_visible_rows_and_rejects_stale_results() {
        let height = placement::ROW_HEIGHT as f32;
        let visible = placement::VISIBLE_ROWS as f32 * height;
        let keys = NumberKeys::new(1, 20, 2.8 * height, visible, ["Alt+Space", ""]);
        assert_eq!(keys.digit(2), None);
        assert_eq!(keys.digit(3), Some(1));
        assert_eq!(keys.index("7", Modifiers::alt()), Some(9));
        assert_eq!(keys.digit(10), None);
        assert_ne!(
            keys,
            NumberKeys::new(2, 20, 2.8 * height, visible, ["Alt+Space", ""])
        );
        let bottom = NumberKeys::new(1, 20, 25. * height, visible, ["Alt+Space", ""]);
        assert_eq!(bottom.index("7", Modifiers::alt()), Some(19));
        let short = NumberKeys::new(1, 20, 0., 3. * height, ["Alt+Space", ""]);
        assert_eq!(short.index("4", Modifiers::alt()), None);
    }

    #[test]
    fn skip_the_global_shortcut_in_both_labels_and_bindings() {
        let keys = NumberKeys::new(1, 9, 0., 0., ["Alt+2", "Alt+4"]);
        assert_eq!(keys.index("2", Modifiers::alt()), None);
        assert_eq!(keys.index("4", Modifiers::alt()), None);
        assert_eq!(keys.digit(2), Some(5));
        assert_eq!(keys.digit(1), Some(3));
        for i in 0..placement::VISIBLE_ROWS {
            let digit = keys.digit(i).unwrap().to_string();
            assert_eq!(keys.index(&digit, Modifiers::alt()), Some(i));
        }
    }
}
