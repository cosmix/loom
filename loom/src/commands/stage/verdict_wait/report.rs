//! Rendering of what `loom stage verdict --wait` prints. Every text taken from
//! a dispute file is stripped of control characters, and continuation lines
//! are indented so they cannot pass for a line of the report.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::amended::{amended_lines, current_lists};
use super::refused_filing::RefusedFiling;
use super::WaitRequest;
use crate::commands::verify::unreturned_workers;
use crate::models::dispute::{
    applied_marker, strip_control, truncate_to_byte_limit, verdict_file, ContractRulingKind,
    DisputeRequest, DisputeVerdict, DisputeVerdictRecord,
};
use crate::models::stage::Stage;
use crate::orchestrator::adjudication::session::read_request;
use crate::orchestrator::adjudication::{feedback, read_verdict_record};
use crate::orchestrator::Orchestrator;
use crate::subagent_lifecycle::store::ChildDisposition;
use crate::verify::contracts::store::load_freeze;

const MAX_REASONING_BYTES: usize = 2048;

/// A dispute of the round with a verdict file that parses.
pub(super) struct Ruled {
    pub(super) id: u32,
    pub(super) request: Option<DisputeRequest>,
    pub(super) record: DisputeVerdictRecord,
}

/// The report of a resumed session; `stage` is the stage as just observed.
pub(super) fn resumed(work_dir: &Path, stage: &Stage, ids: &[u32]) -> String {
    let ruled = load_ruled(work_dir, &stage.id, ids);
    let mut out = format!(
        "resumed: stage {} is Executing again with this session. What follows replaces what \
         your\nsignal said about these entries.\n",
        stage.id
    );
    out.push_str(&sections(&ruled));
    out.push_str(&current_lists(work_dir, stage, &ruled));
    if ruled.iter().any(accepts_a_contract) {
        out.push_str(&frozen_files(work_dir, &stage.id));
    }
    out.push_str(&feedback_section(work_dir, &stage.id));
    out.trim_end().to_string()
}

pub(super) fn pending(work_dir: &Path, stage_id: &str, ids: &[u32], secs: u64) -> String {
    let root = work_dir.join("disputes");
    let applied: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|id| applied_marker(&root, stage_id, *id).exists())
        .collect();
    format!(
        "pending: {} of {} disputes of stage {stage_id} have an applied verdict.\n{}{}",
        applied.len(),
        ids.len(),
        sections(&load_ruled(work_dir, stage_id, &applied)),
        rerun(stage_id, secs),
    )
}

/// The deadline passed while the stage dispute lock stayed held.
pub(super) fn busy(stage_id: &str, secs: u64) -> String {
    format!(
        "applying: the dispute lock of stage {stage_id} is still held: a verdict is being \
         applied or a dispute filed.\n{}",
        rerun(stage_id, secs)
    )
}

fn rerun(stage_id: &str, secs: u64) -> String {
    format!(
        "A rerun is required: run `loom stage verdict {stage_id} --wait {secs}` again now, in \
         this turn."
    )
}

/// The refusal when no dispute is open; `crashed` names requests whose filing
/// stopped before the stage write that publishes them. A `refused` filing is
/// named first: the daemon already said why nothing is open.
pub(super) fn no_open_dispute(
    stage_id: &str,
    crashed: &[u32],
    refused: Option<&RefusedFiling>,
) -> String {
    let rerun = format!("then run `loom stage verdict {stage_id} --wait <secs>` again");
    if let Some(filing) = refused {
        let short: String = filing.id.chars().take(8).collect();
        return format!(
            "refused: no open dispute: your dispute filing {} was refused by the daemon: {}. Fix \
             what the refusal names and file the dispute again (one filing, every affected id), \
             confirm it with `loom request status <id> --wait 90`, {rerun}",
            strip_control(&short, &[]),
            strip_control(&filing.reason, &[]),
        );
    }
    if crashed.is_empty() {
        return format!(
            "refused: no open dispute: confirm the filing with `loom request status <id> \
             --wait 90`, {rerun}"
        );
    }
    let ids: Vec<String> = crashed.iter().map(u32::to_string).collect();
    format!(
        "refused: no open dispute: the filing of dispute {} of stage {stage_id} stopped before \
         the daemon published it, so no verdict will come for it. Check the filing with `loom \
         request status <id> --wait 90` and file the dispute again, {rerun}",
        ids.join(", ")
    )
}

/// Why this session may not wait while a worker is out, checked before any
/// lease is taken.
pub(super) fn worker_refusal(request: &WaitRequest<'_>) -> Option<String> {
    worker_out(request).map(|out| {
        format!(
            "refused: {out}; wait for every worker with `loom subagents watch`, then run this \
             again. If it has in fact returned, end your turn: the daemon replaces this session \
             at the verdict"
        )
    })
}

/// What is still out of this session's workers, or `None` when nothing is.
///
/// The lifecycle journal records a Claude subagent only when it stops, so
/// `session_child_disposition_in` cannot see one that is still working; the
/// start ledger can. This is the evidence `loom check` refuses on, except that
/// a reviewer counts here too, because the session is about to block.
fn worker_out(request: &WaitRequest<'_>) -> Option<String> {
    let (work_dir, stage_id, session_id) = (request.work_dir, request.stage_id, request.session_id);
    let subagents: Vec<String> = unreturned_workers(work_dir, stage_id, session_id)
        .into_iter()
        .map(|(agent_type, agent_id)| format!("{agent_type} {agent_id}"))
        .collect();
    if !subagents.is_empty() {
        return Some(format!(
            "a worker of this session is still out ({})",
            subagents.join(", ")
        ));
    }
    match Orchestrator::session_child_disposition_in(work_dir, stage_id, session_id) {
        ChildDisposition::NoChildren => None,
        ChildDisposition::Active => Some("a worker of this session is still out".to_string()),
        ChildDisposition::Unknown(reason) => Some(format!(
            "whether a worker of this session is still out is unknown ({reason})"
        )),
    }
}

pub(super) fn retired(work_dir: &Path, stage_id: &str, ids: &[u32], reason: &str) -> String {
    format!(
        "retired: {reason}.\n{}End your turn now and make no further edits.",
        sections(&load_ruled(work_dir, stage_id, ids)),
    )
}

fn load_ruled(work_dir: &Path, stage_id: &str, ids: &[u32]) -> Vec<Ruled> {
    let root = work_dir.join("disputes");
    ids.iter()
        .filter_map(|&id| {
            let record = read_verdict_record(&verdict_file(&root, stage_id, id)).ok()?;
            let request = read_request(work_dir, stage_id, id).ok();
            Some(Ruled {
                id,
                request,
                record,
            })
        })
        .collect()
}

fn sections(ruled: &[Ruled]) -> String {
    ruled.iter().map(section).collect()
}

fn section(ruled: &Ruled) -> String {
    let kind = ruled
        .request
        .as_ref()
        .map_or("unknown", |request| request.kind.name());
    let verdict = &ruled.record.verdict;
    let mut out = format!("dispute {} ({kind}): {}\n", ruled.id, label(verdict));
    match verdict {
        DisputeVerdict::Accept { reasoning, .. } | DisputeVerdict::Reject { reasoning, .. } => {
            let kept = strip_control(reasoning, &['\n', '\t']);
            let cut = truncate_to_byte_limit(&kept, MAX_REASONING_BYTES);
            out.push_str(&format!("  reasoning: {}\n", indented(&cut)));
        }
        DisputeVerdict::NeedsMoreEvidence { questions } => {
            for question in questions {
                out.push_str(&format!("  question: {}\n", indented(question)));
            }
        }
        DisputeVerdict::Rulings { rulings } => {
            for ruling in rulings {
                let id = strip_control(&ruling.finding, &[]);
                out.push_str(&format!("  finding {id}: {}\n", wire(&ruling.ruling)));
            }
        }
        DisputeVerdict::ContractRulings { rulings, .. } => {
            for ruling in rulings {
                let id = strip_control(&ruling.contract, &[]);
                out.push_str(&format!("  contract {id}: {}\n", wire(&ruling.ruling)));
            }
        }
    }
    out.push_str(&amended_lines(verdict));
    out
}

fn label(verdict: &DisputeVerdict) -> &'static str {
    match verdict {
        DisputeVerdict::Accept { .. } => "accept",
        DisputeVerdict::Reject { .. } => "reject",
        DisputeVerdict::NeedsMoreEvidence { .. } => "needs-more-evidence",
        DisputeVerdict::Rulings { .. } => "rulings",
        DisputeVerdict::ContractRulings { .. } => "contract-rulings",
    }
}

fn accepts_a_contract(ruled: &Ruled) -> bool {
    matches!(
        &ruled.record.verdict,
        DisputeVerdict::ContractRulings { rulings, .. }
            if rulings.iter().any(|ruling| ruling.ruling == ContractRulingKind::Accept)
    )
}

fn frozen_files(work_dir: &Path, stage_id: &str) -> String {
    let mut out = "frozen contract files now:\n".to_string();
    match load_freeze(work_dir, stage_id) {
        Ok(Some(record)) => {
            for file in &record.files {
                let path = strip_control(&file.path, &[]);
                let digest = strip_control(&file.sha256, &[]);
                out.push_str(&format!("  {path} sha256 {digest}\n"));
            }
        }
        Ok(None) => out.push_str("  (no freeze record)\n"),
        Err(error) => out.push_str(&format!("  (could not be read: {error:#})\n")),
    }
    out.push_str(
        "  An accepted replacement is in the worktree uncommitted: stage it with git add and \
         commit it.\n",
    );
    out
}

fn feedback_section(work_dir: &Path, stage_id: &str) -> String {
    let heading = format!("feedback (disputes/{stage_id}/feedback.md):\n");
    match feedback::read_feedback(work_dir, stage_id) {
        Ok(Some(content)) => heading + &strip_control(&content, &['\n', '\t']),
        Ok(None) => String::new(),
        Err(error) => format!("{heading}  (could not be read: {error:#})\n"),
    }
}

pub(super) fn indented(text: &str) -> String {
    strip_control(text, &['\n', '\t']).replace('\n', "\n    ")
}

/// A unit enum as its files spell it.
pub(super) fn wire<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        _ => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumed_prints_the_completion_failures() {
        let tmp = tempfile::tempdir().unwrap();
        let stage = Stage::new("s1".to_string(), None);
        feedback::append_completion_failures(tmp.path(), &stage.id, &["criterion 1 failed".into()])
            .unwrap();
        let text = resumed(tmp.path(), &stage, &[]);
        assert!(text.contains("### Completion after the verdict"), "{text}");
        assert!(text.contains("- criterion 1 failed"), "{text}");
        assert!(!text.contains("being rewritten"), "{text}");
    }
}
