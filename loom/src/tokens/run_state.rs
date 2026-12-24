//! When an agent was working, bucket by bucket: from the tokens it used and
//! from what loom recorded about its runs ([`RunEvidence`]).
//!
//! An agent works in a bucket it used fresh tokens in, and in every bucket a
//! recorded run covers, however long it goes without tokens. Where no run is
//! recorded (a main session, a subagent without a start row) the tokens alone
//! decide: it also counts for the [`ACTIVE_BUCKETS`]` - 1` buckets after its
//! last tokens, unless a recorded end comes first.
//!
//! The bucket holding now is still open, so it is judged as of now: an agent
//! that ended in it no longer works. Once the bucket is over, it counts every
//! agent that worked in any part of it. It changes after that only when a later
//! pass learns of a run or tokens that reach back into it: a subagent silent past
//! the bound stops counting, and one that then writes again has the gap filled in.

use super::accumulate::AgentState;
use super::checkpoint::Checkpoint;
use super::discover::Source;
use super::model::{AgentKind, TokenUsage, ACTIVE_BUCKETS, BUCKET_SECS};
use super::run_evidence::RunEvidence;
use crate::agent_state::transcript_handed_back;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Buckets an agent of unknown state keeps counting for after its last tokens.
const TAIL: i64 = ACTIVE_BUCKETS as i64 - 1;

/// What the passes learned about one agent's runs, in bucket indices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct RunState {
    /// The last pass found it running.
    running: bool,
    /// First and last bucket of each recorded run, oldest first; the run under
    /// way ends at the last pass that saw it.
    spans: Vec<(i64, i64)>,
    /// The bucket of each recorded end, oldest first.
    ends: Vec<i64>,
    /// Unix seconds of the latest recorded end; `None` again once a pass finds
    /// the agent running.
    ended_at: Option<i64>,
    /// Its session is over, and what the journals say of the agent is in here:
    /// no later pass reads them for it.
    settled: bool,
    /// The transcript offset a handback was last looked for at, and whether the
    /// transcript ended on one. Not saved: a restarted tracker looks again.
    #[serde(skip)]
    handback: Option<(u64, bool)>,
}

/// Records what `sources` say of each agent's runs at `now`, after the pass has
/// read their files. An agent no source names is no longer known to run.
pub(super) fn observe_runs(checkpoint: &mut Checkpoint, sources: &[Source], now: i64) {
    for agent in checkpoint
        .stages
        .values_mut()
        .flat_map(|agents| agents.values_mut())
    {
        agent.runs.running = false;
    }
    for source in sources {
        let agent = checkpoint
            .stages
            .get_mut(&source.stage_id)
            .and_then(|agents| agents.get_mut(&source.key));
        let Some(agent) = agent else {
            continue;
        };
        agent.runs.settled = source.session_over;
        if let Some(evidence) = source.run {
            let evidence = with_handback(agent, evidence);
            agent.runs.observe(evidence, now);
        }
    }
}

/// `evidence`, unless it says a subagent runs whose transcript ends on a
/// handback: the stop hook of such an agent has not written its record. The
/// transcript's tail is read only after the pass read new lines of it.
fn with_handback(agent: &mut AgentState, evidence: RunEvidence) -> RunEvidence {
    let RunEvidence::Running { since } = evidence else {
        return evidence;
    };
    if agent.kind != AgentKind::Subagent {
        return evidence;
    }
    let offset = agent.file.offset;
    let handed_back = match agent.runs.handback {
        Some((at, answer)) if at == offset => answer,
        _ => transcript_handed_back(Path::new(&agent.file.path)),
    };
    agent.runs.handback = Some((offset, handed_back));
    if handed_back {
        RunEvidence::Ended {
            since: Some(since),
            at: None,
        }
    } else {
        evidence
    }
}

impl RunState {
    /// Whether the session is over and its journals need no further read.
    pub(super) fn settled(&self) -> bool {
        self.settled
    }

    pub(super) fn observe(&mut self, evidence: RunEvidence, now: i64) {
        match evidence {
            RunEvidence::Running { since } => {
                self.running = true;
                // Whatever ended before is over: this run gets an end of its own.
                self.ended_at = None;
                self.cover(since.min(now), now);
            }
            RunEvidence::Ended {
                since,
                at: Some(at),
            } if at <= now => {
                if self.ended_at != Some(at) {
                    if let Some(since) = since {
                        self.cover(since.min(at), at);
                    }
                    self.end(at);
                }
            }
            // The first pass to see an end without a usable time dates it.
            RunEvidence::Ended { since, .. } => {
                let since = since.filter(|since| *since <= now);
                let known = self
                    .ended_at
                    .is_some_and(|ended| since.is_none_or(|since| ended >= since));
                if !known {
                    self.end(now);
                }
            }
        }
    }

    fn end(&mut self, at: i64) {
        self.ended_at = Some(at);
        self.ends.push(bucket_of(at));
    }

    /// Adds the run from `from` to `to` (unix seconds). One that begins in or
    /// before the last run's final bucket extends that run.
    fn cover(&mut self, from: i64, to: i64) {
        let (from, to) = (bucket_of(from), bucket_of(to));
        match self.spans.last_mut() {
            Some(last) if from <= last.1 => {
                last.0 = last.0.min(from);
                last.1 = last.1.max(to);
            }
            _ => self.spans.push((from, to)),
        }
    }

    /// Forgets everything before bucket `oldest`.
    pub(super) fn prune(&mut self, oldest: i64) {
        self.spans.retain(|(_, to)| *to >= oldest);
        for (from, _) in &mut self.spans {
            *from = (*from).max(oldest);
        }
        self.ends.retain(|end| *end >= oldest);
    }

    /// The first and the last bucket a recorded run covers.
    pub(super) fn range(&self) -> Option<(i64, i64)> {
        let first = self.spans.iter().map(|span| span.0).min()?;
        let last = self.spans.iter().map(|span| span.1).max()?;
        Some((first, last))
    }

    /// The first recorded end in or after `bucket`.
    fn end_from(&self, bucket: i64) -> Option<i64> {
        self.ends.iter().copied().filter(|end| *end >= bucket).min()
    }
}

impl AgentState {
    /// Whether the agent works now, in the open bucket `now_bucket`. Buckets are
    /// 30 s long and the open one is partial, so an agent of unknown state
    /// counts for 30 to 60 s after its last tokens: the open bucket and the
    /// whole one before it. Fewer would drop it at a bucket boundary, right
    /// after it used tokens.
    pub(super) fn works_now(&self, now_bucket: i64) -> bool {
        self.runs.running
            || used(&self.buckets, now_bucket - TAIL, now_bucket)
                .last()
                .is_some_and(|last| self.runs.end_from(last).is_none())
    }

    /// The first and last bucket of each stretch the agent worked in, once those
    /// buckets are over, by first bucket; stretches may overlap. Only tokens
    /// used in `first - TAIL..=last` are looked at.
    pub(super) fn worked(&self, first: i64, last: i64) -> Vec<(i64, i64)> {
        let from_tokens = used(&self.buckets, first.saturating_sub(TAIL), last).map(|bucket| {
            let tail = bucket.saturating_add(TAIL);
            let end = self.runs.end_from(bucket);
            (bucket, end.map_or(tail, |end| end.min(tail)))
        });
        let mut stretches: Vec<(i64, i64)> = from_tokens.chain(self.runs.spans.clone()).collect();
        stretches.sort_unstable();
        stretches
    }
}

/// The buckets of `first..=last` that hold fresh tokens.
fn used(
    buckets: &BTreeMap<i64, TokenUsage>,
    first: i64,
    last: i64,
) -> impl Iterator<Item = i64> + '_ {
    buckets
        .range(first..=last)
        .filter(|(_, usage)| usage.fresh() > 0)
        .map(|(bucket, _)| *bucket)
}

fn bucket_of(ts: i64) -> i64 {
    ts.div_euclid(BUCKET_SECS)
}

#[cfg(test)]
#[path = "run_state_tests.rs"]
mod tests;
