//! Admission of one unit the daemon starts (common.md NL1, NL2).

use std::path::{Path, PathBuf};

use super::AdmissionOutcome;
use crate::models::stage::Stage;
use crate::native_worker::model::Provider;

/// One native unit the daemon starts. Real in the skeleton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitStart {
    /// The queue entry's id.
    pub unit_id: String,
    pub provider: Provider,
    /// A model id of the provider's list (`CODEX_MODELS`, `AGY_MODELS`).
    pub model: String,
    /// An effort the provider accepts for `model`.
    pub effort: String,
    /// The exact bytes the worker reads: at most `MAX_BRIEF_BYTES`, UTF-8.
    /// They may come from any file; admission copies them into the record.
    pub brief: Vec<u8>,
    /// The absolute path the worker's prompt names as the brief's source
    /// (`prompt::task_text`); recorded as `NativeManifest::brief_path`.
    pub shown_brief_path: PathBuf,
    /// The stage session in force when the daemon admits the unit. Recorded as
    /// `NativeManifest::owner_session_id`; no check reads it.
    pub owner_session_id: String,
}

/// Admits `unit` for `stage` and creates its record. The caller holds the
/// stage admission lock (`crate::fs::stage_admission::lock_for_daemon`) and
/// loaded `stage` under it as Executing; this function checks neither the
/// owner session nor the stage status.
pub fn admit_unit(
    _work_dir: &Path,
    _stage: &Stage,
    _unit: &UnitStart,
) -> Result<AdmissionOutcome, String> {
    todo!("replaced by stage native-lane")
}

#[cfg(test)]
#[path = "admission_unit_tests.rs"]
mod tests;
