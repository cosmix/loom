//! `loom hook reviewer-brief`: the stage's current test-integrity events, with
//! each lost assertion statement, as the brief `subagent-start.sh` hands a
//! `loom-code-reviewer` as SubagentStart context. An integration-verify stage also gets the
//! plan-wide change; any other stage gets the files its worktree changed, with
//! outline rows. Every failure prints `{}`; the hook then adds nothing.

use anyhow::Result;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

use self::changes::ChangedFiles;
use super::reviewer_brief_plan::{clean, integration_head, render_integration, IntegrationContext};
use crate::context::hook_target::non_empty_env;
use crate::context::render::fence_for;
use crate::fs::permissions::constants::HOOK_SUBAGENT_PREAMBLE;
use crate::fs::work_dir::WorkDir;
use crate::models::integrity::{EventKind, IntegrityEvent};
use crate::models::stage::{Stage, StageType};
use crate::validation::validate_id;
use crate::verify::integrity;

/// Cut applied to each lost statement; statements are agent-written.
const MAX_STATEMENT_BYTES: usize = 400;
const MAX_STATEMENTS_PER_EVENT: usize = 25;
const MAX_ID_BYTES: usize = 300;
const MAX_REASON_BYTES: usize = 300;
/// Claude Code's cap on one SubagentStart `additionalContext`, in characters; a
/// byte count is never smaller. `subagent-start.sh` holds the same value as
/// `CONTEXT_MAX_BYTES` (pinned by `reviewer_brief_budget_tests.rs`).
pub(super) const HOOK_CONTEXT_MAX_BYTES: usize = 10_000;
/// Cap on the whole brief, integration section included: the room the start
/// context leaves after the Rule 5 preamble and its blank-line separator. A
/// `loom-code-reviewer` gets no worker brief, so this brief has all of it;
/// `subagent-start.sh` (`fit_brief`) still cuts at a line boundary whatever
/// overflows.
pub(super) const MAX_BRIEF_BYTES: usize = HOOK_CONTEXT_MAX_BYTES - HOOK_SUBAGENT_PREAMBLE.len() - 2;
/// Room kept for the line announcing omitted events.
const OMISSION_RESERVE: usize = 256;
const MARKER_PREFIX: &str = "<!-- loom-";
const NO_RECORD: &str = "not accepted";

#[derive(Serialize)]
struct Envelope {
    nonce: String,
    brief: String,
}

struct Config {
    work_dir: PathBuf,
    stage: Stage,
}

impl Config {
    fn from_env() -> Option<Self> {
        let stage_id = non_empty_env("LOOM_STAGE_ID")?;
        validate_id(&stage_id).ok()?;
        let resolved = WorkDir::new(non_empty_env("LOOM_WORK_DIR")?).ok()?;
        let work_dir = resolved.root().to_path_buf();
        if !work_dir.is_dir() {
            return None;
        }
        let stage = crate::fs::stage_store::load_stage(&stage_id, &work_dir).ok()?;
        Some(Self { work_dir, stage })
    }
}

/// An integrity event with the reason `integrity.json` does not accept it.
pub(super) struct EventView {
    pub event: IntegrityEvent,
    /// `None` when the event is accepted.
    pub shortfall: Option<String>,
}

/// `loom hook reviewer-brief`: print one `{"nonce":"<32 hex>","brief":"<text>"}`
/// line, or `{}`. Never an `Err` for a missing environment, an unreadable
/// stage or a scan failure. Reads no stdin.
pub fn emit_reviewer_brief() -> Result<()> {
    let line = brief_line(Config::from_env().as_ref());
    let _ = writeln!(std::io::stdout().lock(), "{line}");
    Ok(())
}

fn brief_line(config: Option<&Config>) -> String {
    let Some(config) = config else {
        return "{}".to_string();
    };
    build_envelope(config)
        .and_then(|envelope| serde_json::to_string(&envelope).ok())
        .unwrap_or_else(|| "{}".to_string())
}

fn build_envelope(config: &Config) -> Option<Envelope> {
    let nonce = Uuid::new_v4().simple().to_string();
    let brief = render_for_stage(&config.work_dir, &config.stage, &nonce)?;
    Some(Envelope { nonce, brief })
}

/// The brief text `loom hook reviewer-brief` prints for `stage`, or `None`.
#[cfg(test)]
pub(super) fn brief_for_stage(work_dir: &Path, stage: &Stage) -> Option<String> {
    render_for_stage(work_dir, stage, &Uuid::new_v4().simple().to_string())
}

fn render_for_stage(work_dir: &Path, stage: &Stage, nonce: &str) -> Option<String> {
    let (worktree, target) =
        crate::commands::stage::stage_worktree_and_target(work_dir, stage).ok()?;
    let scan = integrity::scan(&worktree, &target, &stage.ratchet_files).ok()?;
    let accepted = integrity::load_accepted(work_dir, &stage.id).ok()?;
    let events: Vec<EventView> = scan
        .events
        .into_iter()
        .map(|event| EventView {
            shortfall: integrity::shortfall(&event, &accepted),
            event,
        })
        .collect();
    let integration = (stage.stage_type == StageType::IntegrationVerify)
        .then(|| integration_context(work_dir, stage, &worktree, &target));
    let changed = (stage.stage_type != StageType::IntegrationVerify)
        .then(|| changes::collect(work_dir, stage, &worktree, &target))
        .flatten();
    render(
        nonce,
        &stage.id,
        &target,
        &events,
        integration.as_ref(),
        changed.as_ref(),
    )
}

fn integration_context(
    work_dir: &Path,
    stage: &Stage,
    worktree: &Path,
    target: &str,
) -> IntegrationContext {
    let stages = crate::fs::stage_store::list_all_stages(work_dir);
    IntegrationContext::collect(work_dir, worktree, target, stages, &stage.id)
}

/// The brief text, within `MAX_BRIEF_BYTES`, or `None` when there is nothing to
/// say (no event, no changed file and not an integration-verify stage), a line
/// other than the first would read as a loom marker, or every section rendered
/// empty. The integration section's fixed part (`integration_head`) is reserved
/// first, so the cap drops events, never that part; the changed files, of this
/// stage or of the plan, take what the events leave and are cut first.
fn render(
    nonce: &str,
    stage_id: &str,
    target: &str,
    events: &[EventView],
    integration: Option<&IntegrationContext>,
    changed: Option<&ChangedFiles>,
) -> Option<String> {
    if events.is_empty() && integration.is_none() && changed.is_none() {
        return None;
    }
    let reserved =
        integration.map_or(0, |context| integration_head(context).len()) + OMISSION_RESERVE;
    let mut body = format!("{MARKER_PREFIX}reviewer-brief nonce={nonce} -->\n");
    let header_len = body.len();
    if !events.is_empty() {
        push_events(
            &mut body,
            stage_id,
            target,
            events,
            MAX_BRIEF_BYTES.saturating_sub(reserved),
        );
    }
    if let Some(changed) = changed {
        body.push_str(&changes::render(
            changed,
            MAX_BRIEF_BYTES.saturating_sub(body.len()),
        ));
    }
    if let Some(context) = integration {
        body.push_str(&render_integration(
            context,
            MAX_BRIEF_BYTES.saturating_sub(body.len()),
        ));
    }
    // A changed-files section that rendered empty (no room, or a forged path)
    // leaves only the marker line, which is no brief.
    if body.len() == header_len {
        return None;
    }
    let forged = body
        .lines()
        .skip(1)
        .any(|line| line.trim_start().starts_with(MARKER_PREFIX));
    (!forged).then_some(body)
}

fn push_events(
    body: &mut String,
    stage_id: &str,
    target: &str,
    events: &[EventView],
    budget: usize,
) {
    if budget == 0 {
        body.push_str(&omission_line(stage_id));
        return;
    }
    body.push_str(&format!(
        "## Test-integrity events (computed by loom)\n\
         Stage `{stage_id}` has {} test-integrity event(s) against `{}`. For every lost \
         assertion statement below, report a finding unless a check that is equal or \
         stronger now covers the same guard; name that check with file:line in the finding. \
         An event the stage description's INTEGRITY line (pasted into your prompt) names as \
         expected, with its reason, needs a finding only when the changed statement no \
         longer asserts what that reason describes. Accepted events are shown for context.\n",
        events.len(),
        clean(target, MAX_ID_BYTES),
    ));
    for view in events {
        let block = render_event(view, stage_id);
        if body.len() + block.len() > budget {
            body.push_str(&omission_line(stage_id));
            return;
        }
        body.push_str(&block);
    }
}

fn omission_line(stage_id: &str) -> String {
    format!("Further events omitted; run loom stage review integrity {stage_id}.\n")
}

fn render_event(view: &EventView, stage_id: &str) -> String {
    let event = &view.event;
    let mut out = format!(
        "### {} ({})\n",
        clean(&event.id, MAX_ID_BYTES),
        status_text(view.shortfall.as_deref())
    );
    match event.kind {
        EventKind::AssertionEdit => out.push_str(&statements_block(event, stage_id)),
        EventKind::DeclTotal | EventKind::AssertTotal => out.push_str(&format!(
            "{}\nCount events carry no statement; check that each removed test has a replacement.\n",
            integrity::describe(event)
        )),
        EventKind::Ratchet => out.push_str("Ratchet file loosened from base.\n"),
    }
    out
}

fn status_text(shortfall: Option<&str>) -> String {
    match shortfall {
        None => "accepted".to_string(),
        Some(NO_RECORD) => "not accepted: no accepted dispute covers it".to_string(),
        Some(reason) => format!("not accepted: {}", clean(reason, MAX_REASON_BYTES)),
    }
}

/// The lost statements, one per line in a `text` fence one backtick longer
/// than any backtick run inside it, so no statement can close the fence.
fn statements_block(event: &IntegrityEvent, stage_id: &str) -> String {
    let lines: Vec<String> = event
        .detail
        .iter()
        .take(MAX_STATEMENTS_PER_EVENT)
        .map(|statement| clean(statement, MAX_STATEMENT_BYTES))
        .collect();
    let fence = fence_for(&lines.join("\n"));
    let mut out = format!(
        "Lost assertion statements ({}):\n{fence}text\n",
        event.detail.len()
    );
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&fence);
    out.push('\n');
    let rest = event.detail.len().saturating_sub(lines.len());
    if rest > 0 {
        out.push_str(&format!(
            "... {rest} more; run loom stage review integrity {stage_id}\n"
        ));
    }
    out
}

#[path = "reviewer_brief_changes.rs"]
mod changes;

#[cfg(test)]
#[path = "reviewer_brief_tests.rs"]
mod tests;
