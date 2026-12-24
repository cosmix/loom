//! Stage-control dispatch after relay ownership checks.

use super::super::{freeze, Settle};
use crate::models::session::Session;
use crate::plan::schema::ContractChoices;
use crate::stage_service::{handle_freeze_contracts, Response, StageRequest};
use std::path::Path;

pub(super) fn dispatch_stage_request(
    work_dir: &Path,
    stage_id: &str,
    record: &Session,
    request: StageRequest,
    request_id: &str,
) -> anyhow::Result<Response> {
    match request {
        StageRequest::Block { reason } => crate::stage_service::handle_agent_block_for_session(
            work_dir,
            stage_id,
            &reason,
            Some(&record.id),
        ),
        dispute @ StageRequest::Dispute { .. } => {
            dispatch_criteria(work_dir, stage_id, dispute, (&record.id, request_id))
        }
        StageRequest::FreezeContracts { .. } => unreachable!("freeze settled by caller"),
        StageRequest::FileDispute {
            kind,
            reason,
            evidence_commit,
        } => crate::stage_service::handle_file_dispute_for_session(
            work_dir,
            stage_id,
            kind,
            reason,
            evidence_commit,
            (Some(request_id), Some(&record.id)),
        ),
    }
}

/// File the criterion dispute `request` relayed.
fn dispatch_criteria(
    work_dir: &Path,
    stage_id: &str,
    request: StageRequest,
    (session_id, request_id): (&str, &str),
) -> anyhow::Result<Response> {
    let StageRequest::Dispute {
        field,
        criterion_indices,
        owner_stage,
        more_owners,
        reason,
        evidence_commit,
        failure_output,
    } = request
    else {
        anyhow::bail!("not a criterion dispute request");
    };
    crate::stage_service::handle_dispute_criteria_for_session(
        work_dir,
        stage_id,
        crate::models::dispute::CriterionTarget {
            field,
            criterion_indices,
            owner_stage,
            more_owners,
        },
        reason,
        evidence_commit,
        failure_output,
        (Some(request_id), Some(session_id)),
    )
}

pub(super) fn settle_freeze(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    request_id: &str,
    (head, tree_digest): (&str, &str),
    choices: &ContractChoices,
) -> Settle {
    let queued = handle_freeze_contracts(
        work_dir,
        stage_id,
        session_id,
        head,
        tree_digest,
        request_id,
        choices,
    );
    freeze::settle(work_dir, stage_id, session_id, request_id, queued)
}
