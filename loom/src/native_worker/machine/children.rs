//! Subagent threads of a Codex worker (NS5, NS8, NS9).
use std::collections::{btree_map::Entry, BTreeMap};

use serde_json::Value;

use super::Action;
use crate::native_worker::model::NativeEvent;
use crate::native_worker::protocol::wire::{parse_notification, Notification};

pub const MAX_CHILD_ID_BYTES: usize = 128;
pub const MAX_CHILD_TITLE_BYTES: usize = 120;

/// `raw` when it can name a child: 1 to 128 bytes of ASCII letters, digits
/// and `-_.:`. Never cut: a cut id names another thread. Real.
pub fn child_id(raw: &str) -> Option<String> {
    let valid = !raw.is_empty()
        && raw.len() <= MAX_CHILD_ID_BYTES
        && raw
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte));
    valid.then(|| raw.to_owned())
}

/// `raw` without control characters, trimmed, cut to 120 bytes at a char
/// boundary; `None` when empty. Real.
pub fn child_title(raw: &str) -> Option<String> {
    let clean: String = raw.chars().filter(|ch| !ch.is_control()).collect();
    let mut title = clean.trim().to_owned();
    title.truncate(title.floor_char_boundary(MAX_CHILD_TITLE_BYTES));
    let title = title.trim_end().to_owned();
    (!title.is_empty()).then_some(title)
}

#[derive(Debug, Default)]
pub(super) struct Children {
    threads: BTreeMap<String, ChildThread>,
}

/// What the stream showed of a child so far.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::native_worker) enum ChildRun {
    /// Named, never seen running: it may be. Journaled as not live, not as ended.
    #[default]
    Announced,
    Running,
    Ended,
}

#[derive(Debug, Default)]
struct ChildThread {
    run: ChildRun,
    turn: Option<String>,
    title: Option<String>,
    parent: Option<String>,
}

impl ChildThread {
    fn event(&self, id: String) -> Action {
        Action::Persist(NativeEvent::Child {
            id,
            title: self.title.clone(),
            parent: self.parent.clone(),
            live: self.run == ChildRun::Running,
        })
    }
}

impl Children {
    /// Actions for a notification naming a thread other than `parent`;
    /// `None` hands it to the reducer's own arms.
    pub(super) fn on_notification(
        &mut self,
        parent: Option<&str>,
        method: &str,
        params: &Value,
        classify: fn(Option<&str>, &str) -> bool,
    ) -> Option<Vec<Action>> {
        let parent = parent?;
        let pointer = if method == "thread/started" {
            "/thread/id"
        } else {
            "/threadId"
        };
        let thread = params.pointer(pointer)?.as_str()?;
        if thread == parent {
            return None;
        }
        let Some(id) = child_id(thread) else {
            return Some(Vec::new());
        };
        if method == "thread/started" {
            return Some(self.thread_started(id, parent, params));
        }
        Some(match parse_notification(method, params) {
            Notification::TurnStarted { turn_id, .. } => self.turn_started(id, turn_id),
            Notification::TurnCompleted { status, error, .. } => {
                self.turn_completed(id, &status, error.as_deref(), classify)
            }
            Notification::Error {
                message,
                will_retry,
                ..
            } if self.threads.contains_key(&id) && classify(None, &message) => {
                vec![Action::Persist(NativeEvent::Throttled { will_retry })]
            }
            _ => Vec::new(),
        })
    }

    /// (thread id, turn id) of every child turn running now.
    pub(super) fn live_turns(&self) -> Vec<(String, String)> {
        self.threads
            .iter()
            .filter(|(_, child)| child.run == ChildRun::Running)
            .filter_map(|(id, child)| child.turn.as_ref().map(|turn| (id.clone(), turn.clone())))
            .collect()
    }

    fn thread_started(&mut self, id: String, worker: &str, params: &Value) -> Vec<Action> {
        let title = [
            "/thread/name",
            "/thread/preview",
            "/thread/agentRole",
            "/thread/agentNickname",
        ]
        .into_iter()
        .filter_map(|pointer| params.pointer(pointer)?.as_str())
        .find(|value| !value.is_empty())
        .and_then(child_title);
        let parent = params
            .pointer("/thread/parentThreadId")
            .and_then(Value::as_str)
            .filter(|&parent| parent != worker && parent != id.as_str())
            .and_then(child_id);
        let child = match self.threads.entry(id.clone()) {
            Entry::Vacant(entry) => {
                let child = entry.insert(ChildThread {
                    title,
                    parent,
                    ..Default::default()
                });
                return vec![child.event(id)];
            }
            Entry::Occupied(entry) => entry.into_mut(),
        };
        let news_title = child.title.is_none() && title.is_some();
        let news_parent = child.parent.is_none() && parent.is_some();
        if !news_title && !news_parent {
            return Vec::new();
        }
        child.title = child.title.take().or(title);
        child.parent = child.parent.take().or(parent);
        // Held until the child's turn starts or ends: a second report that it is not
        // live would read as its end.
        if child.run == ChildRun::Announced {
            return Vec::new();
        }
        vec![child.event(id)]
    }

    fn turn_started(&mut self, id: String, turn_id: String) -> Vec<Action> {
        let child = self.threads.entry(id.clone()).or_default();
        child.turn = Some(turn_id);
        if std::mem::replace(&mut child.run, ChildRun::Running) == ChildRun::Running {
            return Vec::new();
        }
        vec![child.event(id)]
    }

    fn turn_completed(
        &mut self,
        id: String,
        status: &str,
        error: Option<&str>,
        classify: fn(Option<&str>, &str) -> bool,
    ) -> Vec<Action> {
        if !matches!(status, "completed" | "failed" | "interrupted") {
            return Vec::new();
        }
        let mut actions = Vec::new();
        if status == "failed" && error.is_some_and(|message| classify(None, message)) {
            actions.push(Action::Persist(NativeEvent::Throttled {
                will_retry: false,
            }));
        }
        actions.extend(self.end(id));
        actions
    }

    /// The reports that journal the end of the child `id`.
    fn end(&mut self, id: String) -> Vec<Action> {
        match self.threads.entry(id.clone()) {
            // An end never seen running is two reports: the announcement, then the end.
            Entry::Vacant(entry) => {
                let child = entry.insert(ChildThread {
                    run: ChildRun::Ended,
                    ..Default::default()
                });
                vec![child.event(id.clone()), child.event(id)]
            }
            Entry::Occupied(entry) => {
                let child = entry.into_mut();
                child.turn = None;
                if std::mem::replace(&mut child.run, ChildRun::Ended) == ChildRun::Ended {
                    return Vec::new();
                }
                vec![child.event(id)]
            }
        }
    }
}

#[cfg(test)]
#[path = "children_tests.rs"]
mod tests;
