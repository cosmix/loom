//! Daemon-side admission of lead and operator `message` and `cancel` commands.
//!
//! Admission is the only owner of the provider check: a session CLI has no stage
//! records to read, so a wrong `--worker` prefix is refused here, after the unit's
//! running state is found and before any control file is written.

use chrono::Utc;

use super::unit::unreleased_record;
use super::{check_id, check_stage_id, unreadable};
use crate::native_worker::ids::{validate_invocation_id, validate_message_id, validate_unit_id};
use crate::native_worker::model::{
    provider_mismatch, CancelRequest, ControlMessage, Delivery, NativeUnitState, Phase, Provider,
    MAX_MESSAGE_BYTES,
};
use crate::native_worker::store::{self, MessageWrite};
use crate::utils::sha256_hex;

/// Longest cancel reason accepted, in bytes, after trimming.
const MAX_CANCEL_REASON_BYTES: usize = 1024;

/// A `message` command as the lead sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRequest {
    pub unit_id: String,
    pub invocation_id: String,
    pub message_id: String,
    pub delivery: Delivery,
    pub text: String,
    /// The provider the --worker selector named; checked against the unit's manifest
    /// where the file is written.
    pub provider: Provider,
}

/// A `cancel` command; `invocation_id` is `None` for an operator cancel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelRequestIn {
    pub unit_id: String,
    pub invocation_id: Option<String>,
    pub reason: String,
    /// The provider the --worker selector named; checked against the unit's manifest
    /// where the file is written.
    pub provider: Provider,
}

/// Stores `request` for the unit's running invocation; `Ok` is the ledger note.
pub fn accept_message(
    work_dir: &std::path::Path,
    stage_id: &str,
    request: &MessageRequest,
) -> Result<String, String> {
    check_stage_id(stage_id)?;
    check_id("unit", &request.unit_id, validate_unit_id)?;
    check_id("invocation", &request.invocation_id, validate_invocation_id)?;
    check_id("message", &request.message_id, validate_message_id)?;
    if request.text.is_empty() {
        return Err("the message text is empty".to_string());
    }
    if request.text.len() > MAX_MESSAGE_BYTES {
        return Err(format!(
            "the message text is longer than {MAX_MESSAGE_BYTES} bytes"
        ));
    }
    let state = running_invocation(
        work_dir,
        stage_id,
        &request.unit_id,
        &request.invocation_id,
        request.provider,
    )?;
    let dir = store::invocation_dir(work_dir, stage_id, &state.manifest.invocation_id);
    let message = ControlMessage {
        message_id: request.message_id.clone(),
        delivery: request.delivery,
        text: request.text.clone(),
        sha256: sha256_hex(request.text.as_bytes()),
        accepted_at: Utc::now(),
    };
    match store::write_message(&dir, &message).map_err(|error| unreadable(stage_id, &error))? {
        MessageWrite::Stored | MessageWrite::AlreadyStored => Ok(format!(
            "message {} accepted for {}",
            request.message_id, request.invocation_id
        )),
        MessageWrite::Conflict => Err(format!(
            "message id '{}' was already used for different text",
            request.message_id
        )),
    }
}

/// Requests cancellation of the unit's running invocation, which
/// `invocation_id` must name when given; `Ok` is the ledger note. A second
/// cancel keeps the first request and is `Ok`.
pub fn accept_cancel(
    work_dir: &std::path::Path,
    stage_id: &str,
    request: &CancelRequestIn,
    by: &str,
) -> Result<String, String> {
    check_stage_id(stage_id)?;
    check_id("unit", &request.unit_id, validate_unit_id)?;
    let reason = request.reason.trim();
    if reason.is_empty() {
        return Err("the cancel reason is empty".to_string());
    }
    if reason.len() > MAX_CANCEL_REASON_BYTES {
        return Err(format!(
            "the cancel reason is longer than {MAX_CANCEL_REASON_BYTES} bytes"
        ));
    }
    let state = match &request.invocation_id {
        Some(invocation_id) => {
            check_id("invocation", invocation_id, validate_invocation_id)?;
            running_invocation(
                work_dir,
                stage_id,
                &request.unit_id,
                invocation_id,
                request.provider,
            )?
        }
        None => unit_running(work_dir, stage_id, &request.unit_id, request.provider)?,
    };
    let invocation_id = &state.manifest.invocation_id;
    let dir = store::invocation_dir(work_dir, stage_id, invocation_id);
    let cancel = CancelRequest {
        reason: reason.to_string(),
        requested_at: Utc::now(),
        by: by.to_string(),
    };
    store::write_cancel(&dir, &cancel).map_err(|error| unreadable(stage_id, &error))?;
    Ok(format!("cancel requested for {invocation_id}"))
}

/// The unit's running invocation when it is `invocation_id` and runs under
/// `provider`.
fn running_invocation(
    work_dir: &std::path::Path,
    stage_id: &str,
    unit_id: &str,
    invocation_id: &str,
    provider: Provider,
) -> Result<NativeUnitState, String> {
    match live_record(work_dir, stage_id, unit_id)? {
        Some(state) if state.manifest.invocation_id == invocation_id => {
            same_provider(state, provider, unit_id)
        }
        _ => Err(format!(
            "{invocation_id} is not the running invocation of {unit_id}"
        )),
    }
}

/// The unit's running invocation when it runs under `provider`.
fn unit_running(
    work_dir: &std::path::Path,
    stage_id: &str,
    unit_id: &str,
    provider: Provider,
) -> Result<NativeUnitState, String> {
    match live_record(work_dir, stage_id, unit_id)? {
        Some(state) => same_provider(state, provider, unit_id),
        None => Err(format!("unit {unit_id} has no running native worker")),
    }
}

/// The unit's unreleased record when it is not terminal. The newest by
/// `created_at` can be an ended one after the wall clock stepped back.
fn live_record(
    work_dir: &std::path::Path,
    stage_id: &str,
    unit_id: &str,
) -> Result<Option<NativeUnitState>, String> {
    let record = unreleased_record(work_dir, stage_id, unit_id)?;
    Ok(record.filter(|state| state.phase != Phase::Terminal))
}

fn same_provider(
    state: NativeUnitState,
    provider: Provider,
    unit_id: &str,
) -> Result<NativeUnitState, String> {
    if state.manifest.provider == provider {
        Ok(state)
    } else {
        Err(provider_mismatch(
            provider,
            state.manifest.provider,
            unit_id,
        ))
    }
}
