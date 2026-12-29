//! First-run pages share the settings list, shortcut capture and account menu.
//! Save each transition before showing the next page so closing the launcher
//! or switching to the browser during sign-in doesn't discard the setup.
use super::{
    Mode, Panel,
    hairline::Icon,
    interaction::Setting,
    ui::{self, Colors, line},
};
use gpui::{prelude::*, *};
use gpui_base::input::{Input, InputState};
use shortcnt::settings::{Settings, SetupStep};
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) enum SetupAction {
    Restart,
    SaveName,
    UseAgents,
    LocalOnly,
    Finish,
}

impl Panel {
    pub(super) fn setup_options(&self, step: SetupStep) -> Vec<Setting> {
        use Setting::Setup;
        use SetupAction::*;
        match step {
            SetupStep::Welcome => vec![Setup(SaveName)],
            SetupStep::Agents => vec![Setup(UseAgents), Setup(LocalOnly)],
            SetupStep::Provider => vec![], // Handled by the account menu.
            SetupStep::Shortcuts => {
                let mut rows = vec![Setting::Hotkey];
                if self.config.agents_enabled {
                    rows.push(Setting::AgentsHotkey);
                }
                rows.extend([Setting::Startup, Setup(Finish)]);
                rows
            }
        }
    }

    pub(super) fn setup_label(&self, action: SetupAction) -> (Icon, String, &str) {
        use SetupAction::*;
        let (icon, title, detail) = match action {
            Restart => (
                Icon::SETTINGS,
                self.tr("Initial setup", "Configuración inicial"),
                self.tr("Name, agents and shortcuts", "Nombre, agentes y atajos"),
            ),
            SaveName => (Icon::ARROW_RIGHT, self.tr("Continue", "Continuar"), ""),
            UseAgents => (
                Icon::CHAT,
                self.tr("Use agents", "Usar Agentes"),
                self.tr("Set up providers", "Configurar proveedores"),
            ),
            LocalOnly => (
                Icon::SEARCH,
                self.tr("Launcher only", "Solo buscador"),
                self.tr("Local use without AI", "Uso local sin IA"),
            ),
            Finish => (
                Icon::TICK,
                self.tr("Finish and open launcher", "Finalizar y abrir el buscador"),
                "",
            ),
        };
        (icon, title.into(), detail)
    }

    pub(super) fn enter_setup(
        &mut self,
        step: SetupStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if step == SetupStep::Provider {
            self.configure_providers(window, cx);
            return;
        }
        self.switch(Mode::Settings, window, cx);
        if step == SetupStep::Welcome {
            let placeholder = self.tr("Your name (optional)", "Tu nombre (opcional)");
            let input = self.setup_name.get_or_insert_with(|| {
                cx.new(|cx| {
                    let mut field = InputState::new(window, cx);
                    field.set_value(self.config.display_name.clone(), window, cx);
                    field.set_placeholder(placeholder, window, cx);
                    field
                })
            });
            input.update(cx, |field, cx| field.focus(window, cx));
        }
    }

    fn save_step(
        &mut self,
        mut next: Settings,
        step: SetupStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        next.setup_step = Some(step);
        if self.apply(next, window, cx) {
            self.enter_setup(step, window, cx);
        }
    }

    pub(super) fn setup_action(
        &mut self,
        action: SetupAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use SetupAction::*;
        let mut next = self.config.clone();
        let step = match action {
            Restart => SetupStep::Welcome,
            SaveName => {
                let Some(name) = self.setup_name.as_ref() else {
                    return;
                };
                if !next.set_display_name(&name.read(cx).value()) {
                    self.note(
                        "Use a single line of up to 48 characters",
                        "Usa una sola línea de hasta 48 caracteres",
                    );
                    cx.notify();
                    return;
                }
                SetupStep::Agents
            }
            UseAgents => {
                next.agents_enabled = true;
                SetupStep::Provider
            }
            LocalOnly => {
                if self.agents.busy_for_update() {
                    self.note(
                        "Finish the pending agent activity first",
                        "Termina la actividad pendiente de Agentes",
                    );
                    cx.notify();
                    return;
                }
                next.agents_enabled = false;
                SetupStep::Shortcuts
            }
            Finish => {
                next.setup_step = None;
                if self.apply(next, window, cx) {
                    self.setup_name = None;
                    // Follow the real launcher route, even with no key assigned.
                    self.show(false, Instant::now(), window, cx);
                }
                return;
            }
        };
        self.save_step(next, step, window, cx);
        if matches!(action, LocalOnly) && !self.config.agents_enabled {
            self.agents.disconnect();
        }
    }

    pub(super) fn finish_provider_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_step(self.config.clone(), SetupStep::Shortcuts, window, cx);
    }

    pub(super) fn setup_back(
        &mut self,
        step: SetupStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = match step {
            SetupStep::Welcome => return self.hide(window, cx),
            SetupStep::Agents => SetupStep::Welcome,
            SetupStep::Provider | SetupStep::Shortcuts => SetupStep::Agents,
        };
        self.save_step(self.config.clone(), previous, window, cx);
    }

    pub(super) fn setup_card(&self, step: SetupStep, p: Colors, cx: &Context<Self>) -> Div {
        let (number, title, hint) = match step {
            SetupStep::Welcome => (1, self.tr("Welcome to Shortcnt", "Te damos la bienvenida a Shortcnt"),
                self.tr("What should we call you? Your name stays on this device.", "¿Cómo te llamamos? Tu nombre se guarda solo en este equipo.")),
            SetupStep::Agents => (2, self.tr("Would you like to use agents?", "¿Quieres usar Agentes?"),
                self.tr("You can change this later in Settings.", "Puedes cambiar esta decisión más adelante en Configuración.")),
            SetupStep::Provider => (2, self.tr("Set up your providers", "Configura tus proveedores"),
                self.tr("Shortcnt looks for Codex and Claude Code. Only install what you choose.", "Shortcnt busca Codex y Claude Code en tu equipo. Solo instalas lo que elijas.")),
            SetupStep::Shortcuts => (3, self.tr("Choose your shortcuts", "Elige tus atajos"),
                self.tr("Select a shortcut and press Ctrl or Alt with a key. You can also use the tray.", "Elige un atajo y pulsa Ctrl o Alt con otra tecla. También puedes usar la bandeja.")),
        };
        let name = &self.config.display_name;
        let title = if step == SetupStep::Agents && !name.is_empty() {
            if self.es {
                format!("Hola, {name}. ¿Quieres usar Agentes?")
            } else {
                format!("Hi, {name}. Would you like to use agents?")
            }
        } else {
            title.to_owned()
        };
        let mark = if self.dark {
            include_bytes!("../../assets/brand/shortcnt-keycap-mono-dark.svg").as_slice()
        } else {
            include_bytes!("../../assets/brand/shortcnt-keycap-mono-light.svg").as_slice()
        };
        let header = div()
            .flex_none()
            .h(px(92.))
            .px(px(10.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(4.))
            .child(
                line()
                    .h(px(28.))
                    .when(
                        matches!(step, SetupStep::Welcome | SetupStep::Provider),
                        |d| d.child(svg().data(mark).size(px(20.)).text_color(rgb(p.text))),
                    )
                    .when(
                        matches!(step, SetupStep::Agents | SetupStep::Shortcuts),
                        |d| {
                            d.child(
                                ui::button("setup-back")
                                    .child(Icon::BACK.render(p.muted, false))
                                    .on_click(
                                        cx.listener(|panel, _, window, cx| panel.back(window, cx)),
                                    ),
                            )
                        },
                    )
                    .child(
                        p.detail()
                            .child(self.tr("Initial setup", "Configuración inicial")),
                    )
                    .child(div().flex_1())
                    .child(p.detail().child(format!("{number} / 3")))
                    .children((1..=3).map(|n| {
                        div()
                            .w(px(18.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(rgb(if n <= number { p.text } else { p.hover }))
                    })),
            )
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .child(p.detail().child(div().truncate().child(hint)));
        p.menu()
            .child(header)
            .when(step == SetupStep::Welcome, |d| {
                d.when_some(self.setup_name.as_ref(), |d, name| {
                    d.child(
                        p.input(true)
                            .h(px(44.))
                            .mb(px(8.))
                            .items_center()
                            .px(px(12.))
                            .child(div().flex_1().min_w_0().child(Input::new(name))),
                    )
                })
            })
            .when_some(self.status.as_ref(), |d, message| {
                d.child(p.detail().px(px(10.)).pb(px(8.)).child(message.clone()))
            })
    }
}
