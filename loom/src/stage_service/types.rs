//! What a stage agent can ask the daemon to do on its behalf.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::models::dispute::{CriterionField, DisputeKind, OwnerEntries};
use crate::plan::schema::ContractChoices;

/// One queued stage-control request, mirroring the `Request::BlockStage`,
/// `Request::DisputeCriteria`, `Request::FileDispute` and
/// `Request::FreezeContracts` RPCs field for field.
///
/// The spool envelope carries the session as an ownership precondition; the
/// stage is derived from the worktree rather than from the request payload.
///
/// Decoding refuses any key a variant does not declare, so a request shaped
/// for another version (a freeze carrying session-made `reports`) is refused
/// instead of being read as a request it does not mean.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case", deny_unknown_fields)]
pub enum StageRequest {
    /// `loom stage block <id> "<reason>"`.
    Block { reason: String },
    /// `loom stage dispute-criteria <id> --field <f> --criterion-index N [--criterion-index N ...] --reason "..."`.
    Dispute {
        field: CriterionField,
        criterion_indices: Vec<usize>,
        /// See `Request::DisputeCriteria::owner_stage`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner_stage: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        more_owners: Vec<OwnerEntries>,
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        evidence_commit: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failure_output: Option<String>,
    },
    /// `loom stage contracts freeze <id> [--test ..] [--runner ..] [--cwd ..]`:
    /// run the contracts on the host against the tree the session saw, then
    /// freeze them. `choices` holds this call's flags only; the daemon merges
    /// them with the ones it saved.
    FreezeContracts {
        head: String,
        tree_digest: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        choices: ContractChoices,
    },
    /// `loom stage dispute-findings|dispute-contract|dispute-integrity <id> ...`, and
    /// `loom stage dispute-criteria --field impact-tests --test <id> ...`.
    FileDispute {
        kind: DisputeKind,
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        evidence_commit: Option<String>,
    },
}

impl StageRequest {
    /// Short label for logs: enough to tell an operator which command a
    /// drained line came from, without reproducing an agent-written reason
    /// into every log record.
    pub fn kind(&self) -> &'static str {
        match self {
            StageRequest::Block { .. } => "block",
            StageRequest::Dispute { .. } => "dispute",
            StageRequest::FreezeContracts { .. } => "freeze_contracts",
            StageRequest::FileDispute { .. } => "file_dispute",
        }
    }
}

/// An append identity survives retries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedRequest {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(flatten)]
    pub payload: StageRequest,
}
impl QueuedRequest {
    pub fn new(payload: StageRequest) -> Self {
        Self {
            request_id: uuid::Uuid::new_v4().simple().to_string(),
            session_id: None,
            payload,
        }
    }
    pub fn identity(&self) -> String {
        let payload = serde_json::to_vec(&self.payload).expect("serializable stage request");
        let session = self.session_id.as_deref().unwrap_or_default().as_bytes();
        crate::utils::sha256_hex(&[self.request_id.as_bytes(), session, &payload].concat())
    }
}
