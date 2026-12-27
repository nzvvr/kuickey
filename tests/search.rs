use nucleo_matcher::Matcher;
use shortcnt::{
    catalog::FileCatalog,
    search::{Action, Applications, Calculator, Search, Target},
    settings::Preferences,
};
use std::time::Instant;

fn docs(n: usize) -> FileCatalog {
    let mut docs = FileCatalog::default();
    for i in 0..n {
        docs.insert(
            std::path::Path::new(&format!("Documents/Reports/Informe de gastos {i:05}.pdf")),
            false,
        );
    }
    docs
}

#[test]
fn search_names_and_bound_results() {
    let mut docs = docs(100);
    docs.insert("Projects/Reunión.docx".as_ref(), false);
    let mut matcher = Matcher::default();
    let run = |matcher: &mut Matcher, query: &str| {
        Search::run(
            query,
            &Preferences::default(),
            matcher,
            &[&docs, &Calculator],
        )
    };
    assert_eq!(run(&mut matcher, "gastos").len(), 50);
    assert!(run(&mut matcher, "Reports").is_empty());
    let hits = run(&mut matcher, "reunion");
    assert_eq!(hits[0].title, "Reunión.docx");
    assert!(hits[0].actions("reunion").contains(&Action::Reveal));
    assert!(!hits[0].actions("reunion").contains(&Action::Elevate));
    assert!(run(&mut matcher, &"x".repeat(1025)).is_empty());
}

#[test]
fn favorites_only_show_apps_and_allow_admin_for_shortcuts() {
    let program = Target::Program("app.lnk".into());
    let mut prefs = Preferences::default();
    prefs.favorites.insert(program.id());
    let apps = Applications(vec![("Example".into(), program)]);
    let hits = Search::run("", &prefs, &mut Matcher::default(), &[&apps, &docs(5)]);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Example");
    assert!(hits[0].actions("").contains(&Action::Elevate));
    assert!(!hits[0].actions("").contains(&Action::Pin));
}

#[test]
fn explicit_pin_can_override_a_calculator_constant() {
    let target = Target::Program("editor.exe".into());
    let mut prefs = Preferences::default();
    prefs
        .pins
        .insert(shortcnt::settings::fingerprint("e"), target.id());
    let apps = Applications(vec![("Editor".into(), target)]);
    let hits = Search::run("e", &prefs, &mut Matcher::default(), &[&apps, &Calculator]);
    assert_eq!(hits[0].title, "Editor");
    assert!(matches!(hits[1].target, Target::Calculation(_)));
}

#[test]
#[ignore = "run explicitly in the release profile"]
fn latency_sample() {
    let docs = docs(10_000);
    let mut matcher = Matcher::default();
    let prefs = Preferences::default();
    let mut times = Vec::new();
    for query in ["i", "inf", "gastos", "pdf", "other"]
        .into_iter()
        .cycle()
        .take(100)
    {
        let start = Instant::now();
        std::hint::black_box(Search::run(query, &prefs, &mut matcher, &[&docs]));
        times.push(start.elapsed());
    }
    times.sort_unstable();
    assert!(times[94] < std::time::Duration::from_millis(50));
    println!(
        "10,000 synthetic file names, 100 queries, p95 {:?}",
        times[94]
    );
}

#[test]
fn duplicate_names_keep_distinct_paths_and_saved_pins() {
    let mut catalog = FileCatalog::default();
    let first = std::path::Path::new("archive").join("Reunión.txt");
    let second = std::path::Path::new("active").join("Reunión.txt");
    catalog.insert(&first, false);
    catalog.insert(&second, false);
    let mut prefs = Preferences::default();
    let pinned = Target::File(first);
    prefs
        .pins
        .insert(shortcnt::settings::fingerprint("reu"), pinned.id());
    let hits = Search::run("REU", &prefs, &mut Matcher::default(), &[&catalog]);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].target, pinned);
    assert_eq!(hits[1].target, Target::File(second));
}
