use super::hairline::Icon;
use super::ui::{self, Colors, MONO, button, hint, line};
use super::{
    Mode, Panel, placement,
    rows::{Row, RowKind},
};
use gpui::{prelude::*, *};

impl Panel {
    fn bottom_bar(&self, p: Colors, window: &Window, cx: &Context<Self>) -> Div {
        let focused =
            self.mode == Mode::Search && self.input.read(cx).focus_handle(cx).is_focused(window);
        let bar = p
            .input(focused)
            .items_center()
            .gap(px(6.))
            .h(px(placement::BAR_HEIGHT as f32));
        if self.mode == Mode::Search {
            bar.child(
                div()
                    .id("search-field")
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(4.))
                    .flex_1()
                    .min_w_0()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.input.update(cx, |field, cx| field.focus(window, cx));
                        }),
                    )
                    .child(Icon::SEARCH.render(p.muted, false))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(gpui_base::input::Input::new(&self.input)),
                    ),
            )
            .when(self.config.agents_enabled, |d| {
                d.child(
                    button("open-agents")
                        .text_color(rgb(p.muted))
                        .on_click(cx.listener(|this, _, window, cx| this.show_agents(window, cx)))
                        .child(Icon::CHAT.render(p.text, false))
                        .child(self.tr("Agents", "Agentes")),
                )
            })
            .child(
                button("settings")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.switch(Mode::Settings, window, cx)),
                    )
                    .child(Icon::SETTINGS.render(p.muted, false)),
            )
        } else {
            let label = if self.mode == Mode::Actions {
                self.hits[self.selected].title.clone()
            } else {
                self.tr("Settings", "Configuración").into()
            };
            bar.child(
                button("back")
                    .on_click(cx.listener(|this, _, window, cx| this.back(window, cx)))
                    .child(Icon::BACK.render(p.muted, false)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .when(
                matches!(self.mode, Mode::Settings | Mode::Providers),
                |bar| {
                    bar.child(
                        p.detail()
                            .pr(px(7.))
                            .font_family(MONO)
                            .text_size(px(11.))
                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                    )
                },
            )
        }
    }

    fn options_card(&self, rows: Vec<Row>, p: Colors, cx: &Context<Self>) -> Div {
        let search = self.mode == Mode::Search;
        let index = if search { self.selected } else { self.cursor };
        let count = rows.len();
        // Keep mouse-down state attached to the displayed result set.
        let mut list = ui::list(("items", self.rows_revision), &self.scroll)
            .on_scroll(cx.listener(|_, _: &ScrollEvent, window, cx| {
                cx.on_next_frame(window, |this, _, _| {
                    if this.visible && this.mode == Mode::Search {
                        this.icons_from(this.scroll.logical_scroll_top().0);
                    }
                });
            }))
            .h(px(
                placement::list_height(rows.iter().map(|row| !row.description.is_empty())) as f32,
            ));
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
                    .h_full()
                    .justify_center()
                    .items_center()
                    .gap(px(9.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .child(div().text_color(rgb(p.muted)).child(description)),
            );
        }
        for (i, row) in rows.into_iter().enumerate() {
            list = list.child(self.entry(i, row, index == i, p, cx));
        }
        if let Some(step) = self.config.setup_step {
            return self.setup_card(step, p, cx).child(list);
        }
        p.menu().child(list).child(self.footer(p, index, count, cx))
    }

    fn entry(&self, i: usize, row: Row, selected: bool, p: Colors, cx: &Context<Self>) -> Div {
        let revision = self.rows_revision;
        let mode = self.mode;
        let calculation = matches!(row.kind, RowKind::Calculation);
        let current = move |panel: &Panel| {
            panel.visible
                && !panel.choosing
                && panel.mode == mode
                && panel.rows_revision == revision
        };
        let graphic = if let Some(image) = row.image {
            img(image).size(px(26.)).into_any_element()
        } else {
            row.icon.render(p.muted, false).into_any_element()
        };
        let detail = if mode == Mode::Search {
            line()
                .when(row.favorite, |d| {
                    d.child(Icon::FAVORITE.render(p.text, true))
                })
                .when(row.pinned, |d| {
                    d.child(
                        p.badge()
                            .child(Icon::PIN.render(p.text, true))
                            .child(self.tr("Pinned", "Fijado")),
                    )
                })
                .child(p.badge().child(row.trailing))
        } else {
            let detail = p.detail();
            match row.kind {
                RowKind::Shortcut if mode == Mode::Capture && selected => detail
                    .child(self.tr("Press", "Pulsa"))
                    .child(hint("Ctrl", p))
                    .child(self.tr("or", "o"))
                    .child(hint("Alt", p))
                    .child(self.tr("with another key", "junto con otra tecla")),
                RowKind::Shortcut if row.trailing.is_empty() => {
                    detail.child(self.tr("Unassigned", "Sin asignar"))
                }
                RowKind::Shortcut => hint(&row.trailing, p),
                RowKind::QuickSelect => detail
                    .child(hint(self.tr("Alt+number", "Alt+número"), p))
                    .child(row.trailing),
                _ => detail.child(row.trailing),
            }
        };
        let main = ui::option_body(("item", i), !row.description.is_empty())
            .child(graphic)
            .child(
                p.label(
                    row.label,
                    row.description,
                    selected,
                    self.rendered_keys.digit(i),
                )
                .when(calculation, |d| d.font_family(MONO)),
            )
            .child(detail.flex_none())
            .when(matches!(row.kind, RowKind::Submenu), |d| {
                d.child(Icon::RIGHT.render(p.muted, false))
            })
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
                Mode::Agents | Mode::Providers | Mode::Capture => (),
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
            );
        p.option(false, selected).child(main)
    }

    fn footer(&self, p: Colors, index: usize, count: usize, cx: &Context<Self>) -> Div {
        let search = self.mode == Mode::Search;
        let mut footer = p
            .detail()
            .h(px(placement::FOOTER_HEIGHT as f32))
            .px(px(10.))
            .gap(px(6.));
        if let Some(status) = &self.status {
            footer = footer.child(div().flex_1().min_w_0().truncate().child(status.clone()));
        } else {
            let caption = match self.mode {
                Mode::Search if self.query.is_empty() => self.tr(
                    "Favorites & frequent apps",
                    "Favoritos y aplicaciones frecuentes",
                ),
                Mode::Search => self.tr("Results", "Resultados"),
                Mode::Actions => self.tr("Actions", "Acciones"),
                _ => self.tr("Preferences", "Preferencias"),
            };
            footer = footer
                .child(caption)
                .when(count > 0, |d| {
                    d.child(div().font_family(MONO).text_size(px(11.)).child(format!(
                        "{}/{}",
                        index + 1,
                        count
                    )))
                })
                .child(div().flex_1());
        }
        if search && count > 0 {
            footer = footer.child(
                button("actions")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.switch(Mode::Actions, window, cx)),
                    )
                    .child(self.tr("Actions", "Acciones"))
                    .child(hint("Ctrl+K", p)),
            );
        } else if search {
            footer = footer
                .child(self.tr("Settings", "Ajustes"))
                .child(hint("Ctrl+,", p));
        } else {
            footer = footer
                .child(self.tr("Back", "Volver"))
                .child(hint("Esc", p));
        }
        let label = match self.mode {
            Mode::Search => self
                .hits
                .get(self.selected)
                .map(|hit| self.action_name(hit.primary_action()).1),
            Mode::Actions | Mode::Settings => Some(self.tr("Select", "Elegir")),
            _ => None,
        };
        footer.when_some(label, |d, text| d.child(text).child(hint("Enter", p)))
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.mode == Mode::Agents {
            return self.agent_view(window, cx);
        }
        let p = Colors::new(self.dark);
        self.rendered_keys = self.number_keys();
        let rows = self.rows();
        let show_card = !rows.is_empty()
            || self.status.is_some()
            || (!self.query.trim().is_empty() && self.pending.is_none());
        let panel = cx.weak_entity();
        p.root()
            .track_focus(&self.focus)
            .when(self.mode == Mode::Providers, |layout| {
                layout.child(self.provider_menu(p, window, cx))
            })
            .when(show_card && self.mode != Mode::Providers, |layout| {
                layout.child(self.options_card(rows, p, cx))
            })
            .when(self.config.setup_step.is_none(), |d| {
                d.child(self.bottom_bar(p, window, cx))
            })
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
