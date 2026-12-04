use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;

struct Turn {
    key: String,
    author: Author,
    paths: HashSet<PathBuf>,
}

#[derive(Default)]
pub struct TurnFiles {
    running: Mutex<Vec<Turn>>,
    changed: Condvar,
}

impl TurnFiles {
    pub fn begin(&self, turn: &str, chat: &str, asker: Option<PersonId>) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.iter().all(|t| t.key != turn) {
            running.push(Turn {
                key: turn.into(),
                author: Author::Claude {
                    chat: chat.into(),
                    turn: turn.into(),
                    asker,
                },
                paths: HashSet::new(),
            });
        }
    }

    pub fn named(&self, turn: &str, path: &Path) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(t) = running.iter_mut().find(|t| t.key == turn) {
            t.paths.insert(path.into());
            self.changed.notify_all();
        }
    }

    pub fn end(&self, turn: &str) {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|t| t.key != turn);
        self.changed.notify_all();
    }

    pub fn author_for(&self, path: &Path) -> Author {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        named_author(&running, path).unwrap_or(Author::Repository)
    }

    pub(super) fn wait_for(&self, path: &Path, timeout: Duration) -> Author {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let (running, _) = self
            .changed
            .wait_timeout_while(running, timeout, |turns| {
                !turns.is_empty() && named_author(turns, path).is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        named_author(&running, path).unwrap_or(Author::Repository)
    }
}

fn named_author(running: &[Turn], path: &Path) -> Option<Author> {
    running
        .iter()
        .rev()
        .find(|t| t.paths.contains(path))
        .map(|t| t.author.clone())
}
