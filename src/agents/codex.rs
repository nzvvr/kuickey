//! Codex app-server v2. Only resume thread IDs created by this workspace.
//! The transport exchanges JSON lines, never shell commands or credentials.
use super::{Book, Chat, Provider};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[cfg(any(windows, test))]
pub mod package;
#[cfg(test)]
mod tests;
mod transport;
pub use transport::Transport;

pub use super::Model;

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_owned()
}
fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

impl Model {
    fn parse(v: &Value) -> Option<Self> {
        let id = text(v, "model");
        if id.is_empty()
            || v["hidden"] == true
            || (v["inputModalities"].is_array()
                && !items(&v["inputModalities"]).any(|x| x == "text"))
        {
            return None;
        }
        let efforts: Vec<_> = items(&v["supportedReasoningEfforts"])
            .map(|e| text(e, "reasoningEffort"))
            .filter(|e| !e.is_empty())
            .collect();
        let default_effort = efforts
            .iter()
            .find(|e| v["defaultReasoningEffort"] == e.as_str())
            .cloned();
        Some(Self {
            name: v["displayName"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or(&id)
                .to_owned(),
            id,
            efforts,
            default_effort,
            fast: items(&v["serviceTiers"]).any(|s| s["id"] == "fast")
                || items(&v["additionalSpeedTiers"]).any(|s| s == "fast"),
            default: v["isDefault"] == true,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Question {
    pub chat: usize,
    pub draft: String,
    pub prompt: String,
    pub choices: Vec<String>,
    request: Value,
    remaining: Vec<Value>,
    answers: Value,
    field: String,
}
impl Question {
    fn next(&mut self) -> bool {
        let Some(q) = self.remaining.pop() else {
            return false;
        };
        self.field = text(&q, "id");
        self.draft.clear();
        self.prompt = text(&q, "question");
        self.choices = items(&q["options"]).map(|o| text(o, "label")).collect();
        true
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Offline,
    Connecting,
    SignedOut,
    WaitingForLogin,
    Ready,
}

#[derive(Debug)]
enum Request {
    Init,
    Account,
    Login,
    Logout,
    Models,
    Thread(usize),
    Turn(usize),
    Interrupt,
}
#[derive(Default)]
struct Run {
    turn: String,
    stopping: bool,
    item: String,
    offset: usize,
}
#[derive(Default)]
pub struct Codex {
    pub status: Status,
    pub models: Vec<Model>,
    pub questions: Vec<Question>,
    pub error: Option<String>,
    pub login_url: Option<String>,
    pub outbox: Vec<Value>,
    next: u64,
    pending: HashMap<u64, Request>,
    loaded: HashSet<String>,
    runs: HashMap<usize, Run>,
    catalog: Vec<Model>,
}

impl Codex {
    fn request(&mut self, kind: Request, method: &str, params: Value) {
        self.next += 1;
        self.pending.insert(self.next, kind);
        self.outbox
            .push(json!({"id":self.next,"method":method,"params":params}));
    }
    pub fn initialize(&mut self) {
        self.status = Status::Connecting;
        self.request(Request::Init,"initialize",json!({
            "clientInfo":{"name":"shortcnt","title":"Shortcnt","version":env!("CARGO_PKG_VERSION")},
            "capabilities":{"experimentalApi":true}
        }));
    }
    pub fn login(&mut self) {
        if self.status == Status::SignedOut {
            self.error = None;
            self.status = Status::WaitingForLogin;
            self.request(
                Request::Login,
                "account/login/start",
                json!({"type":"chatgpt"}),
            );
        }
    }
    pub fn logout(&mut self) {
        if self.status == Status::Ready && self.runs.is_empty() {
            self.status = Status::Connecting;
            self.request(Request::Logout, "account/logout", Value::Null);
        }
    }
    fn account(&mut self) {
        self.request(
            Request::Account,
            "account/read",
            json!({"refreshToken":false}),
        );
    }
    pub fn refresh(&mut self) {
        if !self.pending.values().any(|k| matches!(k, Request::Models)) {
            self.error = None;
            self.catalog.clear();
            self.models_page(Value::Null);
        }
    }
    fn models_page(&mut self, cursor: Value) {
        self.request(
            Request::Models,
            "model/list",
            json!({"includeHidden":false,"cursor":cursor}),
        );
    }
    pub fn model(&self, c: &Chat) -> Option<&Model> {
        match &c.model {
            Some(id) => self.models.iter().find(|m| m.id == *id),
            None => self
                .models
                .iter()
                .find(|m| m.default)
                .or(self.models.first()),
        }
    }
    pub fn start(&mut self, book: &mut Book) -> bool {
        let i = book.active;
        let c = book.chat();
        if c.provider != Provider::Codex
            || self.status != Status::Ready
            || c.running
            || c.draft.trim().is_empty()
        {
            return false;
        }
        let Some(model) = self.model(c) else {
            return false;
        };
        if c.fast && !model.fast
            || c.effort
                .as_ref()
                .is_some_and(|e| !model.efforts.contains(e))
        {
            return false;
        }
        if c.project.is_some() && book.project().is_none() {
            return false;
        }
        let c = book.chat_mut();
        c.model.get_or_insert_with(|| model.id.clone());
        if c.effort.is_none() {
            c.effort = model.default_effort.clone();
        }
        let Some(_) = book.chat_mut().submit() else {
            return false;
        };
        self.error = None;
        self.runs.insert(i, Run::default());
        let chat = book.chat();
        if let Some(thread) = &chat.thread
            && self.loaded.contains(thread)
        {
            self.turn(book, i);
            return true;
        }
        let mut params = json!({"model":chat.model,"approvalPolicy":"never","sandbox":"read-only",
            "modelProvider":"openai"});
        if let Some(dir) = &chat.project {
            params["cwd"] = json!(dir)
        }
        let method = if let Some(thread) = &chat.thread {
            params["threadId"] = json!(thread);
            "thread/resume"
        } else {
            params["allowProviderModelFallback"] = json!(false);
            if chat.project.is_none() {
                params["environments"] = json!([])
            }
            "thread/start"
        };
        self.request(Request::Thread(i), method, params);
        true
    }
    fn turn(&mut self, b: &Book, i: usize) {
        let c = &b.chats[i];
        let Some(message) = c.messages.last() else {
            return;
        };
        let mut params = json!({"threadId":c.thread,"model":c.model,"effort":c.effort,
            "approvalPolicy":"never","sandboxPolicy":{"type":"readOnly","networkAccess":false},
            "serviceTier":if c.fast{Some("fast")}else{None},
            "input":[{"type":"text","text":c.prompt(&message.question)}]});
        if c.project.is_none() {
            params["environments"] = json!([])
        }
        let propose = b
            .projects
            .iter()
            .any(|p| Some(&p.path) == c.project.as_ref() && p.propose);
        let instructions = match (propose, c.ask) {
            (true, true) => {
                "Propose a textual diff only. Ask clarifying questions before proceeding when necessary."
            }
            (true, false) => "Propose changes as a textual diff only. Never apply changes.",
            (false, true) => {
                "Read only. Ask clarifying questions before proceeding when necessary."
            }
            (false, false) => "Read only. Do not change files.",
        };
        params["additionalContext"] =
            json!({"shortcnt":{"kind":"application","value":instructions}});
        self.request(Request::Turn(i), "turn/start", params);
    }
    pub fn stop(&mut self, b: &mut Book, i: usize) {
        let Some(run) = self.runs.get_mut(&i) else {
            return;
        };
        run.stopping = true;
        if !run.turn.is_empty() {
            let params = json!({"threadId":b.chats[i].thread,"turnId":run.turn});
            self.request(Request::Interrupt, "turn/interrupt", params);
        }
    }
    fn finish(&mut self, b: &mut Book, i: usize, completed: bool) {
        self.questions.retain(|q| q.chat != i);
        self.runs.remove(&i);
        b.chats[i].finish(completed);
    }
    pub fn answer(&mut self, chat: usize, answer: &str) -> bool {
        if answer.trim().is_empty() {
            return false;
        }
        let Some(i) = self.questions.iter().position(|q| q.chat == chat) else {
            return false;
        };
        let q = &mut self.questions[i];
        q.answers[&q.field] = json!({"answers":[answer]});
        if !q.next() {
            let q = self.questions.remove(i);
            self.outbox
                .push(json!({"id":q.request,"result":{"answers":q.answers}}));
        }
        true
    }
    fn response(&mut self, b: &mut Book, kind: Request, v: &Value) {
        if let Some(err) = v.get("error") {
            self.error = Some(text(err, "message"));
            match kind {
                Request::Thread(i) | Request::Turn(i) => self.finish(b, i, false),
                // A late interrupt acknowledgement must never end a newer turn.
                Request::Interrupt => (),
                Request::Models => self.catalog.clear(),
                Request::Login => self.status = Status::SignedOut,
                _ => self.status = Status::Offline,
            }
            return;
        }
        let r = &v["result"];
        match kind {
            Request::Init => {
                self.outbox.push(json!({"method":"initialized"}));
                self.account();
            }
            Request::Account => {
                if r["account"]["type"] == "chatgpt" {
                    self.status = Status::Ready;
                    self.refresh();
                } else {
                    self.status = Status::SignedOut;
                    self.models.clear();
                }
            }
            Request::Logout => {
                self.status = Status::SignedOut;
                self.models.clear();
                self.loaded.clear();
                for chat in b.chats.iter_mut().filter(|c| c.provider == Provider::Codex) {
                    chat.thread = None
                }
            }
            Request::Login => {
                if let Some(url) = r["authUrl"]
                    .as_str()
                    .filter(|url| url.starts_with("https://auth.openai.com/"))
                {
                    self.login_url = Some(url.into());
                } else {
                    self.status = Status::SignedOut
                }
            }
            Request::Models => {
                self.catalog
                    .extend(items(&r["data"]).filter_map(Model::parse));
                if r["nextCursor"].as_str().is_some_and(|c| !c.is_empty()) {
                    self.models_page(r["nextCursor"].clone());
                } else {
                    self.models = std::mem::take(&mut self.catalog)
                }
            }
            Request::Thread(i) => {
                let id = text(&r["thread"], "id");
                if id.is_empty() || self.runs.get(&i).is_none_or(|run| run.stopping) {
                    self.finish(b, i, false);
                    return;
                }
                self.loaded.insert(id.clone());
                b.chats[i].thread = Some(id);
                self.turn(b, i);
            }
            Request::Turn(i) => {
                if let Some(run) = self.runs.get_mut(&i) {
                    run.turn = text(&r["turn"], "id");
                    if run.turn.is_empty() {
                        self.finish(b, i, false);
                    } else if run.stopping {
                        self.stop(b, i)
                    }
                }
            }
            Request::Interrupt => {}
        }
    }

    pub fn receive(&mut self, b: &mut Book, v: &Value) {
        if v.get("method").is_none() {
            if let Some(kind) = v["id"].as_u64().and_then(|id| self.pending.remove(&id)) {
                self.response(b, kind, v);
            }
            return;
        }
        let method = text(v, "method");
        let p = &v["params"];
        if method == "account/login/completed" {
            if p["success"] != true {
                self.error = Some(text(p, "error"))
            }
            self.account();
            return;
        }
        if method == "serverRequest/resolved" {
            self.questions.retain(|q| q.request != p["requestId"]);
            return;
        }
        let index = b.chats.iter().position(|c| {
            c.provider == Provider::Codex
                && c.running
                && c.thread.is_some()
                && c.thread.as_deref() == p["threadId"].as_str()
        });
        if let Some(id) = v.get("id") {
            if method == "item/tool/requestUserInput"
                && let Some(i) = index
                && let Some(run) = self.runs.get(&i)
                && !run.stopping
                && !run.turn.is_empty()
                && run.turn == p["turnId"]
                && !items(&p["questions"]).any(|q| q["isSecret"] == true)
            {
                if self.questions.iter().any(|q| q.request == *id) {
                    return;
                }
                let mut q = Question {
                    chat: i,
                    draft: String::new(),
                    request: id.clone(),
                    remaining: items(&p["questions"]).cloned().collect(),
                    answers: json!({}),
                    prompt: String::new(),
                    field: String::new(),
                    choices: vec![],
                };
                q.remaining.reverse();
                if q.next() {
                    self.questions.push(q);
                    return;
                }
            }
            // Never grant escalation, network access or writes from a read-only chat.
            let reply = match method.as_str() {
                "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
                    json!({"id":id,"result":{"decision":"decline"}})
                }
                "item/permissions/requestApproval" => {
                    json!({"id":id,"result":{"permissions":{},"scope":"turn"}})
                }
                _ => json!({"id":id,"error":{"code":-32601,"message":"Unsupported request"}}),
            };
            self.outbox.push(reply);
            return;
        }
        let Some(i) = index else { return };
        let Some(run) = self.runs.get_mut(&i) else {
            return;
        };
        if method == "turn/completed" {
            if run.turn != p["turn"]["id"] {
                return;
            }
            let completed = !run.stopping && p["turn"]["status"] == "completed";
            if !completed && !run.stopping {
                self.error = p["turn"]["error"]["message"].as_str().map(str::to_owned)
            }
            self.finish(b, i, completed);
            return;
        }
        if run.stopping || run.turn != p["turnId"] {
            return;
        }
        let Some(message) = b.chats[i].messages.last_mut() else {
            return;
        };
        let (item, part, replace) = match method.as_str() {
            "item/agentMessage/delta" => (text(p, "itemId"), text(p, "delta"), false),
            "item/completed" if p["item"]["type"] == "agentMessage" => {
                (text(&p["item"], "id"), text(&p["item"], "text"), true)
            }
            _ => return,
        };
        if run.item != item {
            if !message.answer.is_empty() {
                message.answer.push_str("\n\n")
            }
            run.item = item;
            run.offset = message.answer.len();
        }
        if replace {
            message.answer.truncate(run.offset)
        }
        message.answer.push_str(&part);
    }
}
