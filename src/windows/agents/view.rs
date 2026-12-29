use super::{
    Panel, Status,
    menu::{Action, Menu},
};
use crate::platform::hairline::Icon;
use gpui::{prelude::*, *};
use gpui_base::input::{Input, Textarea};
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

#[derive(Clone, Copy)]
struct Colors {
    panel: u32,
    text: u32,
    muted: u32,
    hover: u32,
    selected: u32,
    border_base: u32,
    border_focus: u32,
}
impl Colors {
    fn new(dark: bool) -> Self {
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
    fn card(self) -> Div {
        div()
            .w_full()
            .bg(rgb(self.panel))
            .rounded(px(21.))
            .text_color(rgb(self.text))
            .overflow_hidden()
    }
}

// A single small alpha texture scales to the conversation, including the composer.
// Both sides fade to transparent and the strongest part stays at the taskbar.
fn backdrop() -> Arc<RenderImage> {
    static GRADIENT: LazyLock<Arc<RenderImage>> = LazyLock::new(|| {
        let pixels = image::RgbaImage::from_fn(240, 160, |x, y| {
            let edge = (x.min(239 - x) as f32 / 36.).min(1.);
            let top = (y as f32 / 36.).min(1.);
            let alpha = (edge * edge * (3. - 2. * edge)) * top * (0.55 + 0.45 * y as f32 / 159.);
            image::Rgba([0, 0, 0, (255. * alpha) as u8])
        });
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
    });
    GRADIENT.clone()
}
fn line() -> Div {
    div().flex().items_center().gap(px(4.)).min_w_0()
}
fn hint(label: String, p: Colors) -> Div {
    line()
        .flex_none()
        .text_size(px(10.))
        .font_family("Geist Mono")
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
fn click(id: impl Into<ElementId>, action: Action, cx: &Context<Panel>) -> Stateful<Div> {
    line()
        .id(id)
        .cursor_pointer()
        .on_click(cx.listener(move |panel, _, window, cx| {
            if panel.visible && panel.mode == crate::platform::Mode::Agents && !panel.choosing {
                panel.agent_action(action.clone(), window, cx)
            }
        }))
}
fn button(id: &'static str, action: Action, cx: &Context<Panel>) -> Stateful<Div> {
    click(id, action, cx)
        .flex_none()
        .h(px(28.))
        .min_w(px(28.))
        .justify_center()
        .px(px(7.))
        .rounded_full()
        .hover(|s| s.bg(rgba(0x99999933)))
}

impl Panel {
    fn agent_composer(&self, p: Colors, window: &Window, cx: &Context<Self>) -> Div {
        let a = &self.agents;
        let c = a.book.chat();
        let model = a.rpc.model(c);
        let effort = c
            .effort
            .as_deref()
            .or_else(|| model.and_then(|m| m.default_effort.as_deref()));
        let focused = a.input.read(cx).focus_handle(cx).is_focused(window);
        let stop = c.running && a.menu() != Some(Menu::Question);
        let mark = if self.dark {
            include_bytes!("../../../assets/brand/shortcnt-keycap-mono-light.svg").as_slice()
        } else {
            include_bytes!("../../../assets/brand/shortcnt-keycap-mono-dark.svg").as_slice()
        };
        let send = button(
            "send",
            if stop {
                Action::Stop
            } else if matches!(
                a.menu(),
                Some(Menu::Commands | Menu::Slash | Menu::Question)
            ) {
                self.agent_selection()
            } else if !c.draft.trim().is_empty() {
                Action::Send
            } else {
                Action::None
            },
            cx,
        )
        .bg(rgb(p.text))
        .hover(move |s| s.bg(rgb(p.muted)))
        .px(px(4.))
        .when(stop, |d| d.child(Icon::STOP.render(p.panel, false)))
        .when(!stop, |d| {
            d.child(svg().data(mark).size(px(20.)).text_color(rgb(p.panel)))
        });
        let toolbar = line()
            .w_full()
            .gap(px(6.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(12.))
            .text_color(rgb(p.muted))
            .child(
                button("commands", Action::Open(Menu::Commands), cx)
                    .child(Icon::PLUS.render(p.text, false)),
            )
            .child(
                button("ask", Action::Open(Menu::Approval), cx).child(if c.ask {
                    self.tr("Ask me", "Pregúntame")
                } else {
                    self.tr("Use judgment", "Usar criterio")
                }),
            )
            .child(div().flex_1())
            .child(
                button("model", Action::Open(Menu::Session), cx)
                    .child(Icon::CODEX.render(p.text, false))
                    .child(
                        div()
                            .max_w(px(175.))
                            .truncate()
                            .text_color(rgb(p.text))
                            .child(model.map_or_else(|| "Codex".to_owned(), |m| m.name.clone())),
                    )
                    .when_some(effort, |d, e| d.child(self.effort_label(e)))
                    .when(model.is_some_and(|m| m.fast), |d| {
                        d.child(Icon::BOLT.render(p.text, c.fast))
                    }),
            )
            .child(send);
        p.card()
            .border_1()
            .border_color(rgb(if focused {
                p.border_focus
            } else {
                p.border_base
            }))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(13.))
            .px(px(7.))
            .pb(px(7.))
            .child(
                div()
                    .w_full()
                    .min_h(px(40.))
                    .px(px(4.))
                    .line_height(px(20.))
                    .child(Textarea::new(&a.input)),
            )
            .child(toolbar)
    }
    fn agent_navigation(&self, p: Colors, cx: &Context<Self>) -> Div {
        let a = &self.agents;
        let b = &a.book;
        let c = b.chat();
        let project = b.project();
        let mut bar = line()
            .flex_none()
            .w_full()
            .justify_between()
            .text_size(px(12.))
            .child(
                button("projects", Action::Open(Menu::Projects), cx)
                    .bg(rgb(p.panel))
                    .hover(move |s| s.bg(rgb(p.hover)))
                    .child(Icon::FOLDER.render(p.text, false))
                    .child(div().max_w(px(162.)).truncate().child(project.map_or_else(
                        || self.tr("No project", "Sin proyecto").to_owned(),
                        |v| v.name.clone(),
                    )))
                    .when_some(project, |d, pr| {
                        d.child(
                            div()
                                .bg(rgb(p.hover))
                                .rounded_full()
                                .text_color(rgb(p.muted))
                                .text_size(px(11.))
                                .px(px(6.))
                                .child(if pr.propose {
                                    self.tr("Suggest changes", "Proponer cambios")
                                } else {
                                    self.tr("Read only", "Solo lectura")
                                }),
                        )
                    })
                    .child(Icon::DOWN.render(p.muted, false)),
            );
        let mut right = line().rounded_full();
        let color = if c.current().is_none() {
            right = right.bg(rgb(p.panel));
            p.text
        } else {
            0xffffff
        };
        right = right.text_color(rgb(color));
        for (horizontal, label, pos, count, prev, next) in [
            (
                true,
                "Chat",
                b.active,
                b.chats.len(),
                ("previous-chat", Icon::BACK),
                ("next-chat", Icon::ARROW_RIGHT),
            ),
            (
                false,
                self.tr("Message", "Mensaje"),
                c.selected,
                c.messages.len(),
                ("previous-message", Icon::ARROW_UP),
                ("next-message", Icon::ARROW_DOWN),
            ),
        ] {
            if count == 0 || horizontal && count == 1 && c.messages.is_empty() {
                continue;
            }
            let arrow = |id, icon: Icon, d, enabled| {
                button(
                    id,
                    if enabled {
                        Action::Move(horizontal, d)
                    } else {
                        Action::None
                    },
                    cx,
                )
                .when(!enabled, |b| b.opacity(0.35).cursor_default())
                .child(icon.render(color, false))
            };
            right = right
                .child(arrow(prev.0, prev.1, -1, pos > 0))
                .child(label)
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_size(px(11.))
                        .child(format!("{}/{}", pos + 1, count)),
                )
                .child(arrow(next.0, next.1, 1, pos + 1 < count));
        }
        if !a.rpc.questions.is_empty() {
            right = right.child(
                button("questions", Action::Open(Menu::Pending), cx)
                    .child(format!("? {}", a.rpc.questions.len())),
            )
        }
        if b.chats.len() > 1 || !c.empty() {
            bar = bar.child(
                right
                    .child(
                        button("chats", Action::Open(Menu::History), cx)
                            .child(Icon::CHAT.render(color, false)),
                    )
                    .child(
                        button("new-chat", Action::New, cx).child(Icon::PEN.render(color, false)),
                    ),
            );
        }
        bar
    }

    fn agent_menu(&self, p: Colors, menu: Menu, height: f32, cx: &Context<Self>) -> Div {
        let a = &self.agents;
        let rows = self.agent_rows();
        let mut list = div()
            .id("agent-menu")
            .w_full()
            .max_h(px((height * 0.64 - 140.).clamp(110., 360.)))
            .overflow_y_scroll()
            .track_scroll(&a.scroll)
            .flex()
            .flex_col()
            .gap(px(2.));
        let back = click("agent-back", Action::Back, cx)
            .w_full()
            .flex_none()
            .px(px(10.))
            .gap(px(10.))
            .h(px(36.))
            .rounded(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .when(a.cursor == 0, |d| d.bg(rgb(p.hover)))
            .hover(move |s| s.bg(rgb(p.hover)))
            .child(Icon::BACK.render(p.muted, false))
            .child(self.agent_heading(menu))
            .when(a.cursor == 0, |d| {
                d.child(div().flex_1())
                    .child(self.tr("Back", "Volver"))
                    .child(hint("Enter".into(), p))
            });
        list = list.child(back);
        if menu == Menu::Form
            && let Some(project) = &a.edit
        {
            list = list.child(
                div()
                    .w_full()
                    .p(px(10.))
                    .bg(rgb(p.hover))
                    .rounded(px(12.))
                    .child(Input::new(&a.name))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .child(project.path.display().to_string()),
                    ),
            );
        }
        if menu == Menu::Question
            && let Some(q) = a.question()
        {
            list = list.child(div().p(px(10.)).child(q.prompt.clone()));
        }
        if rows.is_empty() && menu != Menu::Question {
            list = list.child(
                div()
                    .p(px(10.))
                    .text_color(rgb(p.muted))
                    .child(self.tr("No options available", "Sin opciones disponibles")),
            );
        }
        for (i, row) in rows.into_iter().enumerate() {
            let hot = a.cursor == i + 1;
            let project = if let Action::Select(index) = row.action {
                index
            } else {
                None
            };
            let mut label = line().child(
                div()
                    .truncate()
                    .font_weight(if row.selected {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::MEDIUM
                    })
                    .child(row.title),
            );
            if let Some(n) = self.agent_digit(i) {
                label = label.child(hint(format!("Alt+{n}"), p))
            }
            let name = div()
                .flex_1()
                .min_w_0()
                .child(label)
                .when(!row.sub.is_empty(), |d| {
                    d.child(
                        div()
                            .truncate()
                            .text_color(rgb(p.muted))
                            .text_size(px(12.))
                            .child(row.sub),
                    )
                });
            let open = matches!(row.action, Action::Open(_));
            let main = click(("agent-item", i), row.action, cx)
                .flex_1()
                .min_h(px(36.))
                .gap(px(10.))
                .px(px(10.))
                .py(px(7.))
                .child(row.icon.render(p.muted, false))
                .child(name)
                .child(
                    div()
                        .truncate()
                        .max_w(px(240.))
                        .text_color(rgb(p.muted))
                        .text_size(px(12.))
                        .child(row.detail),
                )
                .when(row.selected, |d| d.child(Icon::TICK.render(p.text, false)))
                .when(open, |d| d.child(Icon::RIGHT.render(p.muted, false)));
            list = list.child(
                line()
                    .w_full()
                    .flex_none()
                    .rounded(px(13.))
                    .when(row.selected, |d| d.bg(rgb(p.selected)))
                    .when(hot && !row.selected, |d| d.bg(rgb(p.hover)))
                    .hover(move |s| s.bg(rgb(p.hover)))
                    .child(main)
                    .when_some(project, |d, n| {
                        d.child(
                            click(("edit-project", n), Action::Edit(n), cx)
                                .size(px(28.))
                                .justify_center()
                                .mr(px(5.))
                                .child(Icon::MORE.render(p.muted, false)),
                        )
                    }),
            );
        }
        p.card().flex_none().p(px(8.)).child(list)
    }
    fn agent_notice(&self) -> Option<(String, Action)> {
        let a = &self.agents;
        let accounts = Action::Open(Menu::Accounts);
        if a.store_error {
            return Some((
                self.tr(
                    "Cannot read or save agents.json",
                    "No se puede leer o guardar agents.json",
                )
                .into(),
                Action::None,
            ));
        }
        if let Some(err) = a.error.as_ref().or(a.rpc.error.as_ref()) {
            return Some((err.clone(), accounts));
        }
        if a.menu().is_some() {
            return None;
        }
        if let Some(percent) = a.installing {
            return Some((self.download_status(percent), Action::None));
        }
        let title = match a.rpc.status {
            Status::Offline => {
                return Some((
                    self.tr(
                        "Choose a provider to start chatting",
                        "Elige un proveedor para empezar a conversar",
                    )
                    .into(),
                    Action::Open(Menu::Provider),
                ));
            }
            Status::SignedOut => {
                return Some((
                    self.tr("Sign in with ChatGPT", "Iniciar sesión con ChatGPT")
                        .into(),
                    Action::Connect,
                ));
            }
            Status::Connecting => self.tr("Connecting to Codex…", "Conectando con Codex…"),
            Status::WaitingForLogin => self.tr(
                "Complete sign-in in your browser",
                "Completa el inicio de sesión en el navegador",
            ),
            Status::Ready if a.question().is_some() => {
                return Some((
                    self.tr("Reply to Codex", "Responder a Codex").into(),
                    Action::Question(a.book.active),
                ));
            }
            Status::Ready if a.rpc.models.is_empty() => self.tr(
                "No models available yet. Open provider settings",
                "Aún no hay modelos disponibles. Abrir configuración de proveedores",
            ),
            Status::Ready => return None,
        };
        Some((title.into(), accounts))
    }
    pub(in crate::platform) fn agent_view(&mut self, window: &Window, cx: &Context<Self>) -> Div {
        let p = Colors::new(self.dark);
        let height = window.viewport_size().height.as_f32();
        let b = &self.agents.book;
        let reading = self
            .agents
            .reading
            .entry((b.active, b.chat().selected))
            .or_default()
            .clone();
        let a = &self.agents;
        let c = a.book.chat();
        let message = c.current();
        let has_message = message.is_some();
        let mut content = div()
            .w_full()
            .max_w(px(724.))
            .max_h_full()
            .flex()
            .flex_col()
            .gap(px(4.));
        if let Some(m) = message {
            let idx = a.book.active.wrapping_mul(100003) + c.selected;
            let question = div()
                .flex_none()
                .max_w(relative(0.87))
                .self_end()
                .bg(rgb(p.panel))
                .rounded(px(21.))
                .px(px(15.))
                .py(px(9.))
                .child(m.question.clone())
                .with_animation(
                    ("question", idx),
                    Animation::new(Duration::from_millis(260)),
                    |d, t| d.opacity(t),
                );
            let waiting = c.running && c.selected + 1 == c.messages.len() && m.answer.is_empty();
            let mut answer = m.answer.clone();
            if waiting {
                answer = self.tr("Thinking…", "Pensando…").into()
            } else if m.interrupted && (c.selected + 1 != c.messages.len() || !c.running) {
                if !answer.is_empty() {
                    answer.push('\n')
                }
                answer.push_str(self.tr("Response interrupted", "Respuesta interrumpida"));
            }
            let response = div()
                .flex()
                .gap(px(10.))
                .flex_none()
                .max_w(relative(0.87))
                .text_color(rgb(0xffffff))
                .child(div().pt(px(4.)).child(Icon::CODEX.render(0xdfc9ff, false)))
                .child(div().min_w_0().flex_1().child(answer))
                .with_animation(
                    (if waiting { "waiting" } else { "answer" }, idx),
                    Animation::new(Duration::from_millis(260)),
                    |d, t| d.opacity(t),
                );
            content = content.child(
                div()
                    .id("conversation")
                    .min_h_0()
                    .max_h(px((height * 0.54).min(560.)))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&reading)
                    .flex()
                    .flex_col()
                    .text_size(px(15.))
                    .line_height(px(23.))
                    .px(px(12.))
                    .pt(px(36.))
                    .pb(px(18.))
                    .gap(px(20.))
                    .child(question)
                    .child(response),
            );
        }
        if let Some((msg, action)) = self.agent_notice() {
            content = content.child(
                click("agent-notice", action, cx)
                    .w_full()
                    .flex_none()
                    .p(px(12.))
                    .rounded(px(18.))
                    .bg(rgb(p.panel))
                    .gap(px(8.))
                    .child(Icon::CODEX.render(p.text, false))
                    .child(div().truncate().child(msg)),
            );
        }
        content = if let Some(menu) = a.menu() {
            content.child(self.agent_menu(p, menu, height, cx))
        } else {
            content.child(self.agent_navigation(p, cx))
        };
        content = content.child(self.agent_composer(p, window, cx));
        let group = div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .max_h_full()
            .px(px(8.))
            .pb(px(8.))
            .when(has_message, |d| {
                d.pt(px(48.)).child(
                    img(backdrop())
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Fill)
                        .with_animation(
                            "chat-fade",
                            Animation::new(Duration::from_millis(360)),
                            |d, t| d.opacity(t),
                        ),
                )
            })
            .when(!has_message, |d| d.max_w(px(740.)))
            .child(content);
        let panel = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .font_family("Geist")
            .text_size(px(14.))
            .text_color(rgb(p.text))
            .track_focus(&self.focus)
            .child(group)
            .on_children_prepainted(move |cards, window, cx| {
                if let Some(panel) = panel.upgrade() {
                    panel
                        .read(cx)
                        .native
                        .clip_to_cards(cards, window.scale_factor())
                }
            })
    }
}
