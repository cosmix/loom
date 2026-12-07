//! The transcript mapper: transcript records to chat model items, incrementally.
//!
//! Turn placement follows the transcript's own order, because the hooks that open and close
//! turns race the transcript: Claude Code can write a turn's last assistant records after its
//! Stop hook ran, and the bridge may read them after it applied that Stop, or after the next
//! prompt opened a turn. The rules:
//!
//! - A record joins the turn that already holds its `message.id` (a tool result, the turn of
//!   its tool call).
//! - A prompt record (what a person or the bridge submitted) joins the open turn, else opens
//!   one implicitly, and becomes the anchor: the turn the transcript is in. A record of work
//!   Claude Code starts itself (a task notification) keeps the open turn as the anchor, and
//!   clears it when no turn is open.
//! - Any other main record stamped no later than the anchor turn's end is a late record of
//!   that turn and joins it, closed or not, whatever turn is open now (`record_turn`). A
//!   later record joins the open turn, else opens one implicitly, and moves the anchor.
//! - `begin_turn` adopts an open implicit turn only when no record in it predates the turn's
//!   start: one opened by the prompt's own record or by work Claude Code started itself.
//!   An implicit turn holding older records (a session resumed mid-turn, records with no
//!   prompt before them) is closed, and the prompt starts its own turn.

mod commands;
#[cfg(test)]
mod commands_contract_tests;
mod content;
mod done_fence;
pub mod notification;
#[cfg(test)]
mod notification_contract_tests;
mod opening;
#[cfg(test)]
mod opening_contract_tests;
#[cfg(test)]
mod paste_contract_tests;
mod records;
#[cfg(test)]
mod stop_contract_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_commands;
#[cfg(test)]
mod tests_late;
#[cfg(test)]
mod tests_opening;
#[cfg(test)]
mod tests_server;
#[cfg(test)]
mod tests_user_records;
mod tools;
mod turns;
mod usage;
mod user_record;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub use commands::CommandMark;
pub(crate) use records::{bounded_id, cap_chars, LINE_CHARS};
pub(crate) use user_record::BACKGROUND_TAGS;

use chrono::{DateTime, Utc};

use self::notification::BackgroundEvidence;
use self::records::{item_id, Kind};
use self::usage::MessageUsage;
use crate::plan_session::input::match_key;
use crate::plan_session::model::{ChatDelta, Item, NoticeKind, Origin, Turn};

/// What one ingested line produced.
#[derive(Debug, Default)]
pub struct Ingest {
    pub deltas: Vec<ChatDelta>,
    pub marks: Vec<RecordMark>,
}

/// What the bridge feeds the state machine, in record order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordMark {
    /// Any main assistant or tool record.
    Main {
        at: DateTime<Utc>,
    },
    Interrupted {
        at: DateTime<Utc>,
    },
    AgentsKilled {
        at: DateTime<Utc>,
    },
    /// A `<task-notification>` (or origin `task-notification`) user record.
    SelfStartedTurn {
        at: DateTime<Utc>,
    },
    CompactBoundary {
        at: DateTime<Utc>,
    },
    /// The match key ([`match_key`]) of the user text, attachments excluded, for delivery matching.
    HumanUser {
        at: DateTime<Utc>,
        text: String,
    },
    /// A main record's evidence about a background task; it follows the record's other marks.
    Background {
        at: DateTime<Utc>,
        evidence: BackgroundEvidence,
    },
    /// A slash command's own record: what ran, its output, a fork launch or an unknown name.
    Command(CommandMark),
}

#[derive(Clone, Copy)]
struct Subagent<'a> {
    agent_id: &'a str,
    spawned_by: Option<&'a str>,
}

#[derive(Default)]
struct TurnState {
    usage: MessageUsage,
    by_tool: BTreeSet<String>,
    /// Opened by a record or a server item, not yet adopted by `begin_turn`.
    implicit: bool,
    /// Validated before display truncation; replaced by every main assistant text item.
    done_fence: Option<Result<bool, &'static str>>,
    /// The time of the evidence that closed the turn (a Stop, an interrupt, the next turn).
    ended_at: Option<DateTime<Utc>>,
    /// The earliest stamp of a main record placed by `record_turn` (no prompt record).
    first_record: Option<DateTime<Utc>>,
}

/// Maps one session's transcripts into turns and the deltas that publish them.
pub struct Mapper {
    root: PathBuf,
    turns: Vec<Turn>,
    state: Vec<TurnState>,
    open: Option<usize>,
    /// The turn of the latest main record placed by position: where a late record belongs.
    anchor: Option<usize>,
    /// Record uuids seen, main and subagent alike.
    seen: HashSet<String>,
    /// `message.id` to the turn that counts its usage.
    messages: HashMap<String, usize>,
    /// `tool_use_id` to the turn and id of its tool item.
    tools: HashMap<String, (usize, String)>,
    /// `tool_use_id` of a main `Agent`, `Task` or `Bash` call without its result yet, to the
    /// call's description: the label of the task its result launches.
    descriptions: HashMap<String, String>,
    /// Thinking items waiting for the next main record's timestamp.
    thinking: Vec<(usize, String, DateTime<Utc>)>,
    opening: Option<Option<Origin>>,
    closing: Option<String>,
    last_main: Option<DateTime<Utc>>,
    #[cfg(test)]
    last_interrupt: Option<DateTime<Utc>>,
}

impl Mapper {
    pub fn new(project_root: PathBuf) -> Self {
        Self {
            root: project_root,
            turns: Vec::new(),
            state: Vec::new(),
            open: None,
            anchor: None,
            seen: HashSet::new(),
            messages: HashMap::new(),
            tools: HashMap::new(),
            descriptions: HashMap::new(),
            thinking: Vec::new(),
            opening: None,
            closing: None,
            last_main: None,
            #[cfg(test)]
            last_interrupt: None,
        }
    }

    /// The origin of the next human user record.
    pub fn expect_opening(&mut self, origin: Option<Origin>) {
        self.opening = Some(origin);
    }

    /// A human record whose match key equals that of `text` is `Origin::Closing`.
    pub fn expect_closing(&mut self, text: String) {
        self.closing = Some(match_key(&text));
    }

    /// Opens turn `t<n>` at `at` (a prompt, or work Claude Code started itself), or adopts the
    /// implicit turn the prompt's own records opened first; returns its id. Never opens two
    /// turns for one prompt, and never adopts records from before `at`.
    pub fn begin_turn(&mut self, at: DateTime<Utc>) -> (String, Vec<ChatDelta>) {
        let mut deltas = Vec::new();
        if let Some(turn) = self.open {
            let state = &mut self.state[turn];
            if state.implicit && state.first_record.is_none_or(|first| first >= at) {
                state.implicit = false;
                return (self.turns[turn].id.clone(), deltas);
            }
            self.close(turn, Some(at), &mut deltas);
        }
        let turn = self.open_new(at, false, &mut deltas);
        (self.turns[turn].id.clone(), deltas)
    }

    /// Closes the open turn at `at`, the Stop's time; nothing when no turn is open. Records the
    /// transcript holds before the Stop still join the turn when they are read later.
    pub fn end_turn(&mut self, at: Option<DateTime<Utc>>) -> Vec<ChatDelta> {
        let mut deltas = Vec::new();
        if let Some(turn) = self.open {
            self.close(turn, at, &mut deltas);
        }
        deltas
    }

    /// One complete line of the main transcript.
    pub fn ingest_main(&mut self, line: &str) -> Ingest {
        self.ingest(line, None)
    }

    /// One complete line of subagent `agent_id`'s transcript; `spawned_by` is the spawning
    /// tool call's `tool_use_id`.
    pub fn ingest_subagent(
        &mut self,
        agent_id: &str,
        spawned_by: Option<&str>,
        line: &str,
    ) -> Ingest {
        let agent_id = cap_chars(agent_id, records::ID_CHARS);
        let sub = Subagent {
            agent_id: &agent_id,
            spawned_by,
        };
        self.ingest(line, Some(sub))
    }

    /// Adds a record's usage to the open turn; produces no item.
    pub fn ingest_tokens_only(&mut self, line: &str) -> Vec<ChatDelta> {
        let mut deltas = Vec::new();
        if let (Some(turn), Some((message_id, usage))) = (self.open, records::usage_of(line)) {
            self.add_usage(turn, &message_id, &usage, &mut deltas);
        }
        deltas
    }

    /// Adds a server item (permission card, "sent" user item, notice) to the open turn; an id
    /// already present is replaced instead.
    pub fn add_server_item(&mut self, item: Item) -> Vec<ChatDelta> {
        if self.find(item_id(&item)).is_some() {
            return self.replace_server_item(item);
        }
        let mut deltas = Vec::new();
        let turn = self.turn_for(None, &mut deltas);
        self.push_item(turn, item, &mut deltas);
        deltas
    }

    /// Replaces the item with this id in whichever turn holds it.
    pub fn replace_server_item(&mut self, item: Item) -> Vec<ChatDelta> {
        let Some((turn, at)) = self.find(item_id(&item)) else {
            return Vec::new();
        };
        self.turns[turn].items[at] = item.clone();
        let turn_id = self.turns[turn].id.clone();
        vec![ChatDelta::ItemReplaced { turn_id, item }]
    }

    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    #[cfg(test)]
    pub(crate) fn open_turn(&self) -> Option<&str> {
        self.open.map(|turn| self.turns[turn].id.as_str())
    }

    pub fn last_main_record_at(&self) -> Option<DateTime<Utc>> {
        self.last_main
    }

    /// An interrupt record stamped after `at` was seen.
    #[cfg(test)]
    pub(crate) fn interrupted_since(&self, at: DateTime<Utc>) -> bool {
        self.last_interrupt.is_some_and(|seen| seen > at)
    }

    /// The paths under `doc/` the turn's tool results changed, repo-relative.
    pub fn changed_by_tool(&self, turn_id: &str) -> Vec<String> {
        let turn = self.turns.iter().position(|turn| turn.id == turn_id);
        turn.map(|turn| self.state[turn].by_tool.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn ingest(&mut self, line: &str, sub: Option<Subagent<'_>>) -> Ingest {
        let mut out = Ingest::default();
        let Some(record) = records::parse(line) else {
            return out;
        };
        if !self.seen.insert(record.uuid.clone()) {
            return out;
        }
        let (uuid, at) = (record.uuid.as_str(), record.at);
        match sub {
            None => {
                if let Some(at) = at {
                    self.fill_thinking(at, &mut out.deltas);
                }
                // Labelled before the result completes its row and forgets the description.
                let evidence = record
                    .evidence
                    .map(|evidence| evidence.labelled(|call| self.descriptions.get(call).cloned()));
                self.apply_main(uuid, at, record.kind, &mut out);
                if let (Some(at), Some(evidence)) = (at, evidence) {
                    out.marks.push(RecordMark::Background { at, evidence });
                }
            }
            // A subagent's own launches and notifications stay inside it.
            Some(sub) => self.apply_subagent(uuid, at, record.kind, sub, &mut out),
        }
        out
    }

    fn apply_main(&mut self, uuid: &str, at: Option<DateTime<Utc>>, kind: Kind, out: &mut Ingest) {
        let mark = |out: &mut Ingest, make: fn(DateTime<Utc>) -> RecordMark| {
            out.marks.extend(at.map(make));
        };
        match kind {
            Kind::Assistant(message) => {
                self.main_mark(at, out);
                self.assistant(uuid, at, message, None, &mut out.deltas);
            }
            Kind::ToolResults {
                results,
                tool_use_result,
                interrupted,
            } => {
                self.main_mark(at, out);
                self.tool_results(results, &tool_use_result, &mut out.deltas);
                if interrupted {
                    self.interrupt(uuid, at, out);
                }
            }
            Kind::Interrupt => self.interrupt(uuid, at, out),
            Kind::Human(text) => self.human(uuid, at, &text, out),
            Kind::SelfStarted => {
                // Work Claude Code starts itself: inside an open turn it belongs to that turn;
                // with none open, what follows belongs to the turn it opens.
                self.anchor = self.open;
                mark(out, |at| RecordMark::SelfStartedTurn { at });
            }
            Kind::TurnDuration(ms) => self.turn_duration(ms, &mut out.deltas),
            Kind::Compacted => {
                let text = "Context compacted".to_owned();
                self.notice(uuid, at, NoticeKind::Compacted, text, &mut out.deltas);
                mark(out, |at| RecordMark::CompactBoundary { at });
            }
            Kind::AgentsKilled => mark(out, |at| RecordMark::AgentsKilled { at }),
            Kind::ApiError(text) => {
                self.notice(uuid, at, NoticeKind::ApiError, text, &mut out.deltas);
            }
            Kind::Command(record) => self.command(uuid, at, record, out),
            Kind::Skipped => {}
        }
    }

    /// Subagent records show only their tool rows; text, thinking and prompts produce nothing.
    fn apply_subagent(
        &mut self,
        uuid: &str,
        at: Option<DateTime<Utc>>,
        kind: Kind,
        sub: Subagent<'_>,
        out: &mut Ingest,
    ) {
        match kind {
            Kind::Assistant(message) => {
                self.assistant(uuid, at, message, Some(sub), &mut out.deltas);
            }
            Kind::ToolResults {
                results,
                tool_use_result,
                ..
            } => self.tool_results(results, &tool_use_result, &mut out.deltas),
            _ => {}
        }
    }

    fn main_mark(&mut self, at: Option<DateTime<Utc>>, out: &mut Ingest) {
        if let Some(at) = at {
            self.last_main = self.last_main.max(Some(at));
            out.marks.push(RecordMark::Main { at });
        }
    }
}
