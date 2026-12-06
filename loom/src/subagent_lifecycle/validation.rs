use super::claude::{revalidate_claude_record, ClaudeEvidenceError};
use super::model::{LifecycleRecord, LifecycleState, WorkerOutcome, LIFECYCLE_VERSION};
use anyhow::{ensure, Result};
use std::path::Path;

use crate::agent_state::is_safe_id;

pub(super) enum Validation {
    Valid,
    Stale(String),
    Invalid(String),
}

pub(super) fn validate_record(work_dir: &Path, record: &LifecycleRecord) -> Validation {
    if record.version != LIFECYCLE_VERSION {
        return Validation::Invalid(format!("unknown lifecycle version {}", record.version));
    }
    if !valid_digest(&record.event_id) {
        return Validation::Invalid("malformed lifecycle event id".into());
    }
    match revalidate_claude_record(work_dir, record) {
        Ok(()) => Validation::Valid,
        Err(ClaudeEvidenceError::Stale(reason)) => Validation::Stale(reason),
        Err(error) => Validation::Invalid(error.to_string()),
    }
}

pub(super) fn fold_states(records: &[&LifecycleRecord]) -> WorkerOutcome {
    if records
        .iter()
        .any(|record| record.state == LifecycleState::Completed)
    {
        WorkerOutcome::Succeeded
    } else if records.is_empty() {
        WorkerOutcome::Unknown("no lifecycle state".into())
    } else {
        WorkerOutcome::Active
    }
}

pub(super) fn validate_safe_id(value: &str) -> Result<()> {
    ensure!(is_safe_id(value), "unsafe lifecycle identity");
    Ok(())
}

fn valid_digest(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|hex| crate::validation::lower_hex(hex, &[64]))
}
