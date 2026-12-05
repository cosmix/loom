use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;

#[derive(Default)]
struct Running {
    authors: HashMap<String, Author>,
    // Each path's running turns, in the order they last named it.
    named: HashMap<PathBuf, Vec<String>>,
}

impl Running {
    fn author_for(&self, path: &Path) -> Author {
        self.named
            .get(path)
            .and_then(|names| names.last())
            .and_then(|key| self.authors.get(key))
            .cloned()
            .unwrap_or(Author::Repository)
    }
}

#[derive(Default)]
pub struct TurnFiles {
    running: Mutex<Running>,
    changed: Condvar,
}

impl TurnFiles {
    pub fn begin(&self, turn: &str, chat: &str, asker: Option<PersonId>) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running
            .authors
            .entry(turn.into())
            .or_insert_with(|| Author::Claude {
                chat: chat.into(),
                turn: turn.into(),
                asker,
            });
    }

    pub fn named(&self, turn: &str, path: &Path) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.authors.contains_key(turn) {
            let names = running.named.entry(path.into()).or_default();
            names.retain(|key| key != turn);
            names.push(turn.into());
            self.changed.notify_all();
        }
    }

    pub fn end(&self, turn: &str) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.authors.remove(turn);
        running.named.retain(|_, names| {
            names.retain(|key| key != turn);
            !names.is_empty()
        });
        self.changed.notify_all();
    }

    pub fn author_for(&self, path: &Path) -> Author {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.author_for(path)
    }

    pub(super) fn wait_for(&self, path: &Path, timeout: Duration) -> Author {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let (running, _) = self
            .changed
            .wait_timeout_while(running, timeout, |turns| {
                !turns.authors.is_empty() && !turns.named.contains_key(path)
            })
            .unwrap_or_else(PoisonError::into_inner);
        running.author_for(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_attribute_shared_path_to_latest_naming_turn() {
        let turns = TurnFiles::default();
        let path = Path::new("product/shared.md");
        let other = Path::new("product/other.md");
        let claude = |session: &str| Author::Claude {
            chat: session.into(),
            turn: format!("{session}/1"),
            asker: None,
        };
        turns.begin("a/1", "a", None);
        turns.begin("b/1", "b", None);
        for path in [path, other] {
            turns.named("a/1", path);
            turns.named("b/1", path);
            assert_eq!(turns.author_for(path), claude("b"));
        }
        turns.named("a/1", path);
        assert_eq!(turns.author_for(path), claude("a"));
        assert_eq!(turns.author_for(other), claude("b"));
        turns.end("a/1");
        assert_eq!(turns.author_for(path), claude("b"));
        turns.end("b/1");
        assert_eq!(turns.author_for(path), Author::Repository);
    }
}
