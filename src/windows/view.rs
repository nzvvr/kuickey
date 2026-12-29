use super::hairline::Icon;
use super::{
    Mode, Panel, placement,
    rows::{Row, RowKind},
};
use gpui::{prelude::*, *};
use std::{borrow::Cow, sync::Arc};

const SANS: &str = "Geist";
const MONO: &str = "Geist Mono";
const BADGE_TEXT_SIZE: f32 = 11.;

pub(super) fn register_fonts(cx: &App) {
    // GPUI can fall back to its system font stack if a face is unavailable.
    let _ = cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/GeistMono-Regular.ttf")),
    ]);
}

fn logo(dark: bool) -> Arc<Image> {
    use std::sync::LazyLock;
    static DARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../assets/brand/shortcnt-mono-dark.svg").to_vec(),
        ))
    });
    static LIGHT: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../assets/brand/shortcnt-mono-light.svg").to_vec(),
        ))
    });
    if dark { DARK.clone() } else { LIGHT.clone() }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    edge: u32,
    text: u32,
    muted: u32,
    accent: u32,
    pin_ink: u32,
    selected: u32,
    hover: u32,
    tile: u32,
}
impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x191b20,
                edge: 0x32353e,
                text: 0xf2f4f8,
                muted: 0xa1a7b3,
                accent: 0x73dfbc,
                pin_ink: 0x73dfbc,
                selected: 0x293c39,
                hover: 0x252830,
                tile: 0x30343b,
            }
        } else {
            Self {
                bg: 0xfcfcfd,
                edge: 0xe1e4e8,
                text: 0x191e28,
                muted: 0x606879,
                accent: 0x087459,
                pin_ink: 0x06644c,
                selected: 0xe0f3ed,
                hover: 0xf0f2f6,
                tile: 0xe7ebf0,
            }
        }
    }
}

fn shortcut(label: &str, p: Palette) -> Div {
    let mut keys = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(3.))
        .font_family(MONO)
        .text_size(px(BADGE_TEXT_SIZE))
        .text_color(rgb(p.muted));
    for (i, key) in label.split('+').enumerate() {
        if i > 0 {
            keys = keys.child("+");
        }
        keys = keys.child(keycap(key.trim().to_owned(), p));
    }
    keys
}

fn keycap(label: impl Into<SharedString>, p: Palette) -> Div {
    let size = px(20.);
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .min_w(size)
        .h(size)
        .rounded(px(3.))
        .bg(rgb(p.bg))
        .border_1()
        .border_b_2()
        .border_color(rgb(p.muted).opacity(0.35))
        .px(px(4.))
        .font_family(MONO)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(BADGE_TEXT_SIZE))
        .text_color(rgb(p.text))
        .child(label.into())
}

fn result_badge() -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(22.))
        .px(px(7.))
        .rounded(px(6.))
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(BADGE_TEXT_SIZE))
}

// Keep the bar's alignment and click targets independent of the glyph size.
fn bar_icon(icon: Icon, color: u32) -> Div {
    div()
        .size(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(icon.render(color, false))
}

fn surface(p: Palette) -> Div {
    div()
        .w_full()
        .flex()
        .rounded(px(placement::RADIUS))
        .border_1()
        .border_color(rgb(p.edge))
        .bg(rgb(p.bg))
        .overflow_hidden()
}

impl Panel {
    fn bottom_bar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let bar = surface(p)
            .flex_none()
            .items_center()
            .gap(px(14.))
            .h(px(placement::BAR_HEIGHT as f32))
            .pl(px(22.))
            .pr(px(14.));
        if self.mode == Mode::Search {
            bar.child(
                div()
                    .id("search-field")
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .flex_1()
                    .min_w_0()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.input.update(cx, |field, cx| field.focus(window, cx));
                        }),
                    )
                    .child(bar_icon(Icon::SEARCH, p.muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(18.))
                            .child(gpui_base::input::Input::new(&self.input)),
                    ),
            )
            .child(
                div()
                    .id("open-agents")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .rounded_full()
                    .px(px(9.))
                    .h(px(28.))
                    .text_color(rgb(p.muted))
                    .text_size(px(12.))
                    .hover(move |s| s.bg(rgb(p.tile)).text_color(rgb(p.text)))
                    .on_click(cx.listener(|this, _, window, cx| this.show_agents(window, cx)))
                    .child(bar_icon(Icon::CHAT, p.muted))
                    .child(self.tr("Agents", "Agentes")),
            )
            .child(
                div()
                    .id("settings")
                    .cursor_pointer()
                    .rounded(px(9.))
                    .p(px(8.))
                    .hover(move |s| s.bg(rgb(p.tile)))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.switch(Mode::Settings, window, cx)),
                    )
                    .child(bar_icon(Icon::SETTINGS, p.muted)),
            )
        } else {
            let label = if self.mode == Mode::Actions {
                self.hits[self.selected].title.clone()
            } else {
                self.tr("Settings", "Configuración").into()
            };
            bar.child(
                div()
                    .id("back")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.back(window, cx)))
                    .child(bar_icon(Icon::BACK, p.accent)),
            )
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.))
                    .child(label),
            )
        }
    }

    fn options_card(&self, rows: Vec<Row>, p: Palette, cx: &mut Context<Self>) -> Div {
        let search = self.mode == Mode::Search;
        let index = if search { self.selected } else { self.cursor };
        let caption = match self.mode {
            Mode::Search if self.query.is_empty() => self.tr(
                "Favorites & frequent apps",
                "Favoritos y aplicaciones frecuentes",
            ),
            Mode::Search => self.tr("Results", "Resultados"),
            Mode::Actions => self.tr("Actions", "Acciones"),
            Mode::Agents | Mode::Settings | Mode::Capture => self.tr("Preferences", "Preferencias"),
        };
        let section = div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(22.))
            .h(px(placement::SECTION_HEIGHT as f32))
            .flex_none()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(p.muted))
            .child(caption)
            .when(!rows.is_empty(), |d| {
                d.child(
                    div()
                        .font_family(MONO)
                        .font_weight(FontWeight::NORMAL)
                        .child(format!("{} / {}", index + 1, rows.len())),
                )
            });
        let mut list = div()
            // Mouse-down state belongs to the displayed results. A refresh
            // between press and release must not launch a replacement row.
            .id(("items", self.rows_revision))
            .on_scroll(cx.listener(|_, _: &ScrollEvent, window, cx| {
                cx.on_next_frame(window, |this, _, _| {
                    if this.visible && this.mode == Mode::Search {
                        this.icons_from(this.scroll.logical_scroll_top().0);
                    }
                });
            }))
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .min_h_0()
            .h(px(placement::list_height(rows.len()) as f32))
            .mx(px(10.));
        if rows.is_empty() {
            let (title, description) = if self.query.trim().is_empty() {
                (
                    self.tr("Find your first app", "Busca tu primera aplicación"),
                    self.tr(
                        "Start typing or choose folders in Settings.",
                        "Escribe o elige las carpetas en Ajustes.",
                    ),
                )
            } else if self.pending.is_some() {
                ("", "")
            } else {
                (
                    self.tr("No results", "Sin resultados"),
                    self.tr(
                        "Try a shorter name or check your search folders.",
                        "Prueba un nombre más corto o revisa las carpetas.",
                    ),
                )
            };
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .justify_center()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(18.))
                            .child(title),
                    )
                    .child(div().text_color(rgb(p.muted)).child(description)),
            );
        }
        for (i, row) in rows.into_iter().enumerate() {
            list = list.child(self.entry(i, row, index == i, p, cx));
        }
        surface(p)
            .flex_col()
            .min_h_0()
            .child(section)
            .child(list)
            .child(self.footer(p, cx))
    }

    fn entry(
        &self,
        i: usize,
        row: Row,
        selected: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let revision = self.rows_revision;
        let mode = self.mode;
        let calculation = matches!(row.kind, RowKind::Calculation);
        let current = move |panel: &Panel| {
            panel.visible
                && !panel.choosing
                && panel.mode == mode
                && panel.rows_revision == revision
        };
        let tint = if selected { p.accent } else { p.muted };
        let graphic = if let Some(image) = row.image {
            img(image).size(px(26.)).into_any_element()
        } else {
            row.icon.render(tint, selected).into_any_element()
        };
        let detail = if mode == Mode::Search {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .when(row.favorite, |d| d.child(Icon::FAVORITE.render(tint, true)))
                .when(row.pinned, |d| {
                    d.child(
                        result_badge()
                            .bg(rgb(p.accent).opacity(0.10))
                            .text_color(rgb(p.pin_ink))
                            .gap(px(3.))
                            .child(Icon::PIN.render(p.pin_ink, true))
                            .child(self.tr("Pinned", "Fijado")),
                    )
                })
                .child(
                    result_badge()
                        .bg(rgb(p.tile))
                        .text_color(rgb(p.muted))
                        .child(row.trailing),
                )
                .when_some(self.rendered_keys.digit(i), |d, digit| {
                    d.child(shortcut(&format!("Alt+{digit}"), p))
                })
        } else {
            let detail = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_color(rgb(tint))
                .text_size(px(12.));
            match row.kind {
                RowKind::Shortcut if mode == Mode::Capture && selected => detail
                    .child(self.tr("Press", "Pulsa"))
                    .child(keycap("Ctrl", p))
                    .child(self.tr("or", "o"))
                    .child(keycap("Alt", p))
                    .child(self.tr("with another key", "junto con otra tecla")),
                RowKind::Shortcut if row.trailing.is_empty() => {
                    detail.child(self.tr("Unassigned", "Sin asignar"))
                }
                RowKind::Shortcut => shortcut(&row.trailing, p),
                RowKind::QuickSelect => detail
                    .child(shortcut(self.tr("Alt+number", "Alt+número"), p))
                    .child(row.trailing),
                _ => detail.child(row.trailing),
            }
        };
        div()
            .id(("item", i))
            .h(px(placement::ROW_HEIGHT as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(11.))
            .rounded(px(10.))
            .px(px(12.))
            .cursor_pointer()
            .when(selected, |d| d.bg(rgb(p.selected)))
            .when(!selected, |d| d.hover(move |s| s.bg(rgb(p.hover))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(29.))
                    .flex_none()
                    .child(graphic),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .when(calculation, |d| d.font_family(MONO))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .when(!calculation, |d| d.font_weight(FontWeight::MEDIUM))
                            .child(row.label),
                    )
                    .when(!row.description.is_empty(), |d| {
                        d.child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(rgb(p.muted))
                                .child(row.description),
                        )
                    }),
            )
            .child(detail.flex_none())
            .on_click(cx.listener(move |this, _, window, cx| match this.mode {
                _ if !current(this) => (),
                Mode::Search if this.pending.is_some() || i >= this.hits.len() => (),
                Mode::Search => {
                    this.selected = i;
                    this.execute(window, cx);
                }
                Mode::Actions => {
                    this.cursor = i;
                    this.execute(window, cx);
                }
                Mode::Settings => {
                    this.cursor = i;
                    this.setting(window, cx);
                }
                Mode::Agents | Mode::Capture => (),
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    if current(this)
                        && this.mode == Mode::Search
                        && this.pending.is_none()
                        && i < this.hits.len()
                    {
                        this.selected = i;
                        this.switch(Mode::Actions, window, cx);
                    }
                }),
            )
    }

    fn footer(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let search = self.mode == Mode::Search;
        let mut footer = div()
            .h(px(placement::FOOTER_HEIGHT as f32))
            .flex_none()
            .mt(px(placement::FOOTER_GAP as f32))
            .border_t_1()
            .border_color(rgb(p.edge))
            .pl(px(18.))
            .pr(px(22.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .child(img(logo(self.dark)).w(px(85.)).h(px(18.)).flex_none())
            .when(self.mode == Mode::Settings && self.status.is_none(), |d| {
                d.child(
                    div()
                        .text_color(rgb(p.muted))
                        .font_family(MONO)
                        .text_size(px(11.))
                        .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                )
            });
        footer = footer.child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(rgb(p.muted))
                .child(self.status.clone().unwrap_or_default()),
        );
        if search && !self.hits.is_empty() {
            footer = footer.child(
                div()
                    .id("actions")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .on_click(
                        cx.listener(|this, _, window, cx| this.switch(Mode::Actions, window, cx)),
                    )
                    .child(self.tr("Actions", "Acciones"))
                    .child(shortcut("Ctrl+K", p)),
            );
        } else if search {
            footer = footer
                .child(self.tr("Settings", "Ajustes"))
                .child(shortcut("Ctrl+,", p));
        } else {
            footer = footer
                .child(self.tr("Back", "Volver"))
                .child(keycap("Esc", p));
        }
        let label = match self.mode {
            Mode::Search => self
                .hits
                .get(self.selected)
                .map(|hit| self.action_name(hit.primary_action()).1),
            Mode::Agents | Mode::Capture => None,
            Mode::Actions | Mode::Settings => Some(self.tr("Select", "Elegir")),
        };
        if let Some(label) = label {
            footer = footer
                .child(div().w(px(1.)).h(px(16.)).mx(px(6.)).bg(rgb(p.edge)))
                .child(label)
                .child(keycap("Enter", p));
        }
        footer
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.mode == Mode::Agents {
            return self.agent_view(window, cx);
        }
        let p = Palette::new(self.dark);
        self.rendered_keys = self.number_keys();
        let rows = self.rows();
        let show_card = !rows.is_empty()
            || self.status.is_some()
            || (!self.query.trim().is_empty() && self.pending.is_none());
        let panel = cx.weak_entity();
        div()
            .size_full()
            .text_color(rgb(p.text))
            .font_family(SANS)
            .text_size(px(14.))
            .flex()
            .flex_col()
            .justify_end()
            .gap(px(placement::GAP as f32))
            .track_focus(&self.focus)
            .when(show_card, |layout| {
                layout.child(self.options_card(rows, p, cx))
            })
            .child(self.bottom_bar(p, cx))
            .on_children_prepainted(move |cards, window, cx| {
                if let Some(panel) = panel.upgrade() {
                    let panel = panel.read(cx);
                    panel.native.clip_to_cards(cards, window.scale_factor());
                    // GPUI applies scroll_to_item after building the rows.
                    if panel.rendered_keys != panel.number_keys() {
                        window.request_animation_frame();
                    }
                }
            })
    }
}
