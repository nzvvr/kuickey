use super::*;
use crate::agents::{Chat, Project};
use std::cell::RefCell;

const ID: &str = "13ce87c1-d91a-48ad-a79f-844f56e0de48";

fn book() -> Book {
    let mut b = Book::default();
    assert!(b.choose_model(Provider::Claude, &models()[1], false));
    b.chat_mut().draft = "private text --resume other".into();
    b
}

#[test]
fn no_folder_supplies_no_tools_and_never_places_text_in_arguments() {
    let mut b = book();
    b.chat_mut().thread = Some(ID.into());
    let request = Request::prepare(&b, "empty".into()).unwrap();
    let mut cmd = Command::new("fixture");
    request.configure(&mut cmd);
    let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
    assert_eq!(request.prompt, b.chat().draft);
    assert!(!args.iter().any(|s| s.contains("private text")));
    assert!(args.windows(2).any(|w| w == ["--tools", ""]));
    assert!(args.windows(2).any(|w| w == ["--resume", ID]));
    assert!(args.windows(2).any(|w| w == ["--model", "sonnet"]));
    assert!(args.contains(&"--restricted"));
    assert!(args.contains(&"--strict-mcp-config"));
    assert!(!args.contains(&"--continue"));
    b.chat_mut().thread = Some("not a session".into());
    assert_eq!(
        Request::prepare(&b, "empty".into()).err(),
        Some(Failure::Session)
    );
    b.chat_mut().thread = None;
    b.chat_mut().model = Some("unknown".into());
    assert!(Request::prepare(&b, "empty".into()).is_err());
    assert!(!b.chat().draft.is_empty());
}

#[test]
fn only_registered_projects_can_use_read_tools() {
    let mut b = book();
    let dir = std::env::temp_dir();
    b.chat_mut().project = Some(dir.clone());
    assert!(Request::prepare(&b, "empty".into()).is_err());
    b.projects.push(Project {
        name: "fixture".into(),
        path: dir.clone(),
        propose: true,
    });
    let mut cmd = Command::new("fixture");
    let req = Request::prepare(&b, "empty".into()).unwrap();
    req.configure(&mut cmd);
    assert_eq!(cmd.get_current_dir(), Some(dir.as_path()));
    let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
    assert!(args.windows(2).any(|w| w == ["--tools", "Read,Glob,Grep"]));
    assert!(
        args.windows(2)
            .any(|w| w == ["--permission-mode", "dontAsk"])
    );
    assert!(req.instructions.contains("textual diff"));
}

#[test]
fn stream_emits_only_text_and_replaces_it_once_in_original_chat() {
    let mut b = book();
    b.chat_mut().submit().unwrap();
    b.new_chat();
    b.chat_mut().draft = "unrelated".into();
    let other = RefCell::new(b);
    let stream = r#"{"type":"stream_event","event":{"delta":{"type":"thinking_delta","text":"hidden"}}}
{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"hola"}}}
{"type":"assistant","message":{"content":[{"type":"text","text":"hola"}]}}
{"type":"result","subtype":"success","is_error":false,"session_id":"13ce87c1-d91a-48ad-a79f-844f56e0de48","result":"hola!"}"#;
    let result = read_stream(stream.as_bytes(), |packet| {
        packet.apply(&mut other.borrow_mut(), 0, 1);
    });
    let mut b = other.into_inner();
    assert_eq!(b.chats[0].current().unwrap().answer, "hola");
    Packet::Done(result).apply(&mut b, 0, 1);
    assert_eq!(b.chats[0].current().unwrap().answer, "hola!");
    assert_eq!(b.chats[0].thread.as_deref(), Some(ID));
    assert!(!b.chats[0].running);
    assert_eq!(b.chat().draft, "unrelated");
    assert_eq!(b.chat().provider, Provider::Claude);
    assert_eq!(b.chat().thread, None);
}

#[test]
fn authentication_error_in_success_envelope_is_not_a_chat_response() {
    let data = r#"{"type":"assistant","error":"authentication_failed"}
{"type":"result","subtype":"success","is_error":true,"result":"private diagnostics"}"#;
    assert_eq!(
        read_stream(data.as_bytes(), |_| panic!()),
        Err(Failure::Auth)
    );
    assert_eq!(
        read_stream(&b"not json"[..], |_| panic!()),
        Err(Failure::Response)
    );
}

#[test]
fn interrupted_turn_cannot_overwrite_next_response() {
    let mut b = book();
    b.chat_mut().submit();
    b.chat_mut().finish(false);
    b.chat_mut().draft = "next".into();
    b.chat_mut().submit();
    Packet::Delta("late".into()).apply(&mut b, 0, 1);
    Packet::Done(Ok((ID.into(), "late".into()))).apply(&mut b, 0, 1);
    assert!(b.chat().running);
    assert!(b.chat().current().unwrap().answer.is_empty());
    assert!(b.chat().thread.is_none());
}

#[test]
fn handoff_is_bounded_reviewable_and_separate_from_source_and_draft() {
    let mut b = Book::default();
    b.chat_mut().thread = Some("codex-thread".into());
    for i in 0..9 {
        let c = b.chat_mut();
        c.draft = format!("question {i}");
        c.submit();
        c.messages.last_mut().unwrap().answer = format!("answer {i}");
        c.finish(i != 8);
    }
    b.chat_mut().draft = "new user message".into();
    let preview = b.chat().excerpt().unwrap();
    assert!(!preview.contains("question 1"));
    assert!(preview.contains("question 2"));
    assert!(preview.contains("answer 7"));
    assert!(!preview.contains("question 8"));
    assert!(!preview.contains("new user message"));
    assert!(b.choose_model(Provider::Claude, &models()[0], true));
    assert_eq!(b.chats.len(), 2);
    assert_eq!(b.chats[0].thread.as_deref(), Some("codex-thread"));
    assert_eq!(b.chats[0].messages.len(), 9);
    assert_eq!(b.chat().handoff.as_deref(), Some(preview.as_str()));
    assert_eq!(b.chats[0].draft, "new user message");
    assert!(b.chat().draft.is_empty());
    b.chat_mut().draft = "review this".into();
    let req = Request::prepare(&b, "empty".into()).unwrap();
    assert!(req.session.is_none());
    assert!(req.prompt.contains("answer 7"));
    assert!(req.prompt.ends_with("review this"));
    assert!(!req.prompt.contains("new user message"));
    assert!(!req.prompt.contains("codex-thread"));
    let c = b.chat_mut();
    c.submit();
    assert_eq!(c.current().unwrap().question, "review this");
    c.finish(true);
    assert!(c.handoff.is_none());
    assert_eq!(c.prompt("again"), "again");
    c.messages[0].answer = "🪐".repeat(20_000);
    assert!(c.excerpt().unwrap().len() <= 12_000);
    b.active = 0;
    b.choose_model(Provider::Claude, &models()[2], false);
    assert!(b.chat().handoff.is_none());
    assert!(b.chat().thread.is_none());
}

#[test]
fn old_books_remain_codex_and_cannot_lend_their_session_to_claude() {
    let b: Book = serde_json::from_str(
        r#"{"active":0,"projects":[],"chats":[{"thread":"codex-session","draft":"pending"}]}"#,
    )
    .unwrap();
    assert_eq!(b.chat().provider, Provider::Codex);
    assert!(Request::prepare(&b, "empty".into()).is_err());
}

#[cfg(unix)]
#[test]
fn dropping_a_turn_kills_an_unresponsive_child() {
    let (send, recv) = std::sync::mpsc::channel();
    let mut b = book();
    let handle=Turn::start(&mut b,std::env::temp_dir(),|| {
        let mut cmd=Command::new("sh");
        cmd.args(["-c",r#"echo '{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"started"}}}'; exec sleep 30"#]);
        Some(cmd)
    },move |p| {send.send(p).unwrap();}).unwrap();
    assert!(matches!(
        recv.recv_timeout(Duration::from_secs(3)),
        Ok(Packet::Delta(_))
    ));
    drop(handle);
    assert!(matches!(
        recv.recv_timeout(Duration::from_secs(3)),
        Ok(Packet::Done(Err(Failure::Cancelled)))
    ));
}

#[test]
fn new_chat_never_reuses_an_empty_chat_from_the_other_provider() {
    let mut b = Book::default();
    b.chats.push(Chat {
        provider: Provider::Claude,
        draft: "next".into(),
        ..Default::default()
    });
    b.active = 1;
    b.new_chat();
    assert_eq!(b.chat().provider, Provider::Claude);
    assert_eq!(b.chats.len(), 3);
}
