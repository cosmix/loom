//! Token accounting for native subagents.
use crate::native_worker::index::{NativeThread, StageRecords};
use std::path::Path;
/// One child's tokens as loom's readers count them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildTokens {
    pub unit_id: String,
    pub child_id: String,
    /// The provider reported figures of this child.
    pub reported: bool,
    /// Input, cache and output tokens counted for it.
    pub total: u64,
    /// Rows the reader left uncounted because they replay history from
    /// before the child started (a Codex fork).
    pub replayed_rows: usize,
}

/// One `NativeThread` per child thread of every Codex invocation of
/// `records`: the child's id, the parent's unit, invocation, model and effort,
/// and `started_at` the child's `first_seen`, before which none of its rows count.
pub fn child_threads_in(_records: &StageRecords) -> Vec<NativeThread> {
    todo!("replaced by stage native-subagent-tokens")
}

/// The count of native units of the run under `work_dir` (every stage)
/// with at least one child whose `ChildTokens.reported` is false. Stage
/// `admission`'s statistics record reads it at run end (NS7: never a silent zero).
/// Inert: returns 0 until replaced by stage native-subagent-tokens.
pub fn unreported_units(_work_dir: &Path) -> u64 {
    0
}

/// NS2, completeness: the thread ids of the rollouts of `thread`'s session tree that
/// are neither `thread` nor in `children`. A rollout belongs to the tree when the
/// `session_id` of its first row equals `thread`. `None`: it cannot tell (the rollout
/// of `thread` is missing, or its first row names no session), which fails the gate.
/// `since`: when the worker started; it only bounds the walk.
/// Inert: returns `None` until replaced by stage native-subagent-tokens.
pub fn foreign_rollouts(
    _codex_sessions_root: Option<&Path>,
    _since: chrono::DateTime<chrono::Utc>,
    _thread: &str,
    _children: &[String],
) -> Option<Vec<String>> {
    None
}

/// Every child of every native invocation of `stage_id` under `work_root`.
/// `codex_sessions_root`: as `tokens::discover` takes it.
pub fn child_tokens(
    _work_root: &Path,
    _codex_sessions_root: Option<&Path>,
    _stage_id: &str,
) -> Vec<ChildTokens> {
    todo!("replaced by stage native-subagent-tokens")
}
