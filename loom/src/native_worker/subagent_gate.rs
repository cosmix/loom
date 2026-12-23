//! NS2: whether a native provider's workers may start subagents.

use super::subagent_probe;
use crate::native_worker::model::{NativeChild, Provider};
use crate::user_config::load_reporting;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

#[path = "subagent_gate_host.rs"]
mod host;
pub(super) use host::RECORD_VERSION;
pub use host::{installed_version, load_record, record_path, save_record, void_record};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeVerdict {
    Pass,
    /// The capture lacks something NS2 asks for, or a real unit voided a pass.
    Fail,
    /// The probe did not get an answer (network, quota, login, deadline): it says
    /// nothing of the provider, and the daemon tries again after 6 hours.
    NotRun,
}

/// What a probe saw of one child, scrubbed: no provider id is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeChild {
    /// `child-1`, `child-2`, .. in the order the stream named them.
    pub name: String,
    /// The stream reported it running at least once.
    pub started: bool,
    /// The stream's last report of it was an end.
    pub ended: bool,
    /// What it was asked was reported (a title or a description).
    pub asked: bool,
    /// Its own tokens as loom's reader counted them; `None`: not reported.
    pub tokens: Option<u64>,
}

/// `<loom user dir>/native-probes/<provider>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeRecord {
    pub v: u32,
    pub provider: Provider,
    /// The first line of `<program> --version`, trimmed, at most 200 bytes.
    pub program_version: String,
    pub loom_version: String,
    pub probed_at: DateTime<Utc>,
    pub verdict: ProbeVerdict,
    /// Every NS2 condition the capture did not meet, or why the probe did not run;
    /// empty on `Pass`.
    pub reasons: Vec<String>,
    pub children: Vec<ProbeChild>,
    /// The scrubbed capture: `<loom user dir>/native-probes/<provider>-capture.jsonl`;
    /// `None` when no worker ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture: Option<PathBuf>,
}

/// What the probe hands the gate: the reducers' folded children and the
/// token readers' figures (`crate::tokens::children::ChildTokens`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeFacts {
    pub provider: Provider,
    pub children: Vec<NativeChild>,
    /// Every `Child` event of the run in journal order, as (id, live): the fold
    /// keeps no history, and only the order shows which children ran together.
    pub lives: Vec<(String, bool)>,
    pub tokens: Vec<crate::tokens::children::ChildTokens>,
    /// The stream log was cut at its cap.
    pub log_capped: bool,
    /// Records the provider wrote for the probe run that belong to neither
    /// the worker nor a journalled child; `None`: the probe cannot tell.
    pub unattributed: Option<Vec<String>>,
}

/// A provider's state, as every surface prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateState {
    On,
    OffByKey,
    Off(String),
}

/// The decision written into one run's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubagentLaunch {
    pub on: bool,
    pub off_reason: Option<String>,
}

/// NS2 over one capture: the reasons it fails, empty when it passes. The run it
/// judges ended with success and its processes are proven gone.
pub fn evaluate(facts: &ProbeFacts) -> Vec<String> {
    let mut reasons = Vec::new();
    match facts.children.len() {
        0 => reasons
            .push("the worker started no subagent, so the capture shows nothing of one".to_owned()),
        1 => reasons.push(
            "the worker started one subagent where the probe asks for two at the same time, \
             so the capture shows nothing of subagents that run together"
                .to_owned(),
        ),
        _ => {}
    }
    if facts.log_capped {
        reasons.push("the provider log reached its cap, so the capture is incomplete".to_owned());
    }
    match &facts.unattributed {
        None => reasons.push(
            "the probe cannot tell whether the provider wrote records for subagents it did \
             not report"
                .to_owned(),
        ),
        Some(ids) if !ids.is_empty() => reasons.push(format!(
            "{} record(s) the provider wrote for this run belong to neither the worker nor a \
             reported subagent",
            ids.len()
        )),
        Some(_) => {}
    }
    if facts.children.len() > 1 && !direct_children_overlap(facts) {
        reasons.push(
            "no two subagents the worker itself started were seen running at the same time"
                .to_owned(),
        );
    }
    for (index, child) in facts.children.iter().enumerate() {
        let gaps = child_gaps(facts, child);
        reasons.extend(gaps.map(|gap| format!("child-{}: {gap}", index + 1)));
    }
    reasons
}

/// Whether two children the worker itself started were live at one point of the journal.
fn direct_children_overlap(facts: &ProbeFacts) -> bool {
    let direct: HashSet<&str> = facts
        .children
        .iter()
        .filter(|child| child.parent.is_none())
        .map(|child| child.id.as_str())
        .collect();
    let mut live = HashSet::new();
    facts.lives.iter().any(|(id, is_live)| {
        if !is_live {
            live.remove(id.as_str());
        } else if direct.contains(id.as_str()) {
            live.insert(id.as_str());
        }
        live.len() > 1
    })
}

/// What the capture lacks of one child.
fn child_gaps(facts: &ProbeFacts, child: &NativeChild) -> impl Iterator<Item = &'static str> {
    let started = facts
        .lives
        .iter()
        .any(|(id, live)| *live && *id == child.id);
    let tokens = facts.tokens.iter().find(|row| row.child_id == child.id);
    let figures = match tokens {
        Some(row) if row.reported && row.total == 0 => Some("its token figures are zero"),
        Some(row) if row.reported => None,
        _ => Some("no token figures of its own"),
    };
    [
        (!started).then_some("the worker's stream reported no start"),
        (!child.ended).then_some("the worker's stream reported no end"),
        figures,
    ]
    .into_iter()
    .flatten()
}

/// `provider`'s state now; it never starts a probe.
pub fn state(provider: Provider) -> GateState {
    current(provider, host::recent_version).unwrap_or_else(GateState::Off)
}

/// One line per provider in `providers`, e.g. `codex subagents: on`.
pub fn state_lines(providers: &[Provider]) -> Vec<String> {
    providers
        .iter()
        .map(|provider| state_line(*provider, &state(*provider)))
        .collect()
}

fn state_line(provider: Provider, state: &GateState) -> String {
    let name = provider.as_str();
    let by_key = format!("{} = false", key_name(provider));
    match (provider, state) {
        (_, GateState::On) => format!("{name} subagents: on"),
        (Provider::Codex, GateState::OffByKey) => format!("{name} subagents: off ({by_key})"),
        (Provider::Agy, GateState::OffByKey) => format!("{name} {}", off_line(provider, &by_key)),
        (_, GateState::Off(reason)) => format!("{name} {}", off_line(provider, reason)),
    }
}

/// The reason agy's probe gives when the installed version reports no subagents. A
/// line that starts with `NOT_REPORTED` is that case (see `fail_text`).
const NOT_REPORTED: &str = "not reported by";

/// The reason a probe records when `provider`'s installed version reports no subagents.
pub(super) fn no_reporting(provider: Provider) -> String {
    format!("this {provider} version has no subagent reporting")
}

/// `subagents: off` with its reason. loom cannot switch agy's subagents off (NS4a), so
/// the line of agy says that much. The short form of agy is for a version that reports
/// no subagents: the user can do nothing about that, and the tokens of its subagents
/// are in the worker's total.
pub(crate) fn off_line(provider: Provider, reason: &str) -> String {
    match provider {
        Provider::Codex => format!("subagents: off: {reason}"),
        Provider::Agy if reason.starts_with(NOT_REPORTED) => {
            format!("subagents: {reason}; their tokens count in the worker's total")
        }
        Provider::Agy => format!(
            "subagents: off: not reported separately; agy may still use subagents, counted in \
             the unit's total ({reason})"
        ),
    }
}

/// The decision from its inputs, pure: `key_on` the user's key, `record` the
/// saved probe, `installed` the installed version or why it cannot be read.
pub fn decide(
    provider: Provider,
    key_on: bool,
    record: Option<&ProbeRecord>,
    installed: Result<&str, &str>,
) -> SubagentLaunch {
    let off_reason = if key_on {
        record_objection(provider, record, installed)
    } else {
        Some(format!("{} is false", key_name(provider)))
    };
    SubagentLaunch {
        on: off_reason.is_none(),
        off_reason,
    }
}

/// Why `record` does not turn the subagents of the `installed` program on.
fn record_objection(
    provider: Provider,
    record: Option<&ProbeRecord>,
    installed: Result<&str, &str>,
) -> Option<String> {
    let name = provider.as_str();
    let Some(record) = record else {
        return Some(format!(
            "no probe yet; the daemon starts one at the first {name} unit it admits, or run \
             'loom subagents probe --provider {name}'"
        ));
    };
    let installed = match installed {
        Ok(version) => version,
        Err(error) => {
            return Some(format!(
                "the installed {name} version cannot be read: {error}"
            ))
        }
    };
    if record.program_version != installed {
        return Some(format!(
            "the probe was made with {name} {}; {installed} is installed; the daemon starts a \
             new one at the next {name} unit it admits",
            record.program_version
        ));
    }
    let date = record.probed_at.format("%Y-%m-%d %H:%M UTC");
    let reasons = record.reasons.join("; ");
    match record.verdict {
        ProbeVerdict::Pass => None,
        ProbeVerdict::NotRun => Some(format!(
            "the probe of {date} could not run: {reasons}; the daemon tries again 6 h after it, \
             or run 'loom subagents probe --provider {name}'"
        )),
        ProbeVerdict::Fail => Some(fail_text(provider, record, installed)),
    }
}

/// The objection to a record of a failed probe. agy's record whose only reason is
/// `no_reporting` gets the short form that `off_line` completes; the match is exact,
/// so a record with another reason beside it keeps the full text.
fn fail_text(provider: Provider, record: &ProbeRecord, installed: &str) -> String {
    if matches!(provider, Provider::Agy) && record.reasons == [no_reporting(provider)] {
        return format!("{NOT_REPORTED} {} {installed}", provider.as_str());
    }
    let date = record.probed_at.format("%Y-%m-%d %H:%M UTC");
    let reasons = record.reasons.join("; ");
    let see = record
        .capture
        .as_ref()
        .map(|path| format!("; see {}", path.display()));
    format!(
        "the probe of {date} failed: {reasons}{}",
        see.unwrap_or_default()
    )
}

/// The decision for a run admitted now, from the user's key, the saved record and
/// the installed version. With the key on and no passing record it also has the
/// probe started in the background (NS3); the unit starts without subagents and
/// never waits for it.
pub fn launch_decision(provider: Provider) -> SubagentLaunch {
    let off = |reason| SubagentLaunch {
        on: false,
        off_reason: Some(reason),
    };
    match current(provider, host::launch_version) {
        Ok(GateState::On) => SubagentLaunch {
            on: true,
            off_reason: None,
        },
        Ok(GateState::OffByKey) => decide(provider, false, None, Err("")),
        Ok(GateState::Off(reason)) => {
            subagent_probe::ensure_probed(provider);
            off(reason)
        }
        Err(reason) => off(reason),
    }
}

/// The state from the machine, reading no more than it needs: the key, then the
/// record, then the program's version. `Err`: the key cannot be read, so nobody
/// knows whether the user allows subagents or a probe.
fn current(
    provider: Provider,
    version: fn(Provider) -> Result<String, String>,
) -> Result<GateState, String> {
    if !key_on(provider)? {
        return Ok(GateState::OffByKey);
    }
    let record = match load_record(provider) {
        Ok(record) => record,
        Err(error) => {
            let reason = format!("the probe record cannot be read: {error:#}");
            return Ok(GateState::Off(reason));
        }
    };
    let installed = if record.is_none() {
        Err(String::new())
    } else if cfg!(test) {
        Err("no provider program runs in a unit test".to_owned())
    } else {
        version(provider)
    };
    let installed = installed.as_deref().map_err(String::as_str);
    let objection = record_objection(provider, record.as_ref(), installed);
    Ok(objection.map_or(GateState::On, GateState::Off))
}

/// The user's key of `provider`. `UserConfig::load` answers a damaged file or value
/// with the default, which is on; here either one is an error.
pub(super) fn key_on(provider: Provider) -> Result<bool, String> {
    let key = key_name(provider);
    let unreadable = |error: String| format!("{key} cannot be read: {error}");
    let loaded = load_reporting().map_err(|error| unreadable(format!("{error:#}")))?;
    if let Some(path) = &loaded.path {
        host::native_section_is_a_table(path).map_err(unreadable)?;
    }
    if let Some(problem) = loaded.problems.iter().find(|problem| problem.key == key) {
        return Err(unreadable(problem.message.clone()));
    }
    Ok(match provider {
        Provider::Codex => loaded.config.native_codex_subagents(),
        Provider::Agy => loaded.config.native_agy_subagents(),
    })
}

fn key_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Codex => "native.codex_subagents",
        Provider::Agy => "native.agy_subagents",
    }
}

#[cfg(test)]
#[path = "subagent_gate_tests.rs"]
mod tests;
