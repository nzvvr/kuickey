//! Run this integration test in isolation with optimizations enabled.
use nucleo_matcher::Matcher;
use shortcnt::{
    catalog::FileCatalog,
    search::{Search, Target},
    settings::Preferences,
};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

#[test]
#[ignore = "run explicitly in the release profile"]
fn large_catalog() {
    let mut files = FileCatalog::default();
    for i in 0..100_000 {
        let path = format!(
            "Users/Example/Documents/Projects/Accounting/2026/Reports/{:04}",
            i / 100
        );
        files.insert(
            &std::path::Path::new(&path).join(format!("Invoice {i:05}.pdf")),
            false,
        );
    }
    let mut matcher = Matcher::default();
    let mut prefs = Preferences::default();
    for learned in [false, true] {
        if learned {
            let last = Target::File(
                std::path::Path::new(
                    "Users/Example/Documents/Projects/Accounting/2026/Reports/0999",
                )
                .join("Invoice 99999.pdf"),
            );
            prefs.opened(&last.id(), "inv");
        }
        let mut times = Vec::new();
        for q in ["inv", "pdf", "099", "notfound", "invoice"]
            .into_iter()
            .cycle()
            .take(55)
        {
            let start = Instant::now();
            let hits = black_box(Search::run(q, &prefs, &mut matcher, &[&files]));
            times.push(start.elapsed());
            if learned && q == "inv" {
                assert_eq!(hits[0].title, "Invoice 99999.pdf");
            }
        }
        let times = &mut times[5..];
        times.sort_unstable();
        let p95 = times[47];
        println!("100k files, learned={learned}, p95={p95:?}");
        assert!(p95 < Duration::from_millis(100));
    }
}
