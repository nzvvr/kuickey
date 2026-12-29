//! The labels and keyboard handler use the same set of visible results.
use super::{Mode, Panel};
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
        NumberKeys::for_rows(
            0,
            0..9,
            [&self.config.hotkey, self.config.active_agents_hotkey()],
        )
        .digit(index)
    }

    pub(super) fn number_keys(&self) -> NumberKeys {
        if !self.config.quick_select || self.mode != Mode::Search || self.pending.is_some() {
            return NumberKeys::default();
        }
        // The same list can contain both one- and two-line options. GPUI
        // reports their unscrolled bounds, including the inter-row gaps.
        let scroll = &self.scroll;
        let top = scroll.bounds().top() - scroll.offset().y;
        let viewport = top..top + scroll.bounds().size.height;
        let start = scroll.top_item();
        let end = (scroll.bottom_item() + 1).min(self.hits.len());
        let centers =
            (start..end).filter_map(|i| scroll.bounds_for_item(i).map(|b| (i, b.center().y)));
        NumberKeys::for_rows(
            self.rows_revision,
            visible_rows(centers, viewport),
            [&self.config.hotkey, self.config.active_agents_hotkey()],
        )
    }
}

fn visible_rows<T: PartialOrd>(
    centers: impl Iterator<Item = (usize, T)>,
    viewport: Range<T>,
) -> Range<usize> {
    let mut visible = centers
        .filter(|(_, center)| viewport.contains(center))
        .map(|(i, _)| i);
    let Some(first) = visible.next() else {
        return 0..0;
    };
    first..visible.last().unwrap_or(first) + 1
}

impl NumberKeys {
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
        let keys = NumberKeys::for_rows(1, 0..3, ["Alt+Space", ""]);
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
        let centers = [18, 64, 110, 148, 194];
        let rows = |viewport| visible_rows(centers.into_iter().enumerate(), viewport);
        assert_eq!(rows(0..0), 0..0);
        assert_eq!(rows(0..110), 0..2);
        assert_eq!(rows(64..200), 1..5);
        let keys = NumberKeys::for_rows(1, rows(32..150), ["Alt+Space", ""]);
        assert_eq!(keys.digit(0), None);
        assert_eq!(keys.digit(1), Some(1));
        assert_eq!(keys.index("3", Modifiers::alt()), Some(3));
        assert_eq!(keys.index("4", Modifiers::alt()), None);
        assert_ne!(
            keys,
            NumberKeys::for_rows(2, rows(32..150), ["Alt+Space", ""])
        );
    }

    #[test]
    fn skip_the_global_shortcut_in_both_labels_and_bindings() {
        let keys = NumberKeys::for_rows(1, 0..9, ["Alt+2", "Alt+4"]);
        assert_eq!(keys.index("2", Modifiers::alt()), None);
        assert_eq!(keys.index("4", Modifiers::alt()), None);
        assert_eq!(keys.digit(2), Some(5));
        assert_eq!(keys.digit(1), Some(3));
        for i in 0..7 {
            let digit = keys.digit(i).unwrap().to_string();
            assert_eq!(keys.index(&digit, Modifiers::alt()), Some(i));
        }
    }
}
