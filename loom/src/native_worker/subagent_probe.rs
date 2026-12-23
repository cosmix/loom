//! NS3: one native worker run with subagents on, its capture and its verdict.
use crate::native_worker::model::Provider;
use crate::native_worker::subagent_gate::ProbeRecord;

/// The provider log of a probe run made shareable: every absolute path and
/// home-relative path becomes `<path>`, every id (a UUID anywhere, the value
/// of any key named `id` or ending in `Id`, `Ids` or `_id`, a key that is itself a
/// UUID) becomes `<id-N>`, the same value the same N; numbers, booleans, `null` and
/// absent keys are kept as they are.
pub fn scrub_capture(_log: &str) -> String {
    todo!("replaced by stage native-subagents")
}

/// Runs the probe of `provider` and saves and returns its record. Refused while the
/// user's key of the provider is off, and while another probe of it runs on this
/// installation, whoever starts it.
pub fn run_probe(_provider: Provider) -> anyhow::Result<ProbeRecord> {
    todo!("replaced by stage native-subagents")
}

/// NS3: starts one background probe of `provider` when the installed version of its
/// program has no verdict yet; returns at once.
/// Inert: starts nothing until replaced by stage native-subagents.
pub fn ensure_probed(_provider: Provider) {}

/// NS2 on a real unit, called by the daemon when a native unit's worker has
/// ended: when the unit ran with subagents on and its provider wrote a record of
/// that unit's own session that is neither the worker nor one of its journalled
/// children, the provider's passing record is voided. No other unit's records are
/// read. Never fails or delays a unit.
/// Inert: does nothing until replaced by stage native-subagents.
pub fn audit_unit(_work_dir: &std::path::Path, _stage_id: &str, _unit_id: &str) {}
