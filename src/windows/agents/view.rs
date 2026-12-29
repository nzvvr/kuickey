use super::{
    Panel, Provider, State, Status, claude,
    menu::{Action, Menu, provider_icon},
};
use crate::platform::{
    Mode,
    hairline::Icon,
    placement,
    ui::{self, Colors, MONO, hint, line},
};
use gpui::{prelude::*, *};
use gpui_base::input::{Input, Textarea};
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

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
fn click(target: Stateful<Div>, action: Action, cx: &Context<Panel>) -> Stateful<Div> {
    target
        .cursor_pointer()
        .on_click(cx.listener(move |panel, _, window, cx| {
            if panel.visible
                && matches!(panel.mode, Mode::Agents | Mode::Providers)
                && !panel.choosing
            {
                panel.agent_action(action.clone(), window, cx)
            }
        }))
}
fn button(id: &'static str, action: Action, cx: &Context<Panel>) -> Stateful<Div> {
    click(ui::button(id), action, cx)
}

impl Panel {
    fn agent_composer(&self, p: Colors, window: &Window, cx: &Context<Self>) -> Div {
        let a = &self.agents;
        let c = a.book.chat();
        let model = a.model();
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
                Some(
                    Menu::Commands
                        | Menu::Slash
                        | Menu::Projects
                        | Menu::Form
                        | Menu::Question
                        | Menu::Transfer(_, _)
                        | Menu::ReviewContext
                        | Menu::Models(_)
                        | Menu::Provider
                        | Menu::Accounts
                )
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
        let toolbar =
            line()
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
                        .child(provider_icon(c.provider).render(p.text, false))
                        .child(
                            div()
                                .max_w(px(175.))
                                .truncate()
                                .text_color(rgb(p.text))
                                .child(model.map_or_else(
                                    || c.provider.name().to_owned(),
                                    |m| m.name.clone(),
                                )),
                        )
                        .when_some(effort, |d, e| d.child(self.effort_label(e)))
                        .when(model.is_some_and(|m| m.fast), |d| {
                            d.child(Icon::BOLT.render(p.text, c.fast))
                        }),
                )
                .child(send);
        p.input(focused)
            .flex_col()
            .gap(px(8.))
            .pt(px(13.))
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
                    .child(
                        if project.is_some() {
                            Icon::FOLDER
                        } else {
                            Icon::CHAT
                        }
                        .render(p.text, false),
                    )
                    .child(div().max_w(px(162.)).truncate().child(project.map_or_else(
                        || self.tr("No project", "Sin proyecto").to_owned(),
                        |v| v.name.clone(),
                    )))
                    .when_some(project, |d, pr| {
                        d.child(p.badge().child(if pr.propose {
                            self.tr("Suggest changes", "Proponer cambios")
                        } else {
                            self.tr("Read only", "Solo lectura")
                        }))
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
                .child(div().font_family(MONO).text_size(px(11.)).child(format!(
                    "{}/{}",
                    pos + 1,
                    count
                )))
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
        let mut list = ui::list(("agent-menu", self.rows_revision), &a.scroll)
            .max_h(px((height * 0.64 - 140.).clamp(110., 360.)));
        let back = click(ui::option_body("agent-back", false), Action::Back, cx)
            .font_weight(FontWeight::MEDIUM)
            .child(Icon::BACK.render(p.muted, false))
            .child(self.agent_heading(menu))
            .when(a.cursor == 0, |d| {
                d.child(div().flex_1())
                    .child(self.tr("Back", "Volver"))
                    .child(hint("Enter", p))
            });
        list = list.child(p.option(a.cursor == 0, false).child(back));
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
        if menu == Menu::ReviewContext
            && let Some(text) = &a.book.chat().handoff
        {
            list = list.child(
                div()
                    .id("context-preview")
                    .flex_none()
                    .max_h(px(132.))
                    .overflow_y_scroll()
                    .p(px(10.))
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(rgb(p.muted))
                    .child(text.clone()),
            );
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
            let open = matches!(row.action, Action::Open(_));
            let detail = if project.is_some() {
                p.badge()
            } else {
                p.detail()
            };
            let main = click(
                ui::option_body(("agent-item", i), !row.sub.is_empty()),
                row.action,
                cx,
            )
            .child(row.icon.render(p.muted, false))
            .child(p.label(row.title, row.sub, row.selected, self.agent_digit(i)))
            .child(detail.child(div().truncate().max_w(px(240.)).child(row.detail)))
            .when(row.selected, |d| d.child(Icon::TICK.render(p.text, false)))
            .when(open, |d| d.child(Icon::RIGHT.render(p.muted, false)));
            list = list.child(p.option(hot, row.selected).child(main).when_some(
                project,
                |d, n| {
                    d.child(
                        click(ui::button(("edit-project", n)), Action::Edit(n), cx)
                            .size(px(28.))
                            .justify_center()
                            .mr(px(5.))
                            .child(Icon::MORE.render(p.muted, false)),
                    )
                },
            ));
        }
        if self.mode == Mode::Providers
            && let Some(step) = self.config.setup_step
        {
            return self.setup_card(step, p, cx).child(list);
        }
        p.menu().flex_none().child(list)
    }
    pub(in crate::platform) fn provider_menu(
        &self,
        p: Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let a = &self.agents;
        let error = a.error.as_ref().or(a.rpc.error.as_ref());
        self.agent_menu(
            p,
            Menu::Accounts,
            window.viewport_size().height.as_f32(),
            cx,
        )
        .when_some(error, |d, e| {
            d.child(p.detail().p(px(10.)).child(e.clone()))
        })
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
        let chat = a.book.chat();
        let rpc_error = if chat.provider == Provider::Codex {
            a.rpc.error.as_ref()
        } else {
            None
        };
        if let Some(err) = a.error.as_ref().or(rpc_error) {
            return Some((err.clone(), accounts));
        }
        if a.menu().is_some() {
            return None;
        }
        if chat.handoff.is_some() && !chat.running {
            return Some((
                self.tr(
                    "Review context for the next message",
                    "Revisar contexto del próximo mensaje",
                )
                .into(),
                Action::Open(Menu::ReviewContext),
            ));
        }
        if chat.provider == Provider::Claude {
            let label = match a.clients.claude {
                State::Ready => return None,
                State::Unknown | State::Checking => {
                    self.tr("Checking Claude Code…", "Comprobando Claude Code…")
                }
                State::Installing(percent) => {
                    return Some((self.download_status(percent), accounts));
                }
                State::SigningIn => self.tr(
                    "Complete sign-in in the browser",
                    "Completa el inicio de sesión en el navegador",
                ),
                State::SignedOut => {
                    self.tr("Sign in to Claude Code", "Iniciar sesión en Claude Code")
                }
                _ => self.tr("Set up Claude Code", "Configurar Claude Code"),
            };
            return Some((label.into(), accounts));
        }
        if let super::State::Installing(percent) = a.clients.codex {
            return Some((self.download_status(percent), accounts));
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
            .max_w(px(placement::WIDTH as f32))
            .max_h_full()
            .flex()
            .flex_col()
            .gap(px(placement::GAP as f32));
        if let Some(m) = message {
            let idx = a.book.active.wrapping_mul(100003) + c.selected;
            let question = div()
                .flex_none()
                .max_w(relative(0.87))
                .self_end()
                .bg(rgb(p.panel))
                .rounded(px(placement::RADIUS))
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
                use claude::Failure::*;
                answer.push_str(match m.failure {
                    Some(Auth)=>self.tr("Sign in to Claude Code to continue","Inicia sesión en Claude Code para continuar"),
                    Some(Limit)=>self.tr("Check your Claude usage limits","Revisa los límites de uso de Claude"),
                    Some(Session)=>self.tr("Could not resume this Claude session","No se pudo retomar esta sesión de Claude"),
                    Some(Start|Response)=>self.tr("Claude Code could not respond. Check your client version, account and model.","Claude Code no pudo responder. Revisa la versión del cliente, la cuenta y el modelo."),
                    _=>self.tr("Response interrupted", "Respuesta interrumpida"),
                });
            }
            let response = div()
                .flex()
                .gap(px(10.))
                .flex_none()
                .max_w(relative(0.87))
                .text_color(rgb(0xffffff))
                .child(
                    div()
                        .pt(px(4.))
                        .child(provider_icon(c.provider).render(0xdfc9ff, false)),
                )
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
                click(line().id("agent-notice"), action, cx)
                    .w_full()
                    .flex_none()
                    .p(px(12.))
                    .rounded(px(placement::RADIUS))
                    .bg(rgb(p.panel))
                    .gap(px(8.))
                    .child(provider_icon(c.provider).render(p.text, false))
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
            .when(!has_message, |d| {
                d.max_w(px((placement::WIDTH + 16) as f32))
            })
            .child(content);
        let panel = cx.weak_entity();
        p.root()
            .items_center()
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
