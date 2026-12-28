//! Shortcnt-owned conversations. No provider history, credentials or RPC handles
//! are imported into this file.
pub mod codex;

use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    #[serde(default)]
    pub propose: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Message {
    pub question: String,
    pub answer: String,
    #[serde(default)]
    pub interrupted: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    pub project: Option<PathBuf>,
    pub draft: String,
    pub messages: Vec<Message>,
    pub selected: usize,
    pub thread: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub fast: bool,
    pub ask: bool,
    #[serde(skip)]
    pub running: bool,
}

impl Chat {
    pub fn current(&self) -> Option<&Message> {
        self.messages.get(self.selected)
    }
    pub fn empty(&self) -> bool {
        self.messages.is_empty() && self.draft.is_empty() && self.thread.is_none()
    }
    pub fn submit(&mut self) -> Option<String> {
        if self.running || self.draft.trim().is_empty() {
            return None;
        }
        let question = std::mem::take(&mut self.draft);
        self.selected = self.messages.len();
        self.messages.push(Message {
            question: question.clone(),
            answer: String::new(),
            interrupted: true,
        });
        self.running = true;
        Some(question)
    }
    pub fn finish(&mut self, completed: bool) {
        if self.running
            && let Some(message) = self.messages.last_mut()
        {
            message.interrupted = !completed;
        }
        self.running = false;
    }
    pub fn change_model(&mut self, model: &codex::Model) {
        self.model = Some(model.id.clone());
        self.effort = model.default_effort.clone();
        self.fast = false;
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Book {
    pub chats: Vec<Chat>,
    pub active: usize,
    pub projects: Vec<Project>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            chats: vec![Chat::default()],
            active: 0,
            projects: vec![],
        }
    }
}

impl Book {
    pub fn load(path: &Path) -> io::Result<Self> {
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut book: Self = serde_json::from_slice(&data).map_err(io::Error::other)?;
        if book.chats.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "No chats"));
        }
        book.active = book.active.min(book.chats.len() - 1);
        for chat in &mut book.chats {
            chat.selected = chat.selected.min(chat.messages.len().saturating_sub(1));
        }
        Ok(book)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(self).map_err(io::Error::other)?)?;
        fs::rename(tmp, path)
    }
    pub fn chat(&self) -> &Chat {
        &self.chats[self.active]
    }
    pub fn chat_mut(&mut self) -> &mut Chat {
        &mut self.chats[self.active]
    }
    pub fn project(&self) -> Option<&Project> {
        self.projects
            .iter()
            .find(|p| Some(&p.path) == self.chat().project.as_ref())
    }
    pub fn navigate(&mut self, horizontal: bool, delta: isize) -> bool {
        let (pos, len) = if horizontal {
            (self.active, self.chats.len())
        } else {
            (self.chat().selected, self.chat().messages.len())
        };
        let Some(i) = pos.checked_add_signed(delta).filter(|&i| i < len) else {
            return false;
        };
        if horizontal {
            self.active = i
        } else {
            self.chat_mut().selected = i
        }
        true
    }
    pub fn new_chat(&mut self) {
        let project = self.chat().project.clone();
        if let Some(i) = self
            .chats
            .iter()
            .rposition(|c| c.project == project && c.empty())
        {
            self.active = i;
            return;
        }
        let c = self.chat();
        self.chats.push(Chat {
            project,
            model: c.model.clone(),
            effort: c.effort.clone(),
            fast: c.fast,
            ask: c.ask,
            ..Default::default()
        });
        self.active = self.chats.len() - 1;
    }
    pub fn switch_project(&mut self, project: Option<PathBuf>) {
        if self.chat().project == project {
            return;
        }
        // Never send an existing provider thread to a different directory.
        let draft = std::mem::take(&mut self.chat_mut().draft);
        if let Some(i) = self
            .chats
            .iter()
            .rposition(|c| c.project == project && (draft.is_empty() || c.empty()))
        {
            self.active = i;
        } else {
            self.new_chat();
            self.chat_mut().project = project;
        }
        if !draft.is_empty() {
            self.chat_mut().draft = draft
        }
    }
    pub fn remove_project(&mut self, index: usize) {
        let removed = self.projects.remove(index);
        for chat in &mut self.chats {
            if chat.project.as_ref() == Some(&removed.path) {
                chat.project = None;
                chat.thread = None;
            }
        }
    }
}

// A command is only recognized at a word boundary at the end of the draft.
pub fn command(draft: &str) -> Option<(usize, char, &str)> {
    let start = draft
        .rfind(char::is_whitespace)
        .map_or(0, |i| i + draft[i..].chars().next().unwrap().len_utf8());
    let token = &draft[start..];
    let prefix = token.chars().next()?;
    if matches!(prefix, '@' | '/') && token[1..].chars().all(char::is_alphabetic) {
        Some((start, prefix, &token[1..]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_restores_history_and_drafts_but_never_a_running_task() {
        let path = std::env::temp_dir().join(format!("shortcnt-book-{}.json", std::process::id()));
        let mut b = Book::default();
        b.chat_mut().draft = "First".into();
        b.chat_mut().submit().unwrap();
        b.save(&path).unwrap();
        b.new_chat();
        b.chat_mut().draft = "Unsent".into();
        b.save(&path).unwrap();
        let mut loaded = Book::load(&path).unwrap();
        assert_eq!(loaded.chat().draft, "Unsent");
        assert!(loaded.navigate(true, -1));
        assert!(!loaded.chat().running);
        assert!(loaded.chat().current().unwrap().interrupted);
        assert_eq!(loaded.chat().current().unwrap().question, "First");
        fs::write(&path, b"invalid").unwrap();
        assert!(Book::load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn navigating_while_waiting_keeps_question_and_drafts() {
        let mut b = Book::default();
        for (index, q) in ["first", "second"].into_iter().enumerate() {
            b.chat_mut().draft = q.into();
            b.chat_mut().submit().unwrap();
            if index == 0 {
                b.chat_mut().finish(true)
            }
        }
        assert!(b.navigate(false, -1));
        assert!(!b.navigate(false, -1));
        b.chat_mut().draft = "saved".into();
        b.new_chat();
        b.chat_mut().draft = "different".into();
        b.chats[0].finish(true);
        assert!(b.navigate(true, -1));
        assert_eq!(b.chat().current().unwrap().question, "first");
        assert_eq!(b.chat().draft, "saved");
        assert!(b.navigate(false, 1));
        assert!(!b.chat().current().unwrap().interrupted);
        assert!(!b.navigate(false, 1));
    }
    #[test]
    fn projects_never_share_threads_or_overwrite_drafts() {
        let mut b = Book::default();
        b.chat_mut().thread = Some("original".into());
        b.chat_mut().draft = "move".into();
        b.switch_project(Some("new".into()));
        assert!(b.chat().thread.is_none());
        assert_eq!(b.chat().draft, "move");
        b.switch_project(None);
        assert_eq!(b.chats[0].thread.as_deref(), Some("original"));
        assert!(b.chat().thread.is_none());
    }
    #[test]
    fn command_does_not_capture_email_or_file_path() {
        assert_eq!(command(""), None);
        assert_eq!(command("texto @nu"), Some((6, '@', "nu")));
        assert_eq!(command(" /"), Some((1, '/', "")));
        assert!(command("a@ejemplo").is_none());
        assert!(command("c:/src").is_none());
    }
}
