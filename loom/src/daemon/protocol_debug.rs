//! `Debug` for [`Request`]: every credential and every agent-written text is
//! redacted, so a request can be logged.

use std::fmt;

use super::Request;

/// Render a request whose only field is its credential: name it, redact that.
fn credential_only(formatter: &mut fmt::Formatter<'_>, name: &str) -> fmt::Result {
    write!(formatter, "{name} {{ auth_token: [REDACTED] }}")
}

fn debug_dispute(request: &Request, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    let Request::DisputeCriteria {
        stage_id,
        session_id,
        field,
        criterion_indices,
        owner_stage,
        more_owners,
        evidence_commit,
        ..
    } = request
    else {
        unreachable!("debug_dispute called for another request variant")
    };
    formatter
        .debug_struct("DisputeCriteria")
        .field("auth_token", &"[REDACTED]")
        .field("stage_id", stage_id)
        .field("session_id", session_id)
        .field("criterion_indices", criterion_indices)
        .field("owner_stage", owner_stage)
        .field("more_owners", more_owners)
        .field("field", field)
        .field("reason", &"[REDACTED]")
        .field("evidence_commit", evidence_commit)
        .field("failure_output", &"[REDACTED]")
        .finish()
}

/// The disputed ids and their evidence are agent-written, so only the kind is
/// shown.
fn debug_file_dispute(request: &Request, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    let Request::FileDispute {
        stage_id,
        session_id,
        kind,
        evidence_commit,
        ..
    } = request
    else {
        unreachable!("debug_file_dispute called for another request variant")
    };
    formatter
        .debug_struct("FileDispute")
        .field("auth_token", &"[REDACTED]")
        .field("stage_id", stage_id)
        .field("session_id", session_id)
        .field("kind", &kind.name())
        .field("reason", &"[REDACTED]")
        .field("evidence_commit", evidence_commit)
        .finish()
}

fn debug_freeze(request: &Request, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    let Request::FreezeContracts {
        stage_id,
        session_id,
        head,
        tree_digest,
        choices,
        ..
    } = request
    else {
        unreachable!("debug_freeze called for another request variant")
    };
    formatter
        .debug_struct("FreezeContracts")
        .field("auth_token", &"[REDACTED]")
        .field("stage_id", stage_id)
        .field("session_id", session_id)
        .field("head", head)
        .field("tree_digest", tree_digest)
        // Writer text: only the count is logged.
        .field("choices", &choices.len())
        .finish()
}

impl fmt::Debug for Request {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Request::SubscribeStatus { .. } => credential_only(formatter, "SubscribeStatus"),
            Request::SubscribeLogs { .. } => credential_only(formatter, "SubscribeLogs"),
            Request::Stop { .. } => credential_only(formatter, "Stop"),
            Request::Unsubscribe { .. } => credential_only(formatter, "Unsubscribe"),
            Request::Ping { .. } => credential_only(formatter, "Ping"),
            Request::DisputeCriteria { .. } => debug_dispute(self, formatter),
            Request::FileDispute { .. } => debug_file_dispute(self, formatter),
            Request::BlockStage {
                stage_id,
                session_id,
                ..
            } => formatter
                .debug_struct("BlockStage")
                .field("auth_token", &"[REDACTED]")
                .field("stage_id", stage_id)
                .field("session_id", session_id)
                .field("reason", &"[REDACTED]")
                .finish(),
            Request::FreezeContracts { .. } => debug_freeze(self, formatter),
            Request::ObserveChanges {
                stage_id,
                session_id,
                ..
            } => formatter
                .debug_struct("ObserveChanges")
                .field("auth_token", &"[REDACTED]")
                .field("stage_id", stage_id)
                .field("session_id", session_id)
                .finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::dispute::CriterionField;

    #[test]
    fn dispute_criteria_debug_names_the_field() {
        let request = Request::DisputeCriteria {
            auth_token: "secret".to_string(),
            stage_id: "stage".to_string(),
            session_id: "session-1".to_string(),
            field: CriterionField::WiringTests,
            criterion_indices: vec![0],
            owner_stage: None,
            more_owners: Vec::new(),
            reason: "private reason".to_string(),
            evidence_commit: None,
            failure_output: None,
        };

        let output = format!("{request:?}");

        assert!(output.contains("field: WiringTests"), "{output}");
        assert!(!output.contains("secret"), "{output}");
    }
}
