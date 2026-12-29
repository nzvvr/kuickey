use super::*;
use crate::agents::Project;

fn take(rpc: &mut Codex, method: &str) -> Value {
    let req = rpc.outbox.remove(0);
    assert_eq!(req["method"], method);
    req
}
fn reply(rpc: &mut Codex, b: &mut Book, method: &str, result: Value) -> Value {
    let req = take(rpc, method);
    rpc.receive(b, &json!({"id":req["id"],"result":result}));
    req["params"].clone()
}
fn ready(b: &mut Book) -> Codex {
    let mut rpc = Codex::default();
    rpc.initialize();
    reply(&mut rpc, b, "initialize", json!({}));
    take(&mut rpc, "initialized");
    reply(
        &mut rpc,
        b,
        "account/read",
        json!({"account":{"type":"chatgpt"}}),
    );
    let p = reply(
        &mut rpc,
        b,
        "model/list",
        json!({
            "data":[{"model":"retired","hidden":true},{"model":"image","inputModalities":["image"]}],
            "nextCursor":"second"
        }),
    );
    assert_eq!(p["includeHidden"], false);
    let p = reply(
        &mut rpc,
        b,
        "model/list",
        json!({"data":[{
            "model":"test","isDefault":true,"inputModalities":["text"],
            "supportedReasoningEfforts":[{"reasoningEffort":"medium"},{"reasoningEffort":"high"}],
            "defaultReasoningEffort":"medium","serviceTiers":[{"id":"fast"}]
        }]}),
    );
    assert_eq!(p["cursor"], "second");
    assert_eq!(rpc.models.len(), 1);
    assert_eq!(rpc.status, Status::Ready);
    rpc
}
fn start(rpc: &mut Codex, b: &mut Book, id: &str) -> Value {
    b.chat_mut().draft = format!("question for {id}");
    assert!(rpc.start(b));
    let p = reply(rpc, b, "thread/start", json!({"thread":{"id":id}}));
    assert_eq!(p["sandbox"], "read-only");
    if b.chat().project.is_none() {
        assert_eq!(p["environments"], json!([]));
    } else {
        assert_eq!(p["cwd"], json!(b.chat().project));
    }
    reply(rpc, b, "turn/start", json!({"turn":{"id":"turn"}}))
}
fn complete(rpc: &mut Codex, b: &mut Book, id: &str) {
    rpc.receive(b,&json!({"method":"turn/completed","params":{"threadId":id,"turn":{"id":"turn","status":"completed"}}}));
}
#[test]
fn first_send_preserves_options_and_reopens_only_its_own_thread() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    b.chat_mut().effort = Some("high".into());
    b.chat_mut().fast = true;
    let p = start(&mut rpc, &mut b, "mine");
    assert_eq!(p["serviceTier"], "fast");
    assert_eq!(p["effort"], "high");
    assert_eq!(p["environments"], json!([]));
    assert_eq!(
        p["sandboxPolicy"],
        json!({"type":"readOnly","networkAccess":false})
    );
    complete(&mut rpc, &mut b, "mine");
    let mut b: Book = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
    let mut rpc = ready(&mut b);
    b.chat_mut().draft = "follow-up".into();
    assert!(rpc.start(&mut b));
    let req = take(&mut rpc, "thread/resume");
    assert_eq!(req["params"]["threadId"], "mine");
    assert_eq!(req["params"]["sandbox"], "read-only");
}

#[test]
fn streams_only_to_its_own_turn_and_keeps_the_final_answer_once() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    start(&mut rpc, &mut b, "one");
    b.new_chat();
    start(&mut rpc, &mut b, "two");
    for (id, turn, part) in [
        ("one", "stale", "ignore"),
        ("two", "turn", "other"),
        ("one", "turn", "¡Hola"),
    ] {
        rpc.receive(
            &mut b,
            &json!({"method":"item/agentMessage/delta",
            "params":{"threadId":id,"turnId":turn,"itemId":"a","delta":part}}),
        );
    }
    assert_eq!(b.chats[0].current().unwrap().answer, "¡Hola");
    rpc.receive(
        &mut b,
        &json!({"method":"item/completed","params":{
        "threadId":"one","turnId":"turn","item":{"type":"agentMessage","id":"a","text":"¡Hola!"}}}),
    );
    complete(&mut rpc, &mut b, "one");
    assert_eq!(b.chats[0].current().unwrap().answer, "¡Hola!");
    assert!(!b.chats[0].running);
    assert!(b.chat().running);
    assert_eq!(b.chat().current().unwrap().answer, "other");
}

#[test]
fn pending_questions_are_scoped_and_answered_once() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    for (i, id) in ["one", "two"].into_iter().enumerate() {
        if i > 0 {
            b.new_chat()
        }
        start(&mut rpc, &mut b, id);
        let q = json!({"id":id,"method":"item/tool/requestUserInput","params":{
        "threadId":id,"turnId":"turn","questions":[
            {"id":"first","question":"Choose","options":[{"label":"Option"}]},
            {"id":"second","question":"Why?"}
        ]}});
        rpc.receive(&mut b, &q);
        rpc.receive(&mut b, &q);
        rpc.questions[i].draft = id.into();
    }
    assert_eq!(rpc.questions.len(), 2);
    assert_eq!(rpc.questions[0].choices, ["Option"]);
    assert!(!rpc.answer(0, " "));
    assert!(rpc.answer(0, "Option"));
    assert_eq!(rpc.questions[0].prompt, "Why?");
    assert!(rpc.questions[0].draft.is_empty());
    assert_eq!(rpc.questions[1].draft, "two");
    assert!(rpc.outbox.is_empty());
    assert!(rpc.answer(0, "Reason"));
    assert!(!rpc.answer(0, "Already answered"));
    assert_eq!(
        rpc.outbox,
        [json!({"id":"one","result":{"answers":{
            "first":{"answers":["Option"]},"second":{"answers":["Reason"]}
        }}})]
    );
    rpc.receive(
        &mut b,
        &json!({"method":"serverRequest/resolved","params":{"requestId":"two","threadId":"two"}}),
    );
    assert!(rpc.questions.is_empty());
}

#[test]
fn project_suggestions_never_grant_writes_or_prompt_for_secrets() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    b.projects.push(Project {
        name: "Test".into(),
        path: "project".into(),
        propose: true,
    });
    b.switch_project(Some("project".into()));
    let p = start(&mut rpc, &mut b, "mine");
    assert_eq!(p["approvalPolicy"], "never");
    assert_eq!(p["sandboxPolicy"]["type"], "readOnly");
    for method in [
        "item/fileChange/requestApproval",
        "item/commandExecution/requestApproval",
        "item/tool/requestUserInput",
    ] {
        rpc.receive(
            &mut b,
            &json!({"id":42,"method":method,"params":{
            "threadId":"mine","turnId":"turn","questions":[{"id":"token","isSecret":true}]}}),
        );
        let reply = rpc.outbox.pop().unwrap();
        assert!(reply["result"]["decision"] == "decline" || reply["error"].is_object());
    }
    assert!(rpc.questions.is_empty());
}
#[test]
fn cancellation_before_thread_creation_does_not_send_a_turn() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    b.chat_mut().draft = "cancel".into();
    assert!(rpc.start(&mut b));
    rpc.stop(&mut b, 0);
    reply(
        &mut rpc,
        &mut b,
        "thread/start",
        json!({"thread":{"id":"late"}}),
    );
    assert!(rpc.outbox.is_empty());
    assert!(!b.chat().running);
    assert!(b.chat().current().unwrap().interrupted);
}
#[test]
fn invalid_selection_keeps_the_draft_and_does_not_choose_a_fallback() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    b.chat_mut().draft = "keep".into();
    b.chat_mut().model = Some("retired".into());
    assert!(!rpc.start(&mut b));
    assert_eq!(b.chat().draft, "keep");
    assert!(rpc.outbox.is_empty());
}

#[test]
fn login_never_opens_an_unexpected_url_and_logout_detaches_threads() {
    let mut b = Book::default();
    let mut rpc = Codex {
        status: Status::SignedOut,
        ..Codex::default()
    };
    rpc.login();
    reply(
        &mut rpc,
        &mut b,
        "account/login/start",
        json!({"authUrl":"https://auth.openai.com.example.org/path"}),
    );
    assert!(rpc.login_url.is_none());
    assert_eq!(rpc.status, Status::SignedOut);
    rpc.login();
    reply(
        &mut rpc,
        &mut b,
        "account/login/start",
        json!({"authUrl":"https://auth.openai.com/oauth/authorize"}),
    );
    assert!(rpc.login_url.take().is_some());
    rpc.receive(
        &mut b,
        &json!({"method":"account/login/completed","params":{"success":true}}),
    );
    reply(
        &mut rpc,
        &mut b,
        "account/read",
        json!({"account":{"type":"chatgpt"}}),
    );
    assert_eq!(rpc.status, Status::Ready);
    reply(&mut rpc, &mut b, "model/list", json!({"data":[]}));
    b.chat_mut().thread = Some("private".into());
    b.chat_mut().draft = "draft".into();
    rpc.logout();
    reply(&mut rpc, &mut b, "account/logout", json!({}));
    assert!(b.chat().thread.is_none());
    assert_eq!(b.chat().draft, "draft");
    assert_eq!(rpc.status, Status::SignedOut);
}

#[test]
fn interrupt_rejects_late_content_and_does_not_cancel_next_turn() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    start(&mut rpc, &mut b, "chat");
    rpc.stop(&mut b, 0);
    let interrupt = take(&mut rpc, "turn/interrupt");
    rpc.receive(
        &mut b,
        &json!({"method":"item/agentMessage/delta",
        "params":{"threadId":"chat","turnId":"turn","itemId":"stale","delta":"late"}}),
    );
    complete(&mut rpc, &mut b, "chat");
    assert!(b.chat().current().unwrap().answer.is_empty());
    assert!(b.chat().current().unwrap().interrupted);
    b.chat_mut().draft = "try again".into();
    assert!(rpc.start(&mut b));
    reply(&mut rpc, &mut b, "turn/start", json!({"turn":{"id":"new"}}));
    rpc.receive(
        &mut b,
        &json!({"id":interrupt["id"],"error":{"message":"turn finished"}}),
    );
    complete(&mut rpc, &mut b, "chat");
    assert!(b.chat().running);
}

#[test]
fn returning_from_claude_starts_an_independent_thread_and_logout_preserves_claude() {
    let mut b = Book::default();
    let mut rpc = ready(&mut b);
    b.chat_mut().provider = Provider::Claude;
    b.chat_mut().draft = "A question".into();
    assert!(!rpc.start(&mut b));
    b.chat_mut().submit();
    b.chat_mut().messages[0].answer = "Claude response".into();
    b.chat_mut().finish(true);
    b.chat_mut().thread = Some("claude-only".into());
    assert!(b.choose_model(Provider::Codex, &rpc.models[0], true));
    let p = start(&mut rpc, &mut b, "new-codex");
    let text = p["input"][0]["text"].as_str().unwrap();
    assert!(text.contains("Claude response"));
    assert!(!text.contains("claude-only"));
    complete(&mut rpc, &mut b, "new-codex");
    assert!(b.chat().handoff.is_none());
    rpc.logout();
    reply(&mut rpc, &mut b, "account/logout", json!({}));
    assert!(b.chat().thread.is_none());
    assert_eq!(b.chats[0].thread.as_deref(), Some("claude-only"));
}
