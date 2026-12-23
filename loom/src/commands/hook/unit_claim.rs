//! `loom hook unit-claim`: the spawn guard's unit-queue check (decision D4.2).
//!
//! It fails closed: only a stage without a queue file, and a reviewer once the
//! queue has drained, pass without a claim. The payload is written by a model and
//! the hook runs outside the session's sandbox, so the unit id is validated before
//! it names a file and every file access goes through `units::queue` and
//! `units::token`, which follow no symlink beneath the work directory.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;

use super::reviewer_model::resolve_for;
use crate::context::hook_target::non_empty_env;
use crate::fs::work_dir::WorkDir;
use crate::plan_session::spool::try_read_payload;
use crate::units::queue::{self, is_unit_id, UnitKind};
use crate::units::token::{self, ClaimToken};
use crate::validation::validate_id;
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;

const NO_TARGET: &str = "LOOM_STAGE_ID and LOOM_WORK_DIR must name the stage and its work directory inside a daemon-run stage";
/// `loom-hooks/_unit_queue.sh` states the same rule sentence when this command
/// gives it no verdict.
const RULE: &str = "This stage runs a unit queue: spawn only the admitted units below, each exactly as listed, all in one message, in the background. Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue. A teammate of an agent team is a spawn like any other and is refused here unless the queue names it. A Workflow script may read and review, never write. Until the queue has drained the daemon queues every review: spawn loom-code-reviewer only when it is listed below. Explore, loom-logic-prober and loom-advisor may be spawned at any time; for a writer the queue does not hold, run loom subagents start --unit-id <id> --brief <path>.";
/// Said instead of [`RULE`] and any spawn line when the queue cannot be read: every
/// claim is refused then, so nothing can be offered.
const QUEUE_UNREADABLE: &str = "No unit can be spawned until the stage's unit queue can be read: report this to the person who runs the stage.";
const NONE_ADMITTED: &str =
    "No unit is admitted now: run `loom subagents watch --queue` and spawn what it names.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClaimVerdict {
    /// The call names an admitted unit exactly; its token is claimed.
    Allow { unit_id: String },
    /// Refused, with the text the guard prints after "BLOCKED: ".
    Deny(String),
    /// No claim is asked for: the stage has no unit queue, or the queue has
    /// drained and the call spawns a reviewer.
    Pass,
}

/// Reads the PreToolUse payload on stdin and prints one verdict envelope line.
pub fn unit_claim() -> Result<()> {
    let target = target(
        non_empty_env("LOOM_STAGE_ID"),
        non_empty_env("LOOM_WORK_DIR"),
    );
    println!("{}", envelope(&answer(target, std::io::stdin().lock())));
    Ok(())
}

/// The stage id and the work directory the environment names. The directory must
/// exist: in a missing one no stage has a queue, and every call would pass.
fn target(stage_id: Option<String>, work_dir: Option<String>) -> Option<(String, PathBuf)> {
    let stage_id = stage_id.filter(|id| validate_id(id).is_ok())?;
    let work_dir = WorkDir::new(work_dir?).ok()?.root().to_path_buf();
    work_dir.is_dir().then_some((stage_id, work_dir))
}

fn answer(target: Option<(String, PathBuf)>, stdin: impl Read) -> ClaimVerdict {
    let Some((stage_id, work_dir)) = target else {
        return ClaimVerdict::Deny(NO_TARGET.to_owned());
    };
    match try_read_payload(stdin) {
        Ok(payload) => decide(&work_dir, &stage_id, &payload),
        Err(reason) => ClaimVerdict::Deny(denial(&work_dir, &stage_id, &reason)),
    }
}

/// Every check, in order, for one PreToolUse payload.
pub(crate) fn decide(work_dir: &Path, stage_id: &str, payload: &Value) -> ClaimVerdict {
    check(work_dir, stage_id, payload)
        .unwrap_or_else(|reason| ClaimVerdict::Deny(denial(work_dir, stage_id, &reason)))
}

/// The refusal's reason, the rule, and what may be spawned instead. The tokens are
/// listed here, after the refusal, so a unit just taken by another spawn is not offered.
fn denial(work_dir: &Path, stage_id: &str, reason: &str) -> String {
    if queue::load(work_dir, stage_id).is_err() {
        return format!("{reason}\n{QUEUE_UNREADABLE}");
    }
    let reviewer = resolve_for(Some(work_dir), Some(stage_id)).ok();
    let lines = token::admitted_lines(work_dir, stage_id, reviewer.as_ref()).unwrap_or_default();
    let offer = if lines.is_empty() {
        NONE_ADMITTED.to_owned()
    } else {
        lines.join("\n")
    };
    format!("{reason}\n{RULE}\n{offer}")
}

/// `Allow` or `Pass`, or the reason of the refusal.
fn check(work_dir: &Path, stage_id: &str, payload: &Value) -> Result<ClaimVerdict, String> {
    let queue = queue::load(work_dir, stage_id).map_err(|error| {
        format!("the stage's unit queue cannot be read ({error:#}); no unit can be claimed until it can")
    })?;
    let Some(queue) = queue else {
        return Ok(ClaimVerdict::Pass);
    };
    let call = AgentCall::parse(payload).ok_or("the Agent call is malformed")?;
    if call.agent_type == REVIEWER_AGENT_TYPE
        && queue.drained_at.is_some()
        && !admitted(work_dir, stage_id)?
            .iter()
            .any(|token| token.kind == UnitKind::Review)
    {
        return Ok(ClaimVerdict::Pass);
    }
    let unit_id = call
        .unit_id()
        .ok_or("the description must start with the unit id and a colon")?;
    let token = admitted(work_dir, stage_id)?
        .into_iter()
        .find(|token| token.unit_id == unit_id)
        .ok_or_else(|| {
            format!("unit {unit_id} is not admitted: another spawn claimed it, or the daemon has not admitted it")
        })?;
    call.compare(&token)?;
    claim(work_dir, stage_id, &token)
}

fn admitted(work_dir: &Path, stage_id: &str) -> Result<Vec<ClaimToken>, String> {
    token::admitted(work_dir, stage_id)
        .map_err(|error| format!("the stage's admitted units cannot be read ({error:#})"))
}

/// Claims the token the call was compared with. The rename decides between
/// concurrent spawns; the token read back must still be the compared one.
fn claim(work_dir: &Path, stage_id: &str, compared: &ClaimToken) -> Result<ClaimVerdict, String> {
    let unit_id = &compared.unit_id;
    match token::claim(work_dir, stage_id, unit_id) {
        Ok(Some(claimed)) if claimed == *compared => Ok(ClaimVerdict::Allow {
            unit_id: unit_id.clone(),
        }),
        Ok(Some(_)) => match token::give_back(work_dir, stage_id, unit_id) {
            Ok(_) => Err(format!(
                "unit {unit_id} changed while it was claimed; spawn it again"
            )),
            Err(error) => Err(format!(
                "unit {unit_id} changed while it was claimed, and its token cannot be given back ({error:#})"
            )),
        },
        Ok(None) => Err(format!("unit {unit_id} was claimed by another spawn")),
        Err(error) => Err(format!("unit {unit_id} cannot be claimed ({error:#})")),
    }
}

/// The fields of an Agent call's `tool_input` the check reads.
struct AgentCall<'a> {
    agent_type: &'a str,
    description: &'a str,
    prompt: &'a str,
    model: Option<&'a str>,
    effort: Option<&'a str>,
}

impl<'a> AgentCall<'a> {
    fn parse(payload: &'a Value) -> Option<Self> {
        let input = payload.get("tool_input")?;
        let required = |key: &str| input.get(key)?.as_str();
        // The outer None is a value that is present and no string.
        let optional = |key: &str| match input.get(key) {
            None => Some(None),
            Some(value) => value.as_str().map(Some),
        };
        Some(Self {
            agent_type: required("subagent_type")?,
            description: required("description")?,
            prompt: required("prompt")?,
            model: optional("model")?,
            effort: optional("effort")?,
        })
    }

    /// The text before the description's first colon, taken as is.
    fn unit_id(&self) -> Option<&'a str> {
        let (unit_id, _) = self.description.split_once(':')?;
        is_unit_id(unit_id).then_some(unit_id)
    }

    /// Compares the call with the token it names. A review token's model and
    /// effort are left to the guard's reviewer pin, which ran before this check.
    fn compare(&self, token: &ClaimToken) -> Result<(), String> {
        let unit_id = &token.unit_id;
        if self.agent_type != token.agent_type {
            return Err(format!(
                "unit {unit_id} runs as {}, not {}",
                token.agent_type, self.agent_type
            ));
        }
        if token.kind != UnitKind::Review {
            same_value(unit_id, "model", token.model.as_deref(), self.model)?;
            same_value(unit_id, "effort", token.effort.as_deref(), self.effort)?;
        }
        if self.prompt.split('\n').next() != Some(token.prompt_head.as_str()) {
            return Err("the prompt's first line must be the unit's prompt head".to_owned());
        }
        Ok(())
    }
}

/// Equal as given: an alias of a model, or an omitted value, is a difference.
fn same_value(
    unit_id: &str,
    name: &str,
    wanted: Option<&str>,
    given: Option<&str>,
) -> Result<(), String> {
    if wanted == given {
        return Ok(());
    }
    let show =
        |value: Option<&str>| value.map_or("none".to_owned(), |value| format!("\"{value}\""));
    Err(format!(
        "unit {unit_id} runs with {name} {}, and the call has {}",
        show(wanted),
        show(given)
    ))
}

#[derive(Serialize)]
struct Envelope<'a> {
    verdict: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
}

/// One line: `{"verdict":"allow","unit":"<id>"}`, `{"verdict":"deny","reason":"<text>"}`
/// or `{"verdict":"pass"}`.
pub(crate) fn envelope(verdict: &ClaimVerdict) -> String {
    let (verdict, unit, reason) = match verdict {
        ClaimVerdict::Allow { unit_id } => ("allow", Some(unit_id.as_str()), None),
        ClaimVerdict::Deny(reason) => ("deny", None, Some(reason.as_str())),
        ClaimVerdict::Pass => ("pass", None, None),
    };
    // A struct of strings always serialises; the guard denies on an empty line.
    serde_json::to_string(&Envelope {
        verdict,
        unit,
        reason,
    })
    .unwrap_or_default()
}

#[cfg(test)]
#[path = "unit_claim_tests.rs"]
mod tests;
