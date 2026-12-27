use super::hairline::{Icon, favorite_badge};
use super::*;

fn logo(dark: bool) -> Arc<Image> {
    use std::sync::LazyLock;
    static DARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../assets/brand/shortcnt-dark.svg").to_vec(),
        ))
    });
    static LIGHT: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../assets/brand/shortcnt-light.svg").to_vec(),
        ))
    });
    if dark { DARK.clone() } else { LIGHT.clone() }
}

#[derive(Clone)]
enum Setting {
    Hotkey,
    Theme,
    Language,
    Startup,
    Clear,
    Add,
    Folder(PathBuf),
}

impl Panel {
    fn options(&self) -> Vec<Setting> {
        let mut rows = vec![
            Setting::Hotkey,
            Setting::Theme,
            Setting::Language,
            Setting::Startup,
            Setting::Clear,
            Setting::Add,
        ];
        rows.extend(
            self.suggestions
                .iter()
                .chain(
                    self.config
                        .folders
                        .iter()
                        .filter(|p| !self.suggestions.contains(p)),
                )
                .cloned()
                .map(Setting::Folder),
        );
        rows
    }

    fn apply(&mut self, next: Settings, window: &mut Window, cx: &mut Context<Self>) {
        let key_changed = next.hotkey != self.config.hotkey;
        if key_changed && !self.native.register(&next.hotkey) {
            self.hotkey_error();
            cx.notify();
            return;
        }
        let startup = next.start_at_login != self.config.start_at_login;
        if startup && shell::set_startup(next.start_at_login).is_err() {
            self.write_error();
            cx.notify();
            return;
        }
        if settings::save(&self.dir.join("config.toml"), &next).is_err() {
            if key_changed {
                self.native.register(&self.config.hotkey);
            }
            if startup {
                let _ = shell::set_startup(self.config.start_at_login);
            }
            self.write_error();
            cx.notify();
            return;
        }
        if self.config.folders != next.folders {
            self.worker.folders(next.folders.clone());
        }
        self.config = next;
        self.cursor = self.cursor.min(self.options().len() - 1);
        self.status = None;
        self.appearance(window, cx);
    }

    fn setting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.config.clone();
        let Some(option) = self.options().get(self.cursor).cloned() else {
            return;
        };
        match option {
            Setting::Hotkey => {
                self.mode = Mode::Capture;
                self.status = None;
                cx.notify();
                return;
            }
            Setting::Theme => {
                next.theme = match next.theme {
                    Theme::System => Theme::Dark,
                    Theme::Dark => Theme::Light,
                    Theme::Light => Theme::System,
                }
            }
            Setting::Language => {
                next.language = match next.language {
                    Language::System => Language::Es,
                    Language::Es => Language::En,
                    Language::En => Language::System,
                }
            }
            Setting::Startup => next.start_at_login = !next.start_at_login,
            Setting::Clear => {
                Arc::make_mut(&mut self.prefs).clear_learning();
                self.note(
                    "Learned preferences cleared",
                    "Preferencias aprendidas eliminadas",
                );
                self.save_preferences();
                cx.notify();
                return;
            }
            Setting::Folder(path) => {
                if next.folders.contains(&path) {
                    next.folders.retain(|p| p != &path);
                } else {
                    next.folders.push(path);
                }
            }
            Setting::Add => {
                self.choosing = true;
                let prompt = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: true,
                    prompt: None,
                });
                cx.spawn_in(window, async move |weak, cx| {
                    let result = prompt.await;
                    let _ = weak.update_in(cx, |panel, window, cx| {
                        panel.choosing = false;
                        if let Ok(Ok(Some(paths))) = result {
                            for path in paths {
                                if !next.folders.contains(&path) {
                                    next.folders.push(path);
                                }
                            }
                            panel.apply(next, window, cx);
                        }
                        panel.focus.focus(window, cx);
                    });
                })
                .detach();
                return;
            }
        }
        self.apply(next, window, cx);
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = None;
        match self.mode {
            Mode::Search => self.hide(window, cx),
            Mode::Capture => self.switch(Mode::Settings, window, cx),
            Mode::Actions | Mode::Settings => self.switch(Mode::Search, window, cx),
        }
    }
    pub(super) fn key(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let ctrl = mods.control;
        if key == "escape" {
            self.back(window, cx);
        } else if self.mode == Mode::Capture {
            let Some(key) = shortcut(key, mods) else {
                self.hotkey_error();
                cx.notify();
                return;
            };
            self.mode = Mode::Settings;
            self.apply(
                Settings {
                    hotkey: key,
                    ..self.config.clone()
                },
                window,
                cx,
            );
        } else if ctrl && key == "," {
            self.switch(Mode::Settings, window, cx);
        } else if ctrl && key == "k" && !self.hits.is_empty() && self.mode == Mode::Search {
            self.switch(Mode::Actions, window, cx);
        } else if matches!(key, "up" | "down" | "tab") {
            let len = match self.mode {
                Mode::Search => self.hits.len(),
                Mode::Actions => self.actions().len(),
                _ => self.options().len(),
            };
            if len != 0 {
                let cursor = if self.mode == Mode::Search {
                    &mut self.selected
                } else {
                    &mut self.cursor
                };
                if key == "up" || (key == "tab" && mods.shift) {
                    *cursor = (*cursor + len - 1) % len;
                } else {
                    *cursor = (*cursor + 1) % len;
                }
                self.scroll.scroll_to_item(*cursor);
                if self.mode == Mode::Search {
                    self.load_icons();
                }
                cx.notify();
            }
        } else if key == "enter" {
            if self.mode == Mode::Settings {
                self.setting(window, cx)
            } else {
                self.execute(window, cx)
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }
}

fn shortcut(key: &str, m: Modifiers) -> Option<String> {
    let mut text = String::new();
    if m.control {
        text.push_str("Ctrl+");
    }
    if m.alt {
        text.push_str("Alt+");
    }
    if m.shift {
        text.push_str("Shift+");
    }
    if key == "space" || key == " " {
        text.push_str("Space");
    } else {
        text.push_str(&key.to_ascii_uppercase());
    }
    settings::Hotkey::parse(&text).map(|_| text)
}

#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    edge: u32,
    text: u32,
    muted: u32,
    accent: u32,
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
                selected: 0xe0f3ed,
                hover: 0xf0f2f6,
                tile: 0xe7ebf0,
            }
        }
    }
}

fn badge(label: &'static str, p: Palette) -> Div {
    div()
        .flex_none()
        .rounded(px(4.))
        .bg(rgb(p.tile))
        .px(px(6.))
        .py(px(2.))
        .text_size(px(11.))
        .text_color(rgb(p.muted))
        .child(label)
}

struct Row {
    icon: Icon,
    favorite: bool,
    label: String,
    description: String,
    trailing: String,
    image: Option<Arc<RenderImage>>,
}

impl Panel {
    fn setting_row(&self, item: Setting) -> Row {
        let system = self.tr("System", "Sistema");
        let yes = self.tr("On", "Sí");
        let no = self.tr("Off", "No");
        let (icon, label, detail) = match item {
            Setting::Hotkey => (
                Icon::KEYBOARD,
                self.tr("Global shortcut", "Atajo global").into(),
                if self.mode == Mode::Capture {
                    self.tr("Press Ctrl or Alt + key…", "Pulsa Ctrl o Alt + tecla…")
                } else {
                    &self.config.hotkey
                },
            ),
            Setting::Theme => (
                Icon::APPEARANCE,
                self.tr("Appearance", "Apariencia").into(),
                match self.config.theme {
                    Theme::System => system,
                    Theme::Dark => self.tr("Dark", "Oscuro"),
                    Theme::Light => self.tr("Light", "Claro"),
                },
            ),
            Setting::Language => (
                Icon::LANGUAGE,
                self.tr("Language", "Idioma").into(),
                match self.config.language {
                    Language::System => system,
                    Language::En => "English",
                    Language::Es => "Español",
                },
            ),
            Setting::Startup => (
                Icon::STARTUP,
                self.tr("Start with Windows", "Iniciar con Windows").into(),
                if self.config.start_at_login { yes } else { no },
            ),
            Setting::Clear => (
                Icon::TRASH,
                self.tr(
                    "Clear learned preferences",
                    "Borrar preferencias aprendidas",
                )
                .into(),
                self.tr(
                    "Keep favorites and pins",
                    "Conservar favoritos y fijaciones",
                ),
            ),
            Setting::Add => (
                Icon::ADD_FOLDER,
                self.tr("Add search folders", "Añadir carpetas de búsqueda")
                    .into(),
                self.tr("Choose…", "Elegir…"),
            ),
            Setting::Folder(path) => (
                Icon::FOLDER,
                path.display().to_string(),
                if self.config.folders.contains(&path) {
                    yes
                } else {
                    no
                },
            ),
        };
        Row {
            icon,
            favorite: false,
            label,
            description: String::new(),
            trailing: detail.to_string(),
            image: None,
        }
    }

    fn action_name(&self, action: Action) -> (Icon, &'static str) {
        let hit = &self.hits[self.selected];
        match action {
            Action::Open => (Icon::OPEN, self.tr("Open", "Abrir")),
            Action::CopyValue => (Icon::COPY, self.tr("Copy result", "Copiar resultado")),
            Action::CopyPath => (Icon::COPY, self.tr("Copy path", "Copiar ruta")),
            Action::Reveal => (
                Icon::FOLDER,
                self.tr("Open file location", "Abrir ubicación"),
            ),
            Action::Elevate => (
                Icon::SHIELD,
                self.tr("Run as administrator", "Ejecutar como administrador"),
            ),
            Action::Favorite => {
                if self.prefs.favorites.contains(&hit.target.id()) {
                    (
                        Icon::STAR,
                        self.tr("Remove from favorites", "Quitar de favoritos"),
                    )
                } else {
                    (
                        Icon::STAR,
                        self.tr("Add to favorites", "Añadir a favoritos"),
                    )
                }
            }
            Action::Pin => {
                if self.prefs.pins.get(&fingerprint(&self.query)) == Some(&hit.target.id()) {
                    (
                        Icon::PIN,
                        self.tr("Unpin for this query", "Desfijar para esta búsqueda"),
                    )
                } else {
                    (
                        Icon::PIN,
                        self.tr("Pin for this query", "Fijar para esta búsqueda"),
                    )
                }
            }
        }
    }

    fn rows(&self) -> Vec<Row> {
        match self.mode {
            Mode::Settings | Mode::Capture => self
                .options()
                .into_iter()
                .map(|item| self.setting_row(item))
                .collect(),
            Mode::Actions => self
                .actions()
                .into_iter()
                .map(|action| {
                    let (icon, label) = self.action_name(action);
                    Row {
                        icon,
                        favorite: false,
                        label: label.into(),
                        description: String::new(),
                        trailing: String::new(),
                        image: None,
                    }
                })
                .collect(),
            Mode::Search => self
                .hits
                .iter()
                .map(|hit| {
                    let (icon, kind) = match hit.target {
                        Target::File(_) => (Icon::FILE, self.tr("File", "Archivo")),
                        Target::Folder(_) => (Icon::FOLDER, self.tr("Folder", "Carpeta")),
                        Target::Calculation(_) => {
                            (Icon::CALCULATOR, self.tr("Calculator", "Calculadora"))
                        }
                        _ => (Icon::APP, self.tr("Application", "Aplicación")),
                    };
                    let description = match &hit.target {
                        Target::Calculation(_) => self.query.clone(),
                        Target::File(path) | Target::Folder(path) => path
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                        _ => String::new(),
                    };
                    let id = hit.target.id();
                    let mut trailing = String::new();
                    if self.prefs.pins.get(&fingerprint(&self.query)) == Some(&id) {
                        trailing.push_str(self.tr("Pinned  ·  ", "Fijado  ·  "));
                    }
                    trailing.push_str(kind);
                    let image = self
                        .icons
                        .iter()
                        .find(|(key, _)| *key == hit.target)
                        .and_then(|(_, image)| image.clone());
                    Row {
                        icon,
                        favorite: self.prefs.favorites.contains(&id),
                        label: hit.title.clone(),
                        description,
                        trailing,
                        image,
                    }
                })
                .collect(),
        }
    }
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
                    .child(Icon::SEARCH.render(p.muted, false))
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
                    .id("settings")
                    .cursor_pointer()
                    .rounded(px(9.))
                    .p(px(8.))
                    .hover(move |s| s.bg(rgb(p.tile)))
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
                div()
                    .id("back")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.back(window, cx)))
                    .child(Icon::BACK.render(p.accent, false)),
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
            Mode::Settings | Mode::Capture => self.tr("Preferences", "Preferencias"),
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
                d.child(format!("{} / {}", index + 1, rows.len()))
            });
        let mut list = div()
            .id("items")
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
                        "Start typing or use Ctrl + , to choose folders.",
                        "Escribe o pulsa Ctrl + , para elegir carpetas.",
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
            let selected = index == i;
            let tint = if selected { p.accent } else { p.muted };
            let graphic = if let Some(image) = row.image {
                img(image).size(px(26.)).into_any_element()
            } else {
                row.icon.render(tint, selected).into_any_element()
            };
            let entry = div()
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
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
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
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .when(row.favorite, |d| d.child(favorite_badge(tint)))
                        .text_color(rgb(tint))
                        .text_size(px(12.))
                        .child(row.trailing),
                )
                .on_click(cx.listener(move |this, _, window, cx| match this.mode {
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
                    Mode::Capture => (),
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, window, cx| {
                        if this.mode == Mode::Search
                            && this.pending.is_none()
                            && i < this.hits.len()
                        {
                            this.selected = i;
                            this.switch(Mode::Actions, window, cx);
                        }
                    }),
                );
            list = list.child(entry);
        }

        let mut footer = div()
            .h(px(placement::FOOTER_HEIGHT as f32))
            .flex_none()
            .mt(px(placement::FOOTER_GAP as f32))
            .border_t_1()
            .border_color(rgb(p.edge))
            .px(px(18.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .child(img(logo(self.dark)).w(px(85.)).h(px(18.)).flex_none());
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
                    .child(badge("Ctrl K", p)),
            );
        } else if search {
            footer = footer
                .child(self.tr("Settings", "Ajustes"))
                .child(badge("Ctrl ,", p));
        } else {
            footer = footer
                .child(self.tr("Back", "Volver"))
                .child(badge("Esc", p));
        }
        if self.mode != Mode::Capture && (!search || !self.hits.is_empty()) {
            let label = if search {
                self.action_name(self.actions()[0]).1
            } else {
                self.tr("Select", "Elegir")
            };
            footer = footer
                .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(rgb(p.edge)))
                .child(label)
                .child(badge("Enter", p));
        }
        surface(p)
            .flex_col()
            .min_h_0()
            .child(section)
            .child(list)
            .child(footer)
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let rows = self.rows();
        let show_card = !rows.is_empty()
            || self.status.is_some()
            || (!self.query.trim().is_empty() && self.pending.is_none());
        let panel = cx.weak_entity();
        div()
            .size_full()
            .text_color(rgb(p.text))
            .font_family("Segoe UI")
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
                    panel
                        .read(cx)
                        .native
                        .clip_to_cards(cards, window.scale_factor());
                }
            })
    }
}
