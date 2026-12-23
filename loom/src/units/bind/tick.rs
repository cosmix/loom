//! The steps of one `bind_starts` call: tokens, start rows, the grace and ends.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};

use super::{ends, BindReport, Binding, ClaudeEnd, UnboundStart, CLAIM_GRACE_SECS};
use crate::models::stage::Implementer;
use crate::subagent_lifecycle::claude_running::StartedWorker;
use crate::subagent_lifecycle::LifecycleIndex;
use crate::units::queue::{UnitQueue, UnitState, Worker};
use crate::units::token::{self, ClaimToken};

/// How far before its claim a start row may lie and still count as that claim's:
/// the row follows the claim, and the start hook writes whole seconds.
const CLOCK_ROUNDING_SECS: i64 = 2;

/// A claimed token of an admitted entry, with no start bound to it yet.
pub(super) struct Pending {
    token: ClaimToken,
    claimed_at: DateTime<Utc>,
}

pub(super) struct LiveTokens {
    pub(super) pending: Vec<Pending>,
    /// Tokens under `admitted/`: never claimed, or given back.
    offered: Vec<ClaimToken>,
    /// Claimed tokens of entries already started: the worker that names one is
    /// its worker, whenever it starts.
    started: Vec<ClaimToken>,
}

/// A start row no entry holds, with its prompt's first line where it can be read.
pub(super) struct OpenRow<'a> {
    worker: &'a StartedWorker,
    head: Option<String>,
}

impl OpenRow<'_> {
    /// Whether the row can be the start of a claim made at `claimed_at`: it
    /// follows the claim within the grace, or however late when its prompt
    /// cannot be read, since nothing then shows that it belongs elsewhere.
    fn explains(&self, agent_type: &str, claimed_at: DateTime<Utc>) -> bool {
        let after = self.worker.started - claimed_at;
        self.worker.agent_type == agent_type
            && after >= -Duration::seconds(CLOCK_ROUNDING_SECS)
            && (self.head.is_none() || after <= Duration::seconds(CLAIM_GRACE_SECS))
    }
}

/// The started entries whose worker is unbound.
pub(super) fn unbound_entries(queue: &UnitQueue) -> Vec<UnboundStart> {
    let started = queue.units.iter().filter(|e| e.state == UnitState::Started);
    started
        .filter_map(|entry| match &entry.worker {
            Some(Worker::Unbound { agent_type, since }) => Some(UnboundStart {
                unit_id: entry.id.clone(),
                agent_type: agent_type.clone(),
                since: *since,
            }),
            _ => None,
        })
        .collect()
}

fn is_held(queue: &UnitQueue, worker: &StartedWorker) -> bool {
    queue.units.iter().any(|entry| {
        matches!(&entry.worker, Some(Worker::Claude { agent_id }) if *agent_id == worker.agent_id)
    })
}

/// Whether `head` is the prompt of `token`'s spawn and `worker` can have run it.
fn names(token: &ClaimToken, worker: &StartedWorker, head: &str) -> bool {
    token.prompt_head == head
        && token.agent_type == worker.agent_type
        // In whole seconds, as the start hook writes them.
        && worker.started.timestamp() >= token.admitted_at.timestamp()
}

/// The part of a prompt head that names the unit, its attempt and the stage.
fn named_attempt(head: &str) -> Option<&str> {
    head.split_once(" Your brief: ").map(|(named, _)| named)
}

/// What every step of one call reads.
pub(super) struct Tick<'a> {
    pub(super) work_dir: &'a Path,
    pub(super) stage_id: &'a str,
    pub(super) loom_session_id: &'a str,
    pub(super) now: DateTime<Utc>,
}

impl Tick<'_> {
    pub(super) fn live_tokens(&self, queue: &UnitQueue) -> Result<LiveTokens> {
        let live_in = |token: &ClaimToken, state: UnitState| {
            queue.units.iter().any(|entry| {
                entry.id == token.unit_id
                    && entry.lane.provider() == Implementer::Claude
                    && entry.state == state
                    && entry.attempt == token.attempt
            })
        };
        let live = |token: &ClaimToken| live_in(token, UnitState::Admitted);
        // `admitted/` first: a token claimed between the two reads shows in both
        // lists and counts as claimed; the other order could miss it in both.
        let mut offered = token::admitted(self.work_dir, self.stage_id)?;
        let mut pending = Vec::new();
        let mut started = Vec::new();
        for token in token::claimed(self.work_dir, self.stage_id)? {
            if live_in(&token, UnitState::Started) {
                started.push(token);
                continue;
            }
            if !live(&token) {
                continue;
            }
            let claimed_at = token::claimed_at(self.work_dir, self.stage_id, &token.unit_id)?;
            pending.extend(claimed_at.map(|claimed_at| Pending { token, claimed_at }));
        }
        offered.retain(|token| {
            live(token) && pending.iter().all(|p| p.token.unit_id != token.unit_id)
        });
        Ok(LiveTokens {
            pending,
            offered,
            started,
        })
    }

    /// Binds each row whose prompt's first line is a token's prompt head and
    /// takes the token out of `tokens`. Returns the rows left over, of the agent
    /// types some token or unbound entry (`earlier`) waits for.
    pub(super) fn bind_by_head<'a>(
        &self,
        queue: &UnitQueue,
        workers: &'a [StartedWorker],
        earlier: &[UnboundStart],
        tokens: &mut LiveTokens,
        report: &mut BindReport,
    ) -> Vec<OpenRow<'a>> {
        let claimed = tokens.pending.iter().map(|p| &p.token);
        let awaited: BTreeSet<String> = claimed
            .chain(&tokens.offered)
            .chain(&tokens.started)
            .map(|token| token.agent_type.clone())
            .chain(earlier.iter().map(|start| start.agent_type.clone()))
            .collect();
        let mut open: Vec<&StartedWorker> = workers
            .iter()
            .filter(|worker| awaited.contains(&worker.agent_type) && !is_held(queue, worker))
            .collect();
        open.sort_by_key(|worker| worker.started);

        let mut left = Vec::new();
        for worker in open {
            let head = ends::prompt_first_line(worker);
            if head
                .as_deref()
                .is_some_and(|head| self.bind_started(queue, workers, tokens, worker, head, report))
            {
                continue;
            }
            let unit = head
                .as_deref()
                .and_then(|head| self.take_named(tokens, worker, head));
            match unit {
                Some(unit_id) => report.bindings.push(Binding {
                    unit_id,
                    agent_id: worker.agent_id.clone(),
                    started_at: worker.started,
                }),
                None => left.push(OpenRow { worker, head }),
            }
        }
        left
    }

    /// Binds `worker` to the started entry its prompt names, when that entry is
    /// unbound or holds a worker whose prompt does not name it.
    fn bind_started(
        &self,
        queue: &UnitQueue,
        workers: &[StartedWorker],
        tokens: &mut LiveTokens,
        worker: &StartedWorker,
        head: &str,
        report: &mut BindReport,
    ) -> bool {
        let Some(at) = tokens.started.iter().position(|t| names(t, worker, head)) else {
            return false;
        };
        let token = &tokens.started[at];
        let entry = queue.units.iter().find(|e| e.id == token.unit_id);
        let into = match entry.and_then(|entry| entry.worker.as_ref()) {
            Some(Worker::Unbound { .. }) => &mut report.bindings,
            Some(Worker::Claude { agent_id }) => {
                let held = workers.iter().find(|w| w.agent_id == *agent_id);
                let held_head = held.and_then(ends::prompt_first_line);
                if held_head.as_deref() == Some(token.prompt_head.as_str()) {
                    return false;
                }
                &mut report.rebindings
            }
            _ => return false,
        };
        into.push(Binding {
            unit_id: tokens.started.remove(at).unit_id,
            agent_id: worker.agent_id.clone(),
            started_at: worker.started,
        });
        true
    }

    /// Takes the token `head` names out of `tokens`. An offered one is claimed
    /// first: its worker started after the give-back, and the claim keeps a
    /// second spawn from taking the unit.
    fn take_named(
        &self,
        tokens: &mut LiveTokens,
        worker: &StartedWorker,
        head: &str,
    ) -> Option<String> {
        let named = |token: &ClaimToken| names(token, worker, head);
        if let Some(at) = tokens.pending.iter().position(|p| named(&p.token)) {
            return Some(tokens.pending.remove(at).token.unit_id);
        }
        let at = tokens.offered.iter().position(named)?;
        match token::claim(self.work_dir, self.stage_id, &tokens.offered[at].unit_id) {
            Ok(Some(_)) => Some(tokens.offered.remove(at).unit_id),
            // A spawn claimed it at this moment: the next call finds it pending.
            Ok(None) => None,
            Err(error) => {
                tracing::warn!(stage_id = self.stage_id, agent_id = %worker.agent_id,
                    error = %format!("{error:#}"), "Cannot claim the token of a running unit");
                None
            }
        }
    }

    /// Drops the rows whose prompt names a unit attempt that waits for no start
    /// (an earlier attempt, a unit already bound, a token still offered): such a
    /// row is proven to belong elsewhere and must not stand in for another unit.
    pub(super) fn drop_rows_of_other_units<'a>(
        &self,
        queue: &UnitQueue,
        mut rows: Vec<OpenRow<'a>>,
        earlier: &[UnboundStart],
        pending: &[Pending],
    ) -> Vec<OpenRow<'a>> {
        let waits = |unit_id: &str| {
            earlier.iter().any(|start| start.unit_id == unit_id)
                || pending.iter().any(|p| p.token.unit_id == unit_id)
        };
        let settled = |head: &str| {
            let named = named_attempt(head);
            named.is_some()
                && queue.units.iter().any(|entry| {
                    (1..=entry.attempt).any(|attempt| {
                        let own = token::prompt_head(self.stage_id, &entry.id, attempt, "");
                        named_attempt(&own) == named
                            && !(attempt == entry.attempt && waits(&entry.id))
                    })
                })
        };
        rows.retain(|row| !row.head.as_deref().is_some_and(settled));
        rows
    }

    /// Gives back or unbinds each claim past the grace. Returns the agent types
    /// of the claims still inside it.
    pub(super) fn expire_claims(
        &self,
        pending: Vec<Pending>,
        rows: &[OpenRow],
        report: &mut BindReport,
    ) -> BTreeSet<String> {
        let mut waiting = BTreeSet::new();
        for Pending { token, claimed_at } in pending {
            if self.now - claimed_at < Duration::seconds(CLAIM_GRACE_SECS) {
                waiting.insert(token.agent_type);
                continue;
            }
            let mut started = rows
                .iter()
                .filter(|row| row.explains(&token.agent_type, claimed_at))
                .peekable();
            if started.peek().is_none() {
                report.give_backs.push(token.unit_id);
                continue;
            }
            for row in started {
                if !report.unread_rows.contains(&row.worker.agent_id) {
                    report.unread_rows.push(row.worker.agent_id.clone());
                }
            }
            report.unbound.push(UnboundStart {
                unit_id: token.unit_id,
                agent_type: token.agent_type,
                since: claimed_at,
            });
        }
        waiting
    }

    /// Pairs the one unbound entry of an agent type with the one row left for it,
    /// or ends the type's unbound entries (`earlier`) when all their rows have ended.
    pub(super) fn settle_unbound(
        &self,
        earlier: &[UnboundStart],
        rows: &[OpenRow],
        waiting: &BTreeSet<String>,
        index: Option<&LifecycleIndex>,
        report: &mut BindReport,
    ) {
        let all: Vec<UnboundStart> = earlier.iter().chain(&report.unbound).cloned().collect();
        let types: BTreeSet<&str> = all.iter().map(|start| start.agent_type.as_str()).collect();
        for agent_type in types {
            // A claim inside its grace may own one of these rows: decide after it.
            if waiting.contains(agent_type) {
                continue;
            }
            let of_type = |start: &&UnboundStart| start.agent_type == agent_type;
            let group: Vec<&UnboundStart> = all.iter().filter(of_type).collect();
            let theirs: Vec<&StartedWorker> = rows
                .iter()
                .filter(|row| group.iter().any(|s| row.explains(agent_type, s.since)))
                .map(|row| row.worker)
                .collect();
            if let ([start], [worker]) = (group.as_slice(), theirs.as_slice()) {
                report.bindings.push(Binding {
                    unit_id: start.unit_id.clone(),
                    agent_id: worker.agent_id.clone(),
                    started_at: worker.started,
                });
                continue;
            }
            let Some(end) = index.and_then(|index| self.group_end(index, &theirs)) else {
                continue;
            };
            let ended = earlier.iter().filter(of_type);
            report
                .ended
                .extend(ended.map(|start| (start.unit_id.clone(), end.clone())));
        }
    }

    /// How the unbound entries of one agent type ended, by the rows left for them.
    fn group_end(&self, index: &LifecycleIndex, rows: &[&StartedWorker]) -> Option<ClaudeEnd> {
        if rows.is_empty() {
            return Some(ClaudeEnd::Lost);
        }
        rows.iter()
            .all(|worker| self.worker_end(index, worker).is_some())
            .then_some(ClaudeEnd::Returned)
    }

    /// Reports each started entry whose bound worker ended.
    pub(super) fn end_bound(
        &self,
        queue: &UnitQueue,
        workers: &[StartedWorker],
        index: &LifecycleIndex,
        report: &mut BindReport,
    ) {
        for entry in &queue.units {
            let (UnitState::Started, Some(Worker::Claude { agent_id })) =
                (entry.state, &entry.worker)
            else {
                continue;
            };
            if report.rebindings.iter().any(|b| b.unit_id == entry.id) {
                continue;
            }
            let end = match workers.iter().find(|w| w.agent_id == *agent_id) {
                Some(worker) => self.worker_end(index, worker),
                None => Some(ClaudeEnd::Lost),
            };
            report.ended.extend(end.map(|end| (entry.id.clone(), end)));
        }
    }

    fn worker_end(&self, index: &LifecycleIndex, worker: &StartedWorker) -> Option<ClaudeEnd> {
        ends::worker_end(
            index,
            self.work_dir,
            self.stage_id,
            self.loom_session_id,
            worker,
            self.now,
        )
    }
}
