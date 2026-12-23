//! Daemon-side admission of native units (admit_unit, NL1) and of stage-session message and cancel commands.
//! Runs on the poll thread with the stage admission lock held; nothing in a request is trusted.

use super::ids::{validate_stage_id, IdError};
use super::index::{self, NativeDisposition};
use super::model::Provider;
use super::store::StoreError;
use crate::models::stage::Stage;
use std::path::Path;

#[path = "admission_brief.rs"]
mod brief;
#[path = "admission_control.rs"]
mod control;
#[path = "admission_unit.rs"]
mod unit;
pub use brief::read_worktree_brief;
pub use control::{accept_cancel, accept_message, CancelRequestIn, MessageRequest};
pub use unit::{admit_unit, UnitStart};

#[cfg(test)]
#[path = "admission_tests.rs"]
mod tests;

/// What a successful `admit_unit` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionOutcome {
    Admitted { invocation_id: String },
    AlreadyAdmitted { invocation_id: String },
}

/// The stage licenses the provider's lane.
fn check_lane(stage: &Stage, provider: Provider) -> Result<(), String> {
    let licensed = match provider {
        Provider::Codex => stage.implementers.includes_codex(),
        Provider::Agy => stage.implementers.includes_agy(),
    };
    if licensed {
        Ok(())
    } else {
        Err(format!(
            "stage '{}' does not license the {provider} lane",
            stage.id
        ))
    }
}

/// No record of the stage is corrupt or holds unproven ownership.
fn check_not_unverified(work_dir: &Path, stage_id: &str) -> Result<(), String> {
    let disposition = index::stage_disposition(work_dir, stage_id);
    match disposition {
        NativeDisposition::Unverified(_) => Err(disposition
            .blocker(stage_id)
            .unwrap_or_else(|| format!("stage '{stage_id}' has an unverified native worker"))),
        NativeDisposition::None | NativeDisposition::Active(_) => Ok(()),
    }
}

/// The stage id names a directory under the record root, so it must have the
/// shape `create_invocation` and `index::stages` accept.
fn check_stage_id(stage_id: &str) -> Result<(), String> {
    check_id("stage", stage_id, validate_stage_id)
}

fn check_id(
    what: &str,
    value: &str,
    validate: fn(&str) -> Result<(), IdError>,
) -> Result<(), String> {
    validate(value).map_err(|error| format!("{what} id '{value}' is invalid ({error:?})"))
}

fn unreadable(stage_id: &str, error: &StoreError) -> String {
    format!("native worker records of stage '{stage_id}' could not be read: {error}")
}
