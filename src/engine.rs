//! The search worker owns this state. Coalesce key presses without dropping index changes.
use crate::{
    catalog::FileCatalog,
    search::{Applications, Calculator, Search, SearchResult},
    settings::Preferences,
};
use std::{path::PathBuf, sync::Arc};
pub struct Query {
    pub seq: u64,
    pub text: String,
    pub prefs: Arc<Preferences>,
}

pub enum Request {
    Query(Option<Query>),
    Apps(Applications),
    Reset(u64),
    Files(u64, FileCatalog),
    Changed(u64, Vec<PathBuf>),
}

#[derive(Default)]
pub struct Engine {
    matcher: nucleo_matcher::Matcher,
    apps: Applications,
    files: FileCatalog,
    generation: u64,
    query: Option<Query>,
}

impl Engine {
    pub fn update(
        &mut self,
        batch: impl IntoIterator<Item = Request>,
    ) -> Option<(u64, Vec<SearchResult>)> {
        for request in batch {
            match request {
                Request::Query(q) => self.query = q,
                Request::Apps(a) => self.apps = a,
                Request::Reset(id) => {
                    self.generation = id;
                    self.files = FileCatalog::default();
                }
                Request::Files(id, files) if id == self.generation => self.files = files,
                Request::Changed(id, paths) if id == self.generation => {
                    for path in paths {
                        self.files.refresh(&path);
                    }
                }
                _ => {}
            }
        }
        let Query { seq, text, prefs } = self.query.as_ref()?;
        let hits = Search::run(
            text,
            prefs,
            &mut self.matcher,
            &[&self.apps, &self.files, &Calculator],
        );
        Some((*seq, hits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn query(seq: u64, text: &str) -> Request {
        Request::Query(Some(Query {
            seq,
            text: text.into(),
            prefs: Arc::default(),
        }))
    }
    #[test]
    fn latest_query_wins_and_closed_panel_stays_idle() {
        let mut engine = Engine::default();
        let (seq, hits) = engine.update([query(1, "12*3"), query(2, "12*4")]).unwrap();
        assert_eq!(seq, 2);
        assert_eq!(hits[0].title, "48");
        assert!(
            engine
                .update([query(3, "1+1"), Request::Query(None)])
                .is_none()
        );
        assert!(
            engine
                .update([Request::Apps(Applications::default())])
                .is_none()
        );
    }
    #[test]
    fn old_scan_cannot_restore_revoked_folder() {
        let mut engine = Engine::default();
        let files = || {
            let mut catalog = FileCatalog::default();
            catalog.entries.insert("personal.docx".into(), false);
            catalog
        };
        let (_, hits) = engine
            .update([
                Request::Reset(1),
                Request::Files(1, files()),
                query(1, "personal"),
            ])
            .unwrap();
        assert_eq!(hits.len(), 1);
        let (_, hits) = engine
            .update([
                Request::Reset(2),
                Request::Files(1, files()),
                query(2, "personal"),
            ])
            .unwrap();
        assert!(hits.is_empty());
    }
}
