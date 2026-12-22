//! Apply lead-issued native worker commands while holding stage admission.

use std::path::Path;

use crate::fs::stage_admission::lock_for_daemon;
use crate::models::session::Session;
use crate::models::stage::{Stage, StageStatus};
use crate::native_worker::admission::{
    accept_cancel, accept_message, admit_start, unit_list, AdmissionOutcome, CancelRequestIn,
    MessageRequest, StartRequest,
};
use crate::relay::WorkerControlPayload;

use super::apply::require_owner;
use super::unit_amend::{self, AmendRequest};
use super::{InboxHost, Settle};

pub(super) fn apply_worker_control(
    host: &dyn InboxHost,
    stage_id: &str,
    record: &Session,
    payload: WorkerControlPayload,
) -> Settle {
    let work_dir = host.work_dir();
    if let Err(reason) = checked_stage(work_dir, stage_id, record, &payload) {
        return Settle::Refused(reason);
    }
    let _lock = match lock_for_daemon(work_dir, stage_id) {
        Ok(fd) => fd,
        Err(_) => {
            return Settle::Refused(format!(
                "another loom command is changing stage '{stage_id}'; repeat the command in a moment"
            ));
        }
    };
    // Reload under the lock: a `loom stage reset` holds this lock while it
    // rewrites the status, so only a stage read here is still Executing.
    let stage = match checked_stage(work_dir, stage_id, record, &payload) {
        Ok(stage) => stage,
        Err(reason) => return Settle::Refused(reason),
    };
    settle(match payload {
        start @ WorkerControlPayload::Start { .. } => {
            apply_start_payload(work_dir, &stage, record, start)
        }
        amend @ WorkerControlPayload::AmendUnit { .. } => {
            apply_amend_payload(work_dir, &stage, amend)
        }
        other => apply_running(work_dir, stage_id, record, other),
    })
}

fn apply_start_payload(
    work_dir: &Path,
    stage: &Stage,
    record: &Session,
    payload: WorkerControlPayload,
) -> Result<String, String> {
    let WorkerControlPayload::Start {
        unit_id,
        brief_path,
        brief_sha256,
        model,
        effort,
        after,
        provider,
    } = payload
    else {
        unreachable!("only a start reaches apply_start_payload")
    };
    let request = StartRequest {
        unit_id,
        brief_path,
        brief_sha256,
        model,
        effort,
        after,
        provider,
    };
    apply_start(work_dir, stage, record, &request)
}

fn apply_amend_payload(
    work_dir: &Path,
    stage: &Stage,
    payload: WorkerControlPayload,
) -> Result<String, String> {
    let WorkerControlPayload::AmendUnit {
        stage_id,
        unit_id,
        owns,
        creates,
        changes,
    } = payload
    else {
        unreachable!("only an amend reaches apply_amend_payload")
    };
    if stage_id != stage.id {
        return Err("the amend names another stage".to_string());
    }
    let request = AmendRequest {
        unit_id: &unit_id,
        owns: &owns,
        creates: &creates,
        changes: &changes,
    };
    unit_amend::apply_amend(work_dir, stage, request)
}

/// The stage as loaded now, once `record` owns it; a Start and an AmendUnit
/// also need it Executing. Message and Cancel apply in every status.
fn checked_stage(
    work_dir: &Path,
    stage_id: &str,
    record: &Session,
    payload: &WorkerControlPayload,
) -> Result<Stage, String> {
    let stage = require_owner(work_dir, stage_id, record)?;
    let rule = match payload {
        WorkerControlPayload::Start { .. } => "a native worker starts only while its stage runs",
        WorkerControlPayload::AmendUnit { .. } => {
            "unit claims are amended only while the stage runs"
        }
        WorkerControlPayload::Message { .. } | WorkerControlPayload::Cancel { .. } => {
            return Ok(stage);
        }
    };
    if stage.status != StageStatus::Executing {
        return Err(format!(
            "stage '{stage_id}' is {:?}, not Executing; {rule}",
            stage.status
        ));
    }
    Ok(stage)
}

fn settle(result: Result<String, String>) -> Settle {
    match result {
        Ok(note) => Settle::Applied(Some(note)),
        Err(reason) => Settle::Refused(reason),
    }
}

fn apply_start(
    work_dir: &Path,
    stage: &Stage,
    record: &Session,
    request: &StartRequest,
) -> Result<String, String> {
    let unit = &request.unit_id;
    match admit_start(work_dir, stage, &record.id, request)? {
        AdmissionOutcome::Admitted { invocation_id } if !request.after.is_empty() => {
            let after = unit_list(request.after.iter().map(String::as_str));
            Ok(format!(
                "native worker {unit} queued as {invocation_id} after {after}"
            ))
        }
        AdmissionOutcome::Admitted { invocation_id } => {
            Ok(format!("native worker {unit} admitted as {invocation_id}"))
        }
        AdmissionOutcome::AlreadyAdmitted { invocation_id } => Ok(format!(
            "native worker {unit} already admitted as {invocation_id}"
        )),
    }
}

fn apply_running(
    work_dir: &Path,
    stage_id: &str,
    record: &Session,
    payload: WorkerControlPayload,
) -> Result<String, String> {
    match payload {
        WorkerControlPayload::Message {
            unit_id,
            invocation_id,
            message_id,
            delivery,
            text,
            provider,
        } => accept_message(
            work_dir,
            stage_id,
            &MessageRequest {
                unit_id,
                invocation_id,
                message_id,
                delivery,
                text,
                provider,
            },
        ),
        WorkerControlPayload::Cancel {
            unit_id,
            invocation_id,
            reason,
            provider,
        } => accept_cancel(
            work_dir,
            stage_id,
            &CancelRequestIn {
                unit_id,
                invocation_id: Some(invocation_id),
                reason,
                provider,
            },
            &format!("lead:{}", record.id),
        ),
        WorkerControlPayload::Start { .. } | WorkerControlPayload::AmendUnit { .. } => {
            unreachable!("handled by apply_worker_control")
        }
    }
}
