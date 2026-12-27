//! A shell handoff can finish after focus has moved to another application.
use shortcnt::{
    search::{Action, Target},
    settings::Preferences,
};
use std::{sync::Arc, thread};

pub struct Launch {
    id: u64,
    pub target: Target,
    pub action: Action,
    query: String,
}

impl Launch {
    // Each request owns its COM thread. Even a panicking handler must
    // release the panel's pending launch so the user can retry.
    pub fn dispatch(
        self,
        execute: fn(&Target, Action) -> bool,
        complete: impl FnOnce(Self, bool) + Send + 'static,
    ) -> std::io::Result<()> {
        thread::Builder::new().name("shell".into()).spawn(move || {
            let ok =
                std::panic::catch_unwind(|| execute(&self.target, self.action)).unwrap_or(false);
            complete(self, ok);
        })?;
        Ok(())
    }
}

#[derive(Default)]
pub struct Launches {
    generation: u64,
    cleared_through: u64,
    pending: bool,
}

impl Launches {
    pub fn begin(&mut self, target: &Target, action: Action, query: &str) -> Option<Launch> {
        if self.pending {
            return None;
        }
        self.generation += 1;
        self.pending = true;
        Some(Launch {
            id: self.generation,
            target: target.clone(),
            action,
            query: query.to_owned(),
        })
    }

    // Dismissing the panel doesn't cancel work already handed to Windows.
    pub fn dismiss(&mut self) {
        self.pending = false;
    }

    pub fn finish(&mut self, launch: &Launch) -> bool {
        self.generation == launch.id && std::mem::take(&mut self.pending)
    }

    pub fn clear_learning(&mut self, prefs: &mut Arc<Preferences>) {
        // A previous request may still be waiting for a response from Windows.
        self.cleared_through = self.generation;
        Arc::make_mut(prefs).clear_learning();
    }

    pub fn record_success(&self, launch: &Launch, prefs: &mut Arc<Preferences>) -> bool {
        if launch.id <= self.cleared_through
            || !matches!(launch.action, Action::Open | Action::Elevate)
        {
            return false;
        }
        Arc::make_mut(prefs).opened(&launch.target.id(), &launch.query);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shortcnt::settings::fingerprint;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn worker_failure_is_reported_off_the_ui_thread_and_allows_retry() {
        let mut launches = Launches::default();
        let target = Target::Program("client.lnk".into());
        let launch = launches.begin(&target, Action::Open, "client").unwrap();
        let (tx, rx) = mpsc::channel();
        launch
            .dispatch(
                |_, _| panic!("simulated shell handler failure"),
                move |launch, ok| tx.send((thread::current().id(), launch, ok)).unwrap(),
            )
            .unwrap();
        let (worker, failed, ok) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_ne!(worker, thread::current().id());
        assert!(!ok);
        assert!(launches.finish(&failed));
        assert!(launches.begin(&target, Action::Open, "client").is_some());
    }

    #[test]
    fn focus_loss_and_reopening_preserve_the_new_launch_and_original_choice() {
        let mut launches = Launches::default();
        let client = Target::Program("League of Legends.lnk".into());
        let old = launches.begin(&client, Action::Open, "lea").unwrap();
        assert!(launches.begin(&client, Action::Open, "lea").is_none());
        launches.dismiss();
        let next = launches.begin(&client, Action::Open, "lol").unwrap();
        assert!(!launches.finish(&old));
        let mut prefs = Arc::default();
        assert!(launches.record_success(&old, &mut prefs));
        assert_eq!(prefs.affinity(&client.id(), &fingerprint("lea")), 1);
        assert_eq!(prefs.affinity(&client.id(), &fingerprint("lol")), 0);
        assert!(launches.finish(&next));
    }

    #[test]
    fn revealing_after_dismissal_does_not_count_as_opening() {
        let mut launches = Launches::default();
        let target = Target::Program("client.lnk".into());
        let reveal = launches.begin(&target, Action::Reveal, "c").unwrap();
        launches.dismiss();
        assert!(!launches.finish(&reveal));
        let mut prefs = Arc::default();
        assert!(!launches.record_success(&reveal, &mut prefs));
        assert_eq!(prefs.frequency(&target.id()), 0);
    }

    #[test]
    fn clearing_learning_also_discards_in_flight_choices() {
        let mut launches = Launches::default();
        let target = Target::Program("client.lnk".into());
        let mut prefs = Arc::default();
        let pending = launches.begin(&target, Action::Open, "old").unwrap();
        launches.dismiss();
        launches.clear_learning(&mut prefs);
        let next = launches.begin(&target, Action::Elevate, "new").unwrap();
        assert!(launches.record_success(&next, &mut prefs));
        assert!(!launches.record_success(&pending, &mut prefs));
        assert_eq!(prefs.frequency(&target.id()), 1);
        assert_eq!(prefs.affinity(&target.id(), &fingerprint("old")), 0);
    }
}
