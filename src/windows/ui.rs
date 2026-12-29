//! Shared visual primitives for the launcher, settings and agents.
use super::placement;
use gpui::{prelude::*, *};
use std::borrow::Cow;

const SANS: &str = "Geist";
pub(super) const MONO: &str = "Geist Mono";

pub(super) fn register_fonts(cx: &App) {
    // GPUI can fall back to its system font stack if a face is unavailable.
    let _ = cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/GeistMono-Regular.ttf")),
    ]);
}

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub(super) panel: u32,
    pub(super) text: u32,
    pub(super) muted: u32,
    pub(super) hover: u32,
    pub(super) selected: u32,
    border_base: u32,
    border_focus: u32,
}
impl Colors {
    pub(super) fn new(dark: bool) -> Self {
        if dark {
            Self {
                panel: 0x1b1c21,
                text: 0xf1f2f5,
                muted: 0xadb3bf,
                hover: 0x2d3037,
                selected: 0x423254,
                border_base: 0x31333b,
                border_focus: 0x505259,
            }
        } else {
            Self {
                panel: 0xfbfbfd,
                text: 0x181e29,
                muted: 0x586378,
                hover: 0xe9ecf1,
                selected: 0xeae6ef,
                border_base: 0xd9dee4,
                border_focus: 0xdfe3e8,
            }
        }
    }
    pub(super) fn card(self) -> Div {
        div()
            .w_full()
            .bg(rgb(self.panel))
            .rounded(px(placement::RADIUS))
            .text_color(rgb(self.text))
            .overflow_hidden()
    }

    pub(super) fn root(self) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .gap(px(placement::GAP as f32))
            .font_family(SANS)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(rgb(self.text))
    }

    pub(super) fn input(self, focused: bool) -> Div {
        self.card()
            .flex_none()
            .flex()
            .border_1()
            .border_color(rgb(if focused {
                self.border_focus
            } else {
                self.border_base
            }))
            .px(px(7.))
    }

    pub(super) fn menu(self) -> Div {
        self.card()
            .flex()
            .flex_col()
            .min_h_0()
            .p(px(placement::CARD_PADDING as f32))
    }

    pub(super) fn option(self, hot: bool, selected: bool) -> Div {
        line()
            .w_full()
            .flex_none()
            .rounded(px(13.))
            .when(selected, |d| d.bg(rgb(self.selected)))
            .when(hot && !selected, |d| d.bg(rgb(self.hover)))
            .when(!selected, |d| d.hover(move |s| s.bg(rgb(self.hover))))
    }

    pub(super) fn detail(self) -> Div {
        line()
            .flex_none()
            .text_color(rgb(self.muted))
            .text_size(px(12.))
            .line_height(px(16.))
    }

    pub(super) fn badge(self) -> Div {
        self.detail()
            .px(px(6.))
            .py(px(2.))
            .rounded_full()
            .bg(rgb(self.hover))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
    }

    pub(super) fn label(
        self,
        title: String,
        sub: String,
        selected: bool,
        digit: Option<usize>,
    ) -> Div {
        let label = line()
            .child(
                div()
                    .truncate()
                    .font_weight(if selected {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::MEDIUM
                    })
                    .child(title),
            )
            .when_some(digit, |d, n| d.child(hint(&format!("Alt+{n}"), self)));
        div()
            .flex_1()
            .min_w_0()
            .child(label)
            .when(!sub.is_empty(), |d| {
                d.child(
                    div()
                        .truncate()
                        .line_height(px(placement::SUBTITLE_HEIGHT as f32))
                        .text_color(rgb(self.muted))
                        .text_size(px(12.))
                        .child(sub),
                )
            })
    }
}

pub(super) fn list(id: impl Into<ElementId>, scroll: &ScrollHandle) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .flex()
        .flex_col()
        .gap(px(placement::ROW_GAP as f32))
}

pub(super) fn option_body(id: impl Into<ElementId>, subtitle: bool) -> Stateful<Div> {
    let height = placement::ROW_HEIGHT
        + if subtitle {
            placement::SUBTITLE_HEIGHT
        } else {
            0
        };
    line()
        .id(id)
        .cursor_pointer()
        .flex_1()
        .h(px(height as f32))
        .gap(px(10.))
        .px(px(10.))
}

pub(super) fn button(id: impl Into<ElementId>) -> Stateful<Div> {
    line()
        .id(id)
        .cursor_pointer()
        .flex_none()
        .h(px(28.))
        .min_w(px(28.))
        .justify_center()
        .px(px(7.))
        .rounded_full()
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .hover(|s| s.bg(rgba(0x99999933)))
}

pub(super) fn line() -> Div {
    div().flex().items_center().gap(px(4.)).min_w_0()
}
pub(super) fn hint(label: &str, p: Colors) -> Div {
    line()
        .flex_none()
        .text_size(px(10.))
        .font_family(MONO)
        .font_weight(FontWeight::NORMAL)
        .line_height(px(14.))
        .text_color(rgb(p.muted))
        .children(label.split('+').map(|part| {
            div()
                .rounded(px(4.))
                .bg(rgb(p.hover))
                .py(px(2.))
                .px(px(4.))
                .child(part.to_owned())
        }))
}
