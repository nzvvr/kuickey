//! Optional compatibility check against an unmodified, locally installed CLI.
//! The upstream is a loopback fixture. Never read a real Claude account.
use shortcnt::agents::{
    Book, Provider,
    claude::{self, Packet, Turn},
};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

fn respond(mut connection: TcpStream) -> Option<String> {
    connection
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    let mut input = BufReader::new(&mut connection);
    let mut request = String::new();
    input.read_line(&mut request).ok()?;
    let mut length = 0;
    for line in input.by_ref().lines() {
        let line = line.ok()?;
        if line.is_empty() {
            break;
        }
        if let Some(size) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
            length = size.parse::<usize>().unwrap();
        }
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body).ok()?;
    let body = String::from_utf8(body).ok()?;
    if !request.starts_with("POST /v1/messages?") && !request.starts_with("POST /v1/messages ") {
        write!(
            connection,
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .ok()?;
        return None;
    }
    let reply = if body.contains("shortcnt-follow-up") {
        "second answer"
    } else {
        "first answer"
    };
    let stream=[
        r#"{"type":"message_start","message":{"id":"msg_local","type":"message","role":"assistant","content":[],"model":"claude-sonnet-4-6","stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":2,"output_tokens":0}}}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        &format!(r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"{reply}"}}}}"#),
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":2}}"#,
        r#"{"type":"message_stop"}"#,
    ].iter().map(|json|{
        let event=serde_json::from_str::<serde_json::Value>(json).unwrap();
        format!("event: {}\ndata: {json}\n\n",event["type"].as_str().unwrap())
    }).collect::<String>();
    write!(connection,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{stream}",stream.len()).ok()?;
    Some(body)
}

#[test]
#[ignore = "set SHORTCNT_TEST_CLAUDE to an official Claude Code executable"]
fn official_cli_streams_and_resumes_on_loopback() {
    let binary = std::fs::canonicalize(std::env::var_os("SHORTCNT_TEST_CLAUDE").unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!(
        "shortcnt-mock-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sent, received) = mpsc::channel();
    let server = thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            if let Some(payload) = respond(connection)
                && payload.contains("shortcnt-first")
            {
                let done = payload.contains("shortcnt-follow-up");
                sent.send(payload).unwrap();
                if done {
                    break;
                }
            }
        }
    });
    let mut book = Book::default();
    book.choose_model(Provider::Claude, &claude::models()[1], false);
    let mut id = None;
    for (question, reply) in [
        ("shortcnt-first", "first answer"),
        ("shortcnt-follow-up", "second answer"),
    ] {
        book.chat_mut().draft = question.into();
        let mut command = Command::new(&binary);
        command
            .env_clear()
            .env("HOME", &dir)
            .env("USERPROFILE", &dir)
            .env("CLAUDE_CONFIG_DIR", dir.join("config"))
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("DISABLE_AUTOUPDATER", "1")
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .env("ANTHROPIC_API_KEY", "local-fixture-only")
            .env("ANTHROPIC_BASE_URL", format!("http://{address}"));
        #[cfg(windows)]
        command
            .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
            .env("TEMP", &dir)
            .env("TMP", &dir);
        let (tx, rx) = mpsc::channel();
        let _handle = Turn::start(
            &mut book,
            dir.join("empty"),
            move || Some(command),
            move |packet| {
                let _ = tx.send(packet);
            },
        )
        .unwrap();
        let mut partial = String::new();
        let index = book.chat().messages.len();
        while book.chat().running {
            let packet = rx.recv_timeout(Duration::from_secs(20)).unwrap();
            if let Packet::Delta(text) = &packet {
                partial.push_str(text)
            }
            assert_eq!(packet.apply(&mut book, 0, index), None);
        }
        assert_eq!(partial, reply);
        assert_eq!(book.chat().current().unwrap().answer, reply);
        let payload = received.recv_timeout(Duration::from_secs(3)).unwrap();
        if let Some(previous) = &id {
            assert_eq!(Some(previous), book.chat().thread.as_ref());
            assert!(payload.contains("first answer"));
            assert!(payload.contains("shortcnt-follow-up"));
        }
        id = book.chat().thread.clone();
        assert!(id.is_some());
        book = serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
    }
    server.join().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
