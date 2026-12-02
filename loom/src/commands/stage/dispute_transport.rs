//! The transport every `loom stage dispute-*` command shares.
//!
//! None of them mutates stage state. In relay mode the dispute becomes a relay
//! ticket; otherwise it goes to the daemon's Unix socket as a structured RPC,
//! and a caller that may not use the socket queues it on the worktree spool.
//! The daemon writes `<state-dir>/disputes/<stage>/<n>/request.md`,
//! transitions the stage to `NeedsAdjudication`, and returns an allocated id.
//!
//! See `loom/src/stage_service/dispute.rs` and `dispute_kinds.rs` for the
//! server-side handlers and `loom/src/models/dispute.rs` for the on-disk schema.

use anyhow::{bail, Context, Result};
use std::path::Path;

use crate::daemon::{
    current_session_id, try_send_request, user_credential, DaemonReach, Request, Response,
};
use crate::fs::stage_request::{append_to_spool, spool_path, spool_target_from_cwd};
use crate::models::dispute::{CriterionField, CriterionTarget, DisputeKind, FileReplacement};
use crate::relay::emit::{RelayContext, RelayMode, RelaySink};
use crate::relay::RequestKind;
use crate::stage_service::StageRequest;

/// One dispute on its way to the daemon. A criterion dispute travels as
/// `DisputeCriteria`, every other kind as `FileDispute`: an impact-test
/// dispute too, though `dispute-criteria --field impact-tests` files it.
pub(super) struct Dispute {
    stage_id: String,
    kind: DisputeKind,
    reason: String,
    evidence_commit: Option<String>,
    /// Criterion disputes only: the captured failure output.
    failure_output: Option<String>,
}

impl Dispute {
    /// `loom stage dispute-criteria`.
    pub(super) fn criterion(
        stage_id: String,
        target: CriterionTarget,
        reason: String,
        evidence_commit: Option<String>,
        failure_output: Option<String>,
    ) -> Self {
        Self {
            stage_id,
            kind: DisputeKind::from_target(target),
            reason,
            evidence_commit,
            failure_output,
        }
    }

    /// `loom stage dispute-findings`, `dispute-contract`, `dispute-integrity`
    /// or `dispute-criteria --field impact-tests`.
    pub(super) fn of_kind(
        stage_id: String,
        kind: DisputeKind,
        reason: String,
        evidence_commit: Option<String>,
    ) -> Self {
        Self {
            stage_id,
            kind,
            reason,
            evidence_commit,
            failure_output: None,
        }
    }

    /// The spool line and relay payload: the RPC without its stage and session.
    pub(super) fn queued(&self) -> StageRequest {
        let reason = self.reason.clone();
        let evidence_commit = self.evidence_commit.clone();
        match &self.kind {
            DisputeKind::Criterion {
                criterion_indices,
                field,
                owner_stage,
            } => StageRequest::Dispute {
                field: *field,
                criterion_indices: criterion_indices.clone(),
                owner_stage: owner_stage.clone(),
                reason,
                evidence_commit,
                failure_output: self.failure_output.clone(),
            },
            kind => StageRequest::FileDispute {
                kind: kind.clone(),
                reason,
                evidence_commit,
            },
        }
    }

    /// What the confirmation says about a contract dispute's replacement files.
    fn replacement_note(&self) -> Option<String> {
        let DisputeKind::Contract { replacements, .. } = &self.kind else {
            return None;
        };
        if replacements.is_empty() {
            return None;
        }
        let files: Vec<String> = replacements
            .iter()
            .map(|r| format!("{} ({} bytes)", r.file, r.content.len()))
            .collect();
        Some(format!(
            "Replacements attached: {}; the daemon writes each into the worktree if the \
             adjudicator accepts its contracts.",
            files.join(", ")
        ))
    }

    /// The RPC the daemon expects.
    ///
    /// A missing or unreadable token is the NORMAL case here, not an error: the
    /// agent that needs this command most is the one the sandbox denies the
    /// read to (S-1). It names the session it is running inside instead, and
    /// the daemon authorizes it by the connection.
    fn rpc(&self, work_dir: &Path) -> Request {
        let auth_token = user_credential(work_dir);
        let stage_id = self.stage_id.clone();
        let session_id = current_session_id();
        let reason = self.reason.clone();
        let evidence_commit = self.evidence_commit.clone();
        match &self.kind {
            DisputeKind::Criterion {
                criterion_indices,
                field,
                owner_stage,
            } => Request::DisputeCriteria {
                auth_token,
                stage_id,
                session_id,
                field: *field,
                criterion_indices: criterion_indices.clone(),
                owner_stage: owner_stage.clone(),
                reason,
                evidence_commit,
                failure_output: self.failure_output.clone(),
            },
            kind => Request::FileDispute {
                auth_token,
                stage_id,
                session_id,
                kind: kind.clone(),
                reason,
                evidence_commit,
            },
        }
    }

    fn wording(&self) -> Wording {
        let (subject, stands, command) = self.subject();
        let (successor, rpc, relay_kind) = match self.kind {
            DisputeKind::Criterion { .. } => (
                "against the amended criteria",
                "DisputeCriteria",
                RequestKind::Dispute,
            ),
            DisputeKind::Findings { .. }
            | DisputeKind::Integrity { .. }
            | DisputeKind::ImpactTests { .. } => (
                "with the verdict applied, unless the verdict accepts this dispute (for findings: upholds \
                 none) and loom's rerun of the completion of the tree your latest `loom stage complete` ran \
                 on passes, when loom completes the stage without one",
                "FileDispute",
                RequestKind::FileDispute,
            ),
            _ => (
                "with the verdict applied",
                "FileDispute",
                RequestKind::FileDispute,
            ),
        };
        Wording {
            subject,
            stands,
            successor,
            command,
            rpc,
            relay_kind,
        }
    }

    /// What the dispute names, the refusal's `stands` phrase, and its command.
    fn subject(&self) -> (String, &'static str, &'static str) {
        match &self.kind {
            DisputeKind::Criterion {
                criterion_indices,
                field,
                owner_stage,
            } => (
                criterion_subject(*field, criterion_indices, owner_stage.as_deref()),
                "The criterion stands",
                "stage dispute-criteria",
            ),
            DisputeKind::Findings { finding_ids, .. } => (
                format!("findings {}", finding_ids.join(", ")),
                "The findings stand",
                "stage dispute-findings",
            ),
            DisputeKind::Contract {
                contract_ids,
                replacements,
            } => (
                contract_subject(contract_ids, replacements),
                "The disputed contracts stand",
                "stage dispute-contract",
            ),
            DisputeKind::Integrity { event_ids, .. } => (
                format!("integrity events {}", event_ids.join(", ")),
                "The integrity events stand",
                "stage dispute-integrity",
            ),
            DisputeKind::ImpactTests { test_ids, .. } => (
                format!("impact tests {}", test_ids.join(", ")),
                "The impact-test failures stand",
                "stage dispute-criteria",
            ),
            // Loom files this kind itself; no command sends it, and the
            // daemon refuses it from every transport.
            DisputeKind::FreezeRefusal { .. } => (
                "the refused contract freeze".to_string(),
                "The refused freeze is with the adjudicator; this session's turn is over.",
                "stage contracts freeze",
            ),
        }
    }
}

/// `contract a`, `contracts a, b`, and `with replacements for <file>, ...`
/// when the filing replaces frozen files.
fn contract_subject(ids: &[String], replacements: &[FileReplacement]) -> String {
    let noun = if ids.len() == 1 {
        "contract"
    } else {
        "contracts"
    };
    let mut subject = format!("{noun} {}", ids.join(", "));
    if !replacements.is_empty() {
        let files: Vec<&str> = replacements.iter().map(|r| r.file.as_str()).collect();
        subject.push_str(&format!(" with replacements for {}", files.join(", ")));
    }
    subject
}

/// `criterion 13`, `criteria 13, 14`, `wiring 1, 2`, or `stage 'a' wiring 3`
/// for another stage's wiring.
fn criterion_subject(field: CriterionField, indices: &[usize], owner: Option<&str>) -> String {
    let list = indices
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    if let Some(owner) = owner {
        return format!("stage '{owner}' {} {list}", field.as_str());
    }
    match field {
        CriterionField::Acceptance if indices.len() == 1 => format!("criterion {list}"),
        CriterionField::Acceptance => format!("criteria {list}"),
        other => format!("{} {list}", other.as_str()),
    }
}

/// How the commands name a dispute, and the relay kind it travels as.
struct Wording {
    /// What the confirmation says was disputed: `criteria 2, 3`.
    subject: String,
    /// The refusal when no daemon listens ends `<stands> until a daemon is running.`
    stands: &'static str,
    /// What the fresh session starts against once the verdict is applied.
    successor: &'static str,
    /// The command a relay notice names.
    command: &'static str,
    /// The RPC an unexpected answer is reported against.
    rpc: &'static str,
    relay_kind: RequestKind,
}

/// In Relay mode the dispute goes to the relay hook; otherwise the daemon
/// socket (see [`send_via_socket`]).
pub(super) fn send(
    dispute: Dispute,
    relay_mode: RelayMode,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    if let RelayMode::Relay(context) = relay_mode {
        return send_via_relay(&dispute, &context, cwd, sink);
    }
    send_via_socket(&dispute)
}

/// The three ways the daemon can be reached call for three different answers.
/// With nothing listening the dispute simply cannot be filed: it is the daemon
/// that writes `<state-dir>/disputes/<stage>/<n>/request.md` and moves the stage to
/// `NeedsAdjudication`, so there is no local fallback to take here the way
/// `loom stage block` has one. `Unreachable` is different — it says nothing
/// about the daemon, only that this process may not use unix sockets — so it
/// queues the dispute rather than concluding there is no daemon (see
/// [`queue_dispute`]).
fn send_via_socket(dispute: &Dispute) -> Result<()> {
    let work_dir = crate::commands::common::work_dir_path()?;
    let wording = dispute.wording();
    match try_send_request(&work_dir, &dispute.rpc(&work_dir))? {
        DaemonReach::Answered(response) => handle_response(dispute, &wording, response),
        DaemonReach::NotListening => bail!(
            "No daemon is listening on the state directory's orchestrator.sock, so the dispute \
             cannot be filed. {} until a daemon is running.",
            wording.stands
        ),
        DaemonReach::Unreachable => queue_dispute(&dispute.stage_id, &dispute.queued()),
    }
}

/// Relay a dispute instead of filing it over the daemon socket.
fn send_via_relay(
    dispute: &Dispute,
    context: &RelayContext,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    let wording = dispute.wording();
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    context.check(wording.relay_kind, Some(&dispute.stage_id), cwd, uid)?;

    let payload =
        serde_json::to_value(dispute.queued()).context("failed to serialize dispute request")?;
    if let Some(note) = dispute.replacement_note() {
        writeln!(sink.stderr(), "{note}").context("failed to write the replacement note")?;
    }
    context.emit(wording.relay_kind, payload, wording.command, true, sink)?;
    Ok(())
}

/// Queue a dispute for the daemon to file, for the caller that cannot reach it.
///
/// Queueing does not weaken the authorization the RPC path establishes: the
/// daemon still runs the same handler, still enforces the id and
/// dispute-budget checks, and still attributes the dispute to the worktree it
/// drained it from rather than to anything the request claims about itself.
fn queue_dispute(stage_id: &str, request: &StageRequest) -> Result<()> {
    let worktree_root = spool_target_from_cwd()?;
    append_to_spool(&worktree_root, request)?;

    println!("Queued a dispute for stage '{stage_id}' for the loom daemon to file.");
    println!("Queued at: {}", spool_path(&worktree_root).display());
    println!();
    // No id to print, and inventing one would be worse than saying so: ids are
    // allocated by the daemon at filing time, under the per-stage lock that
    // makes them sequential.
    println!(
        "There is no dispute id yet — the daemon allocates one when it files the dispute \
         on its next poll. Run `loom status` to watch the stage reach NeedsAdjudication."
    );
    Ok(())
}

/// Interpret the daemon's answer. A live daemon's refusal is authoritative and
/// reported verbatim — there is no local fallback to defer to (see the
/// `NotListening` arm in [`send_via_socket`]).
fn handle_response(dispute: &Dispute, wording: &Wording, response: Response) -> Result<()> {
    let stage_id = &dispute.stage_id;
    match response {
        Response::DisputeCreated { id } => {
            println!(
                "Filed dispute #{id} for stage '{stage_id}' ({}).",
                wording.subject
            );
            println!("Reason: {}", dispute.reason);
            if let Some(note) = dispute.replacement_note() {
                println!("{note}");
            }
            println!();
            println!(
                "The stage is now in NeedsAdjudication and this session's turn is over. When \
                 the verdict is applied, or when the dispute escalates to human review, the \
                 daemon writes this session's handoff and retires it; a verdict then starts a \
                 fresh session {}. Do not continue working the stage and do not \
                 run `loom stage complete` — this session may end now.",
                wording.successor
            );
            Ok(())
        }
        Response::Error { message } => {
            bail!("Daemon refused dispute: {message}")
        }
        Response::AuthenticationFailed => {
            bail!(
                "Daemon refused this dispute: it accepted no credential and could not confirm \
                 this process is running inside the session that owns stage '{stage_id}'. \
                 Check that the loom daemon is running and that this is that session"
            )
        }
        other => bail!("Unexpected daemon response to {}: {other:?}", wording.rpc),
    }
}
