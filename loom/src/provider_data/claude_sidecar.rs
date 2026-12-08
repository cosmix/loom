//! The `agent-<id>.meta.json` sidecar Claude Code writes beside a subagent
//! transcript. `loom usage` reads it for the fields its hook ledger left empty,
//! and the live token flow reads it for the agent that spawned each subagent.

use std::path::Path;

use serde_json::Value;

use crate::agent_state::is_safe_id;
use crate::fs::safe_read::read_bounded;

/// A sidecar is a few keys; anything past this is not one.
const MAX_SIDECAR_BYTES: usize = 64 * 1024;

/// What loom takes from one sidecar read.
pub(crate) struct Sidecar {
    /// `spawnedAgentType`, else `agentType`. A team agent's `agentType` is the
    /// teammate's name, so `spawnedAgentType` wins when both are present.
    pub(crate) agent_type: Option<String>,
    /// The parent's spawn `tool_use` id.
    pub(crate) tool_use_id: Option<String>,
    /// The model the spawn requested, when the sidecar records one.
    pub(crate) model: Option<String>,
    /// `parentAgentId`: the spawning subagent's id, without the `agent-`
    /// prefix. The file is untrusted, so only a safe id is kept.
    pub(crate) parent_agent_id: Option<String>,
}

/// The sidecar beside the subagent transcript at `transcript_path`, read once
/// within `MAX_SIDECAR_BYTES`. Any read or parse failure, including a
/// symlinked sidecar, yields `None`.
pub(crate) fn read_sidecar(transcript_path: &Path) -> Option<Sidecar> {
    let dir = transcript_path.parent()?;
    let stem = transcript_path.file_stem()?.to_str()?;
    let name = format!("{stem}.meta.json");
    let bytes = read_bounded(dir, Path::new(&name), MAX_SIDECAR_BYTES).ok()?;
    let meta: Value = serde_json::from_slice(&bytes).ok()?;
    let text = |key: &str| {
        meta.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    Some(Sidecar {
        agent_type: text("spawnedAgentType").or_else(|| text("agentType")),
        tool_use_id: text("toolUseId"),
        model: text("model"),
        parent_agent_id: text("parentAgentId").filter(|id| is_safe_id(id)),
    })
}
