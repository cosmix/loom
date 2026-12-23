//! NS2: whether a native provider's workers may start subagents.

use crate::native_worker::model::{NativeChild, Provider};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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

pub fn record_path(_provider: Provider) -> anyhow::Result<PathBuf> {
    todo!("replaced by stage native-subagents")
}
pub fn load_record(_provider: Provider) -> anyhow::Result<Option<ProbeRecord>> {
    todo!("replaced by stage native-subagents")
}
pub fn save_record(_record: &ProbeRecord) -> anyhow::Result<()> {
    todo!("replaced by stage native-subagents")
}
/// NS2 on a real unit: turns a passing record of `provider` into a failing
/// one with `reason`, so its subagents stay off until a new probe passes.
pub fn void_record(_provider: Provider, _reason: &str) -> anyhow::Result<()> {
    todo!("replaced by stage native-subagents")
}
/// The installed program's version line, or why it cannot be read.
pub fn installed_version(_provider: Provider) -> Result<String, String> {
    todo!("replaced by stage native-subagents")
}
/// NS2 over one capture: the reasons it fails, empty when it passes.
pub fn evaluate(_facts: &ProbeFacts) -> Vec<String> {
    todo!("replaced by stage native-subagents")
}
pub fn state(_provider: Provider) -> GateState {
    todo!("replaced by stage native-subagents")
}
/// One line per provider in `providers`, e.g. `codex subagents: on`.
/// Inert: no line until replaced by stage native-subagents.
pub fn state_lines(_providers: &[Provider]) -> Vec<String> {
    Vec::new()
}

/// The decision from its inputs, pure: `key_on` the user's key, `record` the
/// saved probe, `installed` the installed version or why it cannot be read.
pub fn decide(
    _provider: Provider,
    _key_on: bool,
    _record: Option<&ProbeRecord>,
    _installed: Result<&str, &str>,
) -> SubagentLaunch {
    todo!("replaced by stage native-subagents")
}

/// The decision for a run admitted now: `decide` over the key, `load_record`
/// and `installed_version`. Inert in the skeleton.
/// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
pub fn launch_decision(provider: Provider) -> SubagentLaunch {
    let _ = provider;
    SubagentLaunch {
        on: false,
        off_reason: Some("no probe yet".into()),
    }
}
