use super::{Event, papirus, shell};
use crate::launch::Launch;
use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use shortcnt::{catalog::FileCatalog, engine::Engine, search::SearchResult};
use std::{
    cell::Cell,
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub use shortcnt::engine::{Query, Request};
pub enum Index {
    Folders(u64, Vec<PathBuf>),
    Refresh,
    Opened,
    Apps,
    Files,
    Delta(u64, Vec<PathBuf>),
}

pub struct Worker {
    pub ui: async_channel::Sender<Event>,
    pub search: mpsc::Sender<Request>,
    pub index: mpsc::Sender<Index>,
    pub icons: async_channel::Sender<Vec<SearchResult>>,
    generation: Cell<u64>,
}

impl Worker {
    pub fn launch(&self, launch: Launch) -> std::io::Result<()> {
        let ui = self.ui.clone();
        launch.dispatch(shell::execute, move |launch, ok| {
            let _ = ui.try_send(Event::ShellFinished(launch, ok));
        })
    }

    /// Forget revoked paths immediately, even if a scan is still running.
    pub fn folders(&self, roots: Vec<PathBuf>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let _ = self.search.send(Request::Reset(generation));
        let _ = self.index.send(Index::Folders(generation, roots));
    }

    pub fn start(ui: async_channel::Sender<Event>, renderer: gpui::SvgRenderer) -> Self {
        let (search, requests) = mpsc::channel();
        let (index, changes) = mpsc::channel();
        // Only the latest visible range needs icons.
        let (icons, images) = async_channel::bounded::<Vec<SearchResult>>(1);
        let worker = Self {
            ui: ui.clone(),
            search: search.clone(),
            index: index.clone(),
            icons,
            generation: Cell::new(0),
        };
        let results = ui.clone();
        thread::spawn(move || {
            let mut engine = Engine::default();
            while let Ok(first) = requests.recv() {
                let batch = std::iter::once(first).chain(requests.try_iter().take(256));
                if let Some((seq, hits)) = engine.update(batch)
                    && results.try_send(Event::Results(seq, hits)).is_err()
                {
                    break;
                }
            }
        });
        let icon_ui = ui.clone();
        thread::spawn(move || {
            let com = shell::Apartment::init().ok();
            let mut theme = papirus::Theme::new(renderer);
            while let Ok(batch) = images.recv_blocking() {
                for hit in batch {
                    if !images.is_empty() {
                        break;
                    }
                    let icon = theme
                        .icon(&hit)
                        .or_else(|| com.as_ref().and_then(|_| shell::icon(&hit.target)));
                    if icon_ui.try_send(Event::Icon(hit.target, icon)).is_err() {
                        return;
                    }
                }
            }
        });
        thread::spawn(move || {
            let Ok(_com) = shell::Apartment::init() else {
                return;
            };
            let menus = shell::start_menus();
            let menu_tx = index.clone();
            let _menus = watch(&menus, &ui, move |_| {
                let _ = menu_tx.send(Index::Apps);
            });
            let mut folders = vec![];
            let mut generation = 0;
            let mut _watcher = None;
            let mut last_apps = None;
            while let Ok(first) = changes.recv() {
                let (mut refresh_apps, mut refresh_files) = (false, false);
                for event in std::iter::once(first).chain(changes.try_iter().take(256)) {
                    match event {
                        Index::Refresh => {
                            refresh_apps = true;
                            refresh_files = true;
                        }
                        Index::Opened => {
                            refresh_apps |= last_apps
                                .is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(60))
                        }
                        Index::Apps => refresh_apps = true,
                        Index::Files => refresh_files = true,
                        Index::Delta(id, paths) => {
                            let _ = search.send(Request::Changed(id, paths));
                        }
                        Index::Folders(id, paths) => {
                            generation = id;
                            folders = paths;
                            refresh_files = true;
                        }
                    }
                }
                if refresh_apps {
                    let start = Instant::now();
                    let _ = search.send(Request::Apps(shell::applications()));
                    super::record("apps", start.elapsed());
                    last_apps = Some(Instant::now());
                }
                if refresh_files {
                    let start = Instant::now();
                    let rescan = index.clone();
                    // Queue deltas behind the initial scan so events observed
                    // while walking a large directory are replayed afterwards.
                    _watcher = watch(&folders, &ui, move |event| {
                        if let Some(event) = event {
                            let _ = rescan.send(Index::Delta(generation, event.paths));
                        } else {
                            let _ = rescan.send(Index::Files);
                        }
                    });
                    let _ = search.send(Request::Files(generation, FileCatalog::scan(&folders)));
                    super::record("files", start.elapsed());
                }
            }
        });
        worker
    }
}

fn watch(
    paths: &[PathBuf],
    ui: &async_channel::Sender<Event>,
    changed: impl Fn(Option<notify::Event>) + Send + 'static,
) -> Option<notify::RecommendedWatcher> {
    if paths.is_empty() {
        return None;
    }
    let errors = ui.clone();
    let watcher =
        notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
            Err(_) => {
                let _ = errors.try_send(Event::WatchError);
            }
            Ok(e) if e.need_rescan() => changed(None),
            Ok(e)
                if matches!(
                    e.kind,
                    EventKind::Create(_)
                        | EventKind::Remove(_)
                        | EventKind::Modify(ModifyKind::Name(_))
                        | EventKind::Any
                ) =>
            {
                changed(Some(e))
            }
            _ => (),
        });
    let Ok(mut watcher) = watcher else {
        let _ = ui.try_send(Event::WatchError);
        return None;
    };
    for root in paths {
        if watcher.watch(root, RecursiveMode::Recursive).is_err() {
            let _ = ui.try_send(Event::WatchError);
        }
    }
    Some(watcher)
}
