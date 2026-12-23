//! NS3: one native worker run with subagents on, its capture and its verdict.
//!
//! Everything a probe writes lies under `<loom user dir>/native-probes`, private to the
//! user; no project's `.loom` is read or written.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{anyhow, bail, ensure, Context, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;

use super::ids::MAX_RECORD_BYTES;
use super::index;
use super::model::{
    EventRecord, NativeEvent, NativeUnitState, Outcome, Ownership, Phase, Provider,
};
use super::store;
use super::subagent_gate::{
    evaluate, installed_version, key_on, load_record, save_record, void_record, ProbeChild,
    ProbeFacts, ProbeRecord, ProbeVerdict, RECORD_VERSION,
};
use super::supervisor::CAPPED_MARKER;
use crate::fs::safe_read::{is_not_found, read_bounded_no_follow};
use crate::fs::safe_replace::replace_private;
use crate::tokens::children::{child_tokens, foreign_rollouts, ChildTokens};

mod background;
mod run;
mod scrub;

pub use background::ensure_probed;
pub use scrub::scrub_capture;
pub(super) use scrub::scrub_text;

use run::{lock, probes_dir, remove_run, sweep, Run};

const PROBE_STAGE: &str = "native-probe";
/// The log's cap and room for [`CAPPED_MARKER`].
const MAX_LOG_BYTES: u64 = MAX_RECORD_BYTES + 1024;

/// Runs the probe of `provider` and saves and returns its record. Refused while the
/// user's key of the provider is off, and while another probe of it runs on this
/// installation, whoever starts it. A run without an answer never replaces a verdict
/// of the same program version.
pub fn run_probe(provider: Provider) -> Result<ProbeRecord> {
    ensure!(
        key_on(provider).map_err(|error| anyhow!(error))?,
        "native.{provider}_subagents is false: loom does not probe {provider}; set it to true first"
    );
    let probes = probes_dir()?;
    let Some(_held) = lock(&probes, provider)? else {
        bail!("a probe of {provider} is already running");
    };
    let version = installed_version(provider).map_err(|error| anyhow!(error))?;
    sweep(&probes, provider)?;
    let run = Run::create(&probes, provider)?;
    let since = Utc::now();
    run.supervise(&probes)?;
    let (state, events) = index::unit_snapshot(&run.work(), PROBE_STAGE, &run.unit())?
        .context("the probe's record is gone")?;
    let log = read_log(&run.dir)?;
    let facts = facts_of(
        &state,
        &events,
        log.as_deref(),
        child_tokens(&run.work(), None, PROBE_STAGE),
        unattributed(log.as_deref(), &state, since),
    );
    let mut record = record_of(&state, &facts, &version);
    let installed = installed_version(provider);
    expect_version(&mut record, installed.clone());
    keep(
        &probes,
        &mut record,
        log.as_deref(),
        installed.ok().as_deref(),
    )?;
    if is_released(&state) {
        remove_run(&run.root);
    }
    Ok(record)
}

/// NS2 on a real unit, called by the daemon when a native unit's worker has
/// ended: when the unit ran with subagents on and its provider wrote a record of
/// that unit's own session that is neither the worker nor one of its journalled
/// children, the provider's passing record is voided. No other unit's records are
/// read. Never fails or delays a unit.
pub fn audit_unit(work_dir: &Path, stage_id: &str, unit_id: &str) {
    if let Err(error) = audit(work_dir, stage_id, unit_id) {
        tracing::warn!(stage_id, unit_id, error = %format!("{error:#}"), "subagent audit failed");
    }
}

fn audit(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<()> {
    let Some(state) = index::unit_state(work_dir, stage_id, unit_id)? else {
        return Ok(());
    };
    let manifest = &state.manifest;
    if !manifest.subagents {
        return Ok(());
    }
    let provider = manifest.provider;
    let dir = store::invocation_dir(work_dir, stage_id, &manifest.invocation_id);
    let log = match provider {
        // Codex is judged by its rollouts.
        Provider::Codex => None,
        Provider::Agy => read_log(&dir)?,
    };
    // A record written after the unit started is not what turned its subagents on, and
    // may be of another program version.
    if load_record(provider)?.is_some_and(|record| record.probed_at > manifest.created_at) {
        tracing::warn!(stage_id, unit_id, %provider, "probed since the unit started: not audited");
        return Ok(());
    }
    let Some(ids) = unattributed(log.as_deref(), &state, manifest.created_at) else {
        tracing::warn!(stage_id, unit_id, %provider, "cannot tell whether the provider hid a subagent");
        return Ok(());
    };
    if ids.is_empty() {
        return Ok(());
    }
    let reason = format!(
        "unit {unit_id} of stage {stage_id}: {} record(s) the provider wrote belong to no worker \
         or reported subagent",
        ids.len()
    );
    void_record(provider, &reason)?;
    tracing::warn!(%provider, "native subagents turned off: {reason}");
    Ok(())
}

fn is_released(state: &NativeUnitState) -> bool {
    state.phase == Phase::Terminal && state.ownership == Ownership::Released
}

/// The provider log in `dir`; `None` when the supervisor could keep none.
fn read_log(dir: &Path) -> Result<Option<String>> {
    match read_bounded_no_follow(&dir.join("provider.log"), MAX_LOG_BYTES) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// NS2, completeness: the records the provider wrote for this unit's own session that
/// are neither the worker nor a journalled child; `None` when it cannot tell. `since`
/// is when the worker started.
fn unattributed(
    log: Option<&str>,
    state: &NativeUnitState,
    since: DateTime<Utc>,
) -> Option<Vec<String>> {
    let worker = state.thread_id.as_deref()?;
    let children: Vec<String> = state
        .children
        .iter()
        .map(|child| child.id.clone())
        .collect();
    match state.manifest.provider {
        Provider::Codex => foreign_rollouts(None, since, worker, &children),
        Provider::Agy => {
            let log = log?;
            // What a capped log cut off may name any session.
            foreign_sessions(log, worker, &children)
                .filter(|ids| !ids.is_empty() || !is_capped(log))
        }
    }
}

fn is_capped(log: &str) -> bool {
    log.lines().last() == Some(CAPPED_MARKER)
}

/// Every session id in an agy stream outside the family; `None` when no frame carries the
/// worker's own, since the log is then no evidence of anything.
fn foreign_sessions(log: &str, worker: &str, children: &[String]) -> Option<Vec<String>> {
    let mut sessions = BTreeSet::new();
    for frame in log
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
    {
        collect_sessions(&frame, &mut sessions);
    }
    sessions.remove(worker).then(|| {
        sessions
            .into_iter()
            .filter(|session| !children.contains(session))
            .collect()
    })
}

/// The session ids in the protocol's own places. A `sessionId` anywhere else, such as
/// in a tool call's arguments, is the model's text.
fn collect_sessions(frame: &Value, sessions: &mut BTreeSet<String>) {
    let places = [
        "/params/sessionId",
        "/params/update/sessionId",
        "/result/sessionId",
    ];
    let found = places
        .iter()
        .filter_map(|place| frame.pointer(place)?.as_str());
    sessions.extend(found.map(str::to_owned));
}

fn facts_of(
    state: &NativeUnitState,
    events: &[EventRecord],
    log: Option<&str>,
    tokens: Vec<ChildTokens>,
    unattributed: Option<Vec<String>>,
) -> ProbeFacts {
    let lives = events.iter().filter_map(|record| match &record.event {
        NativeEvent::Child { id, live, .. } => Some((id.clone(), *live)),
        _ => None,
    });
    ProbeFacts {
        provider: state.manifest.provider,
        children: state.children.clone(),
        lives: lives.collect(),
        tokens,
        log_capped: log.is_some_and(is_capped),
        unattributed,
    }
}

/// The record of a run that ended as `state`: only one that succeeded and whose processes
/// are proven gone says anything of the provider.
fn record_of(state: &NativeUnitState, facts: &ProbeFacts, version: &str) -> ProbeRecord {
    let (verdict, reasons) = if state.outcome != Some(Outcome::Succeeded) {
        let outcome = state.outcome.map_or("without an outcome", Outcome::label);
        let reason = state.outcome_reason.as_deref().unwrap_or("none recorded");
        let reason = scrub_text(&format!("the probe's worker ended {outcome}: {reason}"));
        (ProbeVerdict::NotRun, vec![reason])
    } else if state.ownership != Ownership::Released {
        let reason = "loom could not prove that the probe's processes ended";
        (ProbeVerdict::NotRun, vec![reason.to_owned()])
    } else {
        match evaluate(facts) {
            reasons if reasons.is_empty() => (ProbeVerdict::Pass, reasons),
            reasons => (ProbeVerdict::Fail, reasons),
        }
    };
    ProbeRecord {
        v: RECORD_VERSION,
        provider: state.manifest.provider,
        program_version: version.to_owned(),
        loom_version: env!("CARGO_PKG_VERSION").to_owned(),
        probed_at: Utc::now(),
        verdict,
        reasons,
        children: probe_children(facts),
        capture: None,
    }
}

fn probe_children(facts: &ProbeFacts) -> Vec<ProbeChild> {
    let tokens: BTreeMap<&str, u64> = facts
        .tokens
        .iter()
        .filter(|row| row.reported)
        .map(|row| (row.child_id.as_str(), row.total))
        .collect();
    let children = facts.children.iter().enumerate();
    children
        .map(|(index, child)| ProbeChild {
            name: format!("child-{}", index + 1),
            started: facts
                .lives
                .iter()
                .any(|(id, live)| *live && *id == child.id),
            ended: child.ended,
            asked: child.title.is_some(),
            tokens: tokens.get(child.id.as_str()).copied(),
        })
        .collect()
}

/// A program replaced while the probe ran leaves no version to charge the verdict to.
fn expect_version(record: &mut ProbeRecord, installed: Result<String, String>) {
    let now = installed
        .unwrap_or_else(|error| format!("a version loom cannot read ({})", scrub_text(&error)));
    if now != record.program_version {
        record.verdict = ProbeVerdict::NotRun;
        record.reasons = vec![format!(
            "{} changed from {} to {now} while the probe ran",
            record.provider, record.program_version
        )];
    }
}

/// Saves `record` and the scrubbed capture of `log`. A run without an answer beside a
/// verdict of its own version or of the `installed` one writes neither: it takes back
/// no evidence.
fn keep(
    probes: &Path,
    record: &mut ProbeRecord,
    log: Option<&str>,
    installed: Option<&str>,
) -> Result<()> {
    if answered_before(record, installed) {
        return Ok(());
    }
    if let Some(log) = log {
        let name = format!("{}-capture.jsonl", record.provider);
        replace_private(probes, Path::new(&name), scrub_capture(log).as_bytes())?;
        record.capture = Some(probes.join(name));
    }
    save_record(record)
}

/// A saved record that cannot be read is no verdict.
fn answered_before(record: &ProbeRecord, installed: Option<&str>) -> bool {
    record.verdict == ProbeVerdict::NotRun
        && matches!(load_record(record.provider), Ok(Some(saved))
            if saved.verdict != ProbeVerdict::NotRun
                && (saved.program_version == record.program_version
                    || installed == Some(saved.program_version.as_str())))
}

#[cfg(test)]
#[path = "subagent_probe_tests.rs"]
mod tests;
