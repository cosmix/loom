//! Background tasks and token figures, retained for replay by session id.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::frame;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::bridge::background::BackgroundTask;
use crate::tokens::AgentFlow;

pub(super) type Emit<'a> = &'a dyn Fn(&PlanMessage);
type Passes = Vec<(String, Vec<AgentFlow>)>;

#[derive(Default)]
pub(in crate::plan_server) struct Board {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Table {
    tasks: Vec<BackgroundTask>,
    last: Option<PlanMessage>,
}

#[derive(Default)]
struct Inner {
    sessions: BTreeMap<String, Table>,
    passes: Passes,
    pending: VecDeque<PlanMessage>,
    publishing: bool,
}

impl Board {
    /// Solo replaces the previous chat as soon as the next one publishes.
    pub(super) fn tasks(&self, session: &str, tasks: Vec<BackgroundTask>, emit: Emit<'_>) {
        self.update(emit, |inner| {
            let replaced = inner
                .sessions
                .keys()
                .find(|id| id.as_str() != session)
                .cloned();
            if let Some(old) = replaced {
                inner.end(&old);
            }
            inner.set_tasks(session, tasks);
        });
    }

    pub(super) fn session_tasks(&self, session: &str, tasks: Vec<BackgroundTask>, emit: Emit<'_>) {
        self.update(emit, |inner| inner.set_tasks(session, tasks));
    }

    pub(super) fn ended(&self, session: &str, emit: Emit<'_>) {
        self.update(emit, |inner| inner.end(session));
    }

    pub(super) fn flows(&self, passes: Passes, emit: Emit<'_>) {
        self.update(emit, |inner| {
            inner.passes = passes;
            for (id, table) in &mut inner.sessions {
                table.changed(id, &inner.passes, &mut inner.pending);
            }
        });
    }

    pub(super) fn snapshots(&self) -> Vec<PlanMessage> {
        self.lock()
            .sessions
            .values()
            .filter_map(|table| table.last.clone())
            .collect()
    }

    #[cfg(test)]
    pub(super) fn replay(&self) -> Option<PlanMessage> {
        self.snapshots().into_iter().next()
    }

    /// Keep token and bridge updates ordered while the hub resolves access outside the lock.
    fn update(&self, emit: Emit<'_>, change: impl FnOnce(&mut Inner)) {
        let mut inner = self.lock();
        change(&mut inner);
        if inner.publishing {
            return;
        }
        inner.publishing = true;
        while let Some(frame) = inner.pending.pop_front() {
            drop(inner);
            emit(&frame);
            inner = self.lock();
        }
        inner.publishing = false;
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inner {
    fn set_tasks(&mut self, id: &str, tasks: Vec<BackgroundTask>) {
        let table = self.sessions.entry(id.to_owned()).or_default();
        table.tasks = tasks;
        table.changed(id, &self.passes, &mut self.pending);
    }

    fn end(&mut self, id: &str) {
        if self.sessions.remove(id).is_some() {
            self.pending.push_back(frame(id, &[], &[]));
        }
    }
}

impl Table {
    fn changed(&mut self, id: &str, passes: &Passes, pending: &mut VecDeque<PlanMessage>) {
        let flows = passes
            .iter()
            .find(|(group, _)| group == id)
            .map_or(&[][..], |(_, flows)| flows.as_slice());
        let next = frame(id, &self.tasks, flows);
        if self
            .last
            .as_ref()
            .map_or(self.tasks.is_empty(), |last| *last == next)
        {
            return;
        }
        self.last = Some(next.clone());
        pending.push_back(next);
    }
}
