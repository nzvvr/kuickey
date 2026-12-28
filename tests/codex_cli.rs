//! Exercise the installed CLI without logging in, reading a real profile or
//! starting a billable turn. Run locally with cargo test --test codex_cli -- --ignored.
use shortcnt::agents::{
    Book,
    codex::{Codex, Status, Transport},
};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires the official Codex CLI on PATH"]
fn isolated_app_server_handshake() {
    let home = std::env::temp_dir().join(format!(
        "shortcnt-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&home).unwrap();
    let (tx, rx) = mpsc::channel();
    let transport = Transport::start(home.clone(), move |packet| {
        let _ = tx.send(packet);
    });
    let mut rpc = Codex::default();
    let mut book = Book::default();
    rpc.initialize();
    let limit = Instant::now() + Duration::from_secs(25);
    let mut catalog = false;
    loop {
        for request in rpc.outbox.drain(..) {
            assert!(matches!(
                request["method"].as_str(),
                Some("initialize" | "initialized" | "account/read" | "model/list")
            ));
            assert!(transport.send(request));
        }
        let packet = rx
            .recv_timeout(limit.saturating_duration_since(Instant::now()))
            .unwrap()
            .unwrap();
        rpc.receive(&mut book, &packet);
        assert!(rpc.error.is_none(), "{:?}", rpc.error);
        if rpc.status == Status::SignedOut && !catalog {
            rpc.refresh();
            catalog = true;
        } else if catalog
            && packet["result"]["data"].is_array()
            && packet["result"]["nextCursor"].is_null()
        {
            assert!(!rpc.models.is_empty());
            break;
        }
    }
    transport.close();
    drop(rx);
    let _ = std::fs::remove_dir_all(home);
}
