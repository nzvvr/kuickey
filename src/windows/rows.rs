//! Build the row labels, icons and metadata shared by the results card and footer.
use super::{Mode, Panel, hairline::Icon, interaction::Setting};
use gpui::RenderImage;
use shortcnt::{
    search::{Action, Target},
    settings::{Language, Theme, fingerprint},
};
use std::sync::Arc;

pub(super) enum RowKind {
    Standard,
    Calculation,
    Shortcut,
    QuickSelect,
    Submenu,
}

pub(super) struct Row {
    pub(super) kind: RowKind,
    pub(super) icon: Icon,
    pub(super) favorite: bool,
    pub(super) pinned: bool,
    pub(super) label: String,
    pub(super) description: String,
    pub(super) trailing: String,
    pub(super) image: Option<Arc<RenderImage>>,
}

impl Panel {
    fn setting_row(&self, item: Setting) -> Row {
        use super::updates::State;
        let kind = match item {
            Setting::Hotkey | Setting::AgentsHotkey => RowKind::Shortcut,
            Setting::QuickSelect => RowKind::QuickSelect,
            Setting::Providers | Setting::OpenAgents | Setting::Setup(_) => RowKind::Submenu,
            _ => RowKind::Standard,
        };
        let system = self.tr("System", "Sistema");
        let yes = self.tr("On", "Sí");
        let no = self.tr("Off", "No");
        let (icon, label, detail) = match item {
            Setting::Setup(action) => self.setup_label(action),
            Setting::Hotkey => (
                Icon::KEYBOARD,
                self.tr("Launcher shortcut", "Atajo del buscador").into(),
                self.config.hotkey.as_str(),
            ),
            Setting::AgentsHotkey => (
                Icon::KEYBOARD,
                self.tr("Agents shortcut", "Atajo de agentes").into(),
                self.config.agents_hotkey.as_str(),
            ),
            Setting::Update => {
                let (label, detail) = match &self.update {
                    State::Idle => (
                        self.tr("Check for updates", "Buscar actualizaciones"),
                        concat!("v", env!("CARGO_PKG_VERSION")),
                    ),
                    State::Checking => (
                        self.tr("Checking for updates…", "Buscando actualizaciones…"),
                        "",
                    ),
                    State::Downloading => (
                        self.tr("Downloading update…", "Descargando actualización…"),
                        "",
                    ),
                    State::Current => (
                        self.tr("Check for updates", "Buscar actualizaciones"),
                        self.tr("Up to date", "Al día"),
                    ),
                    State::Failed => (
                        self.tr("Retry update", "Reintentar actualización"),
                        self.tr("See update.log", "Ver update.log"),
                    ),
                    State::Ready(package) => (
                        self.tr("Update and restart", "Actualizar y reiniciar"),
                        package.version.as_str(),
                    ),
                };
                (Icon::ARROW_DOWN, label.into(), detail)
            }
            Setting::OnExit => (
                Icon::STARTUP,
                self.tr("Update on exit", "Actualizar al salir").into(),
                if matches!(&self.update,State::Ready(p) if p.on_exit) {
                    yes
                } else {
                    no
                },
            ),
            Setting::Providers => (
                Icon::CODEX,
                self.tr("Agent providers", "Proveedores de Agentes").into(),
                self.provider_status(),
            ),
            Setting::OpenAgents => (
                Icon::CHAT,
                self.tr("Open Agents", "Abrir Agentes").into(),
                self.tr("Chat and projects", "Chat y proyectos"),
            ),
            Setting::QuickSelect => (
                Icon::KEYBOARD,
                self.tr("Quick selection", "Selección rápida").into(),
                if self.config.quick_select { yes } else { no },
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
            kind,
            icon,
            favorite: false,
            pinned: false,
            label,
            description: String::new(),
            trailing: detail.to_string(),
            image: None,
        }
    }

    pub(super) fn action_name(&self, action: Action) -> (Icon, &'static str) {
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

    pub(super) fn rows(&self) -> Vec<Row> {
        match self.mode {
            Mode::Agents | Mode::Providers => vec![],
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
                        kind: RowKind::Standard,
                        icon,
                        favorite: false,
                        pinned: false,
                        label: label.into(),
                        description: String::new(),
                        trailing: String::new(),
                        image: None,
                    }
                })
                .collect(),
            Mode::Search => {
                let pinned = self.prefs.pins.get(&fingerprint(&self.query));
                self.hits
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
                        let image = self
                            .icons
                            .iter()
                            .find(|(key, _)| *key == hit.target)
                            .and_then(|(_, image)| image.clone());
                        Row {
                            kind: if matches!(hit.target, Target::Calculation(_)) {
                                RowKind::Calculation
                            } else {
                                RowKind::Standard
                            },
                            icon,
                            favorite: self.prefs.favorites.contains(&id),
                            pinned: pinned == Some(&id),
                            label: hit.title.clone(),
                            description,
                            trailing: kind.into(),
                            image,
                        }
                    })
                    .collect()
            }
        }
    }
}
