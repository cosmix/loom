//! The teammates of an agent team. A `teammate_spawned` result launches one; its own transcript
//! says whether it works or waits for a message. Claude Code writes no end evidence for an
//! in-process teammate while its session runs, so a teammate ends only on a `TaskStop` result or
//! a notification naming it, or with the table.

use chrono::{DateTime, Utc};

use super::entry::{Facts, Rank};
use super::{BackgroundTasks, Change, TaskKind, TaskState};
use crate::plan_session::bridge::registry::AgentMeta;
use crate::plan_session::transcript::bounded_id;
use crate::plan_session::transcript::notification::BackgroundEvidence;

/// What a teammate's meta file and transcript said, kept whether or not its entry exists yet.
#[derive(Default)]
pub(super) struct MateFacts {
    /// The meta file's `description`.
    description: Option<String>,
    /// The newest time among its transcript lines.
    seen_at: Option<DateTime<Utc>>,
    /// Its newest line ended a turn: it waits for a message.
    idle: bool,
}

impl BackgroundTasks {
    /// A `TeammateLaunch` at `at`: the entry, labelled by its call's description, else by its
    /// name, which ranks below the meta's description (the call's own).
    pub(super) fn mate_spawned(
        &mut self,
        at: DateTime<Utc>,
        evidence: &BackgroundEvidence,
        change: &mut Change,
    ) {
        let BackgroundEvidence::TeammateLaunch {
            agent_id,
            tool_use_id,
            label,
            name,
            agent_type,
        } = evidence
        else {
            return;
        };
        let facts = Facts {
            label: label.as_deref(),
            tool_use_id: tool_use_id.as_deref(),
            agent_type: agent_type.as_deref(),
        };
        self.launch(
            agent_id,
            TaskKind::Teammate,
            at,
            &facts,
            Rank::Launch,
            change,
        );
        let named = Facts {
            label: name.as_deref(),
            ..Facts::default()
        };
        self.update(agent_id, None, change, |entry| {
            entry.fill(&named, Rank::List);
            false
        });
    }

    /// A teammate's meta file: the id is a teammate's for good, and an entry its `SubagentStart`
    /// made before the meta was read turns into the teammate's.
    pub(super) fn teammate_meta(&mut self, id: &str, meta: &AgentMeta, change: &mut Change) {
        let facts = self.teammates.entry(id.to_owned()).or_default();
        facts.description.clone_from(&meta.description);
        self.apply_mate(id, change);
    }

    /// New lines of teammate `agent_id`'s transcript: `working` is its state after them, `at`
    /// the newest line's time. They never create an entry: a recovery replays the teammate
    /// files after the clears in the spool.
    pub fn teammate(&mut self, agent_id: &str, working: bool, at: Option<DateTime<Utc>>) -> Change {
        let mut change = Change::default();
        let Some(id) = bounded_id(agent_id) else {
            return change;
        };
        let facts = self.teammates.entry(id.clone()).or_default();
        facts.idle = !working;
        facts.seen_at = facts.seen_at.max(at);
        self.apply_mate(&id, &mut change);
        change
    }

    /// The teammate's facts on its entry, when it has one.
    pub(super) fn apply_mate(&mut self, id: &str, change: &mut Change) {
        let Some(facts) = self.teammates.get(id) else {
            return;
        };
        let state = if facts.idle {
            TaskState::Idle
        } else {
            TaskState::Running
        };
        let (label, seen_at) = (facts.description.clone(), facts.seen_at);
        self.update(id, None, change, |entry| {
            entry.as_teammate(state);
            let facts = Facts {
                label: label.as_deref(),
                ..Facts::default()
            };
            entry.fill(&facts, Rank::Meta);
            if let Some(at) = seen_at {
                entry.touch(at);
            }
            false
        });
    }
}
