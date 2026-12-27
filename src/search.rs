use crate::{
    calculator,
    catalog::FileCatalog,
    settings::{Preferences, fingerprint},
};
use nucleo_matcher::{
    Matcher, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};
use std::{fmt::Write, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Program(PathBuf),
    Packaged(String),
    File(PathBuf),
    Folder(PathBuf),
    Calculation(String),
}
impl Target {
    pub fn is_app(&self) -> bool {
        matches!(self, Self::Program(_) | Self::Packaged(_))
    }
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Self::Program(p) | Self::File(p) | Self::Folder(p) => Some(p),
            _ => None,
        }
    }
    pub fn id(&self) -> String {
        match self {
            Self::Packaged(s) => fingerprint(&format!("app:{s}")),
            Self::Calculation(_) => String::new(),
            Self::Program(p) | Self::File(p) | Self::Folder(p) => fingerprint(&p.to_string_lossy()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    CopyValue,
    CopyPath,
    Reveal,
    Elevate,
    Favorite,
    Pin,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub title: String,
    pub target: Target,
    pub score: u32,
}
impl SearchResult {
    /// The default action used by Enter and the footer hint.
    pub fn primary_action(&self) -> Action {
        match self.target {
            Target::Calculation(_) => Action::CopyValue,
            _ => Action::Open,
        }
    }

    pub fn actions(&self, query: &str) -> Vec<Action> {
        use Action::*;
        let primary = self.primary_action();
        let mut actions = vec![primary];
        if primary == CopyValue {
            return actions;
        }
        if self.target.is_app() {
            actions.push(Favorite);
        }
        if !query.trim().is_empty() {
            actions.push(Pin);
        }
        if self.target.path().is_some() {
            actions.extend([Reveal, CopyPath]);
        }
        if let Target::Program(path) = &self.target
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("lnk"))
        {
            actions.push(Elevate);
        }
        actions
    }
}

pub trait SearchProvider {
    fn search(&self, search: &mut Search<'_>);
}

#[derive(Default)]
pub struct Applications(pub Vec<(String, Target)>);

impl SearchProvider for Applications {
    fn search(&self, search: &mut Search<'_>) {
        for (name, target) in &self.0 {
            if let Some(base) = search.match_name(name) {
                search.consider(name, base, &target.id(), target.is_app(), || target.clone());
            }
        }
    }
}
impl SearchProvider for FileCatalog {
    fn search(&self, search: &mut Search<'_>) {
        if search.query.is_empty() {
            return;
        }
        let personalized = search.prefs.has_file_scores(&search.query_id);
        let mut id = String::with_capacity(32);
        for (parent, entries) in &self.folders {
            for (file, entry) in entries {
                let name = file.to_string_lossy();
                let Some(base) = search.match_name(&name) else {
                    continue;
                };
                if personalized {
                    id.clear();
                    write!(id, "{:032x}", u128::from_be_bytes(entry.id)).unwrap();
                }
                search.consider(&name, base, &id, false, || {
                    let target = parent.join(file.as_ref());
                    if entry.directory {
                        Target::Folder(target)
                    } else {
                        Target::File(target)
                    }
                });
            }
        }
    }
}
pub struct Calculator;
impl SearchProvider for Calculator {
    fn search(&self, search: &mut Search<'_>) {
        if let Some(value) = calculator::evaluate(search.query) {
            search.push(SearchResult {
                title: value.clone(),
                target: Target::Calculation(value),
                score: u32::MAX - 1,
            });
        }
    }
}

pub struct Search<'a> {
    query: &'a str,
    query_id: String,
    prefs: &'a Preferences,
    pattern: Pattern,
    matcher: &'a mut Matcher,
    scratch: Vec<char>,
    hits: Vec<SearchResult>,
}

const RESULT_LIMIT: usize = 50;

impl<'a> Search<'a> {
    pub fn run(
        query: &'a str,
        prefs: &'a Preferences,
        matcher: &'a mut Matcher,
        providers: &[&dyn SearchProvider],
    ) -> Vec<SearchResult> {
        let query = query.trim();
        if query.len() > 1024 {
            return vec![];
        }
        let mut search = Self {
            query,
            query_id: fingerprint(query),
            prefs,
            pattern: Pattern::new(
                query,
                CaseMatching::Ignore,
                Normalization::Smart,
                AtomKind::Fuzzy,
            ),
            matcher,
            scratch: Vec::new(),
            hits: Vec::new(),
        };
        for provider in providers {
            provider.search(&mut search);
        }
        search.hits
    }

    fn match_name(&mut self, name: &str) -> Option<u32> {
        self.pattern
            .score(Utf32Str::new(name, &mut self.scratch), self.matcher)
    }

    fn consider(
        &mut self,
        name: &str,
        base: u32,
        id: &str,
        app: bool,
        target: impl FnOnce() -> Target,
    ) {
        let frequency = self.prefs.frequency(id);
        let score = if self.query.is_empty() {
            let favorite = self.prefs.favorites.contains(id);
            if !favorite && frequency == 0 {
                return;
            }
            u32::from(favorite) * 1_000_000 + frequency.min(999_999)
        } else if self
            .prefs
            .pins
            .get(&self.query_id)
            .is_some_and(|pin| pin == id)
        {
            u32::MAX
        } else {
            let app_bonus = if app {
                if self.query.chars().count() <= 3 {
                    45
                } else {
                    12
                }
            } else {
                0
            };
            let exact = if name.eq_ignore_ascii_case(self.query) {
                100
            } else {
                0
            };
            base + app_bonus
                + exact
                + frequency.min(25)
                + self.prefs.affinity(id, &self.query_id).min(10) * 60
        };
        if self.hits.len() == RESULT_LIMIT {
            let last = &self.hits[RESULT_LIMIT - 1];
            if score < last.score || (score == last.score && name >= last.title.as_str()) {
                return;
            }
        }
        self.push(SearchResult {
            title: name.into(),
            target: target(),
            score,
        });
    }

    fn push(&mut self, hit: SearchResult) {
        let at = self.hits.partition_point(|h| {
            h.score > hit.score || (h.score == hit.score && h.title <= hit.title)
        });
        if at < RESULT_LIMIT {
            self.hits.insert(at, hit);
            self.hits.truncate(RESULT_LIMIT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn results(query: &str, p: &Preferences) -> Vec<SearchResult> {
        let apps = Applications(
            ["Windows Settings", "WhatsApp", "Visual Studio Code"]
                .map(|s| (s.into(), Target::Packaged(s.into())))
                .into(),
        );
        let mut files = FileCatalog::default();
        files.insert("WhatsApp export.txt".as_ref(), false);
        files.insert("Informe".as_ref(), true);
        Search::run(
            query,
            p,
            &mut Matcher::default(),
            &[&apps, &files, &Calculator],
        )
    }
    #[test]
    fn unified_ranking_and_actions() {
        let prefs = Preferences::default();
        assert_eq!(results("vsc", &prefs)[0].title, "Visual Studio Code");
        assert_eq!(
            results("12*3", &prefs)[0].actions("12*3"),
            vec![Action::CopyValue]
        );
        assert!(matches!(
            results("informe", &prefs)[0].target,
            Target::Folder(_)
        ));
        let hits = results("ws", &prefs);
        assert!(hits[0].target.is_app());
        assert!(hits.iter().any(|r| matches!(r.target, Target::File(_))));
    }
    #[test]
    fn packaged_apps_offer_no_file_actions() {
        let hits = results("vsc", &Preferences::default());
        let app = &hits[0];
        assert_eq!(app.primary_action(), Action::Open);
        assert_eq!(
            app.actions("vsc"),
            [Action::Open, Action::Favorite, Action::Pin]
        );
    }

    #[test]
    fn learns_selections_and_prioritizes_pins() {
        let mut p = Preferences::default();
        assert!(results("", &p).is_empty());
        p.opened(&Target::Packaged("WhatsApp".into()).id(), "ws");
        assert_eq!(results("WS", &p)[0].title, "WhatsApp");
        assert_eq!(results("", &p)[0].title, "WhatsApp");
        p.pins.insert(
            fingerprint("ws"),
            Target::Packaged("Windows Settings".into()).id(),
        );
        assert_eq!(results("ws", &p)[0].title, "Windows Settings");
        p.opened(&Target::File("Informe".into()).id(), "info");
        assert!(results("", &p).iter().all(|r| r.target.is_app()));
    }
}
