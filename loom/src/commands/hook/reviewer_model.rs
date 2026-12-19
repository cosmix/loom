//! `loom hook reviewer-model`: the model and effort every `loom-code-reviewer`
//! spawn runs with, for the spawn-guard shell hook.

use anyhow::Result;

use crate::fs::stage_store::load_stage;
use crate::fs::work_dir::config_sections::{
    resolve_code_reviewer_followup_model_effort, resolve_first_round_reviewer_model_effort,
};
use crate::fs::work_dir::WorkDir;
use crate::verify::review::store;
use std::path::Path;

use crate::context::hook_target::non_empty_env;

/// Print `model=<model> effort=<effort>`. The work dir comes from
/// `LOOM_WORK_DIR` when set, else the current directory (a worktree's
/// `.loom/work` symlink resolves to the main workspace); with no work dir the
/// user tier and the built-in apply. A config that fails to parse is an error.
pub fn reviewer_model() -> Result<()> {
    println!("{}", render(&resolve()?));
    Ok(())
}

fn resolve() -> Result<(String, String)> {
    let hint = non_empty_env("LOOM_WORK_DIR").unwrap_or_else(|| ".".to_string());
    let work_dir = WorkDir::new(hint).ok();
    resolve_for(
        work_dir.as_ref().map(WorkDir::root),
        non_empty_env("LOOM_STAGE_ID").as_deref(),
    )
}

fn resolve_for(work_dir: Option<&Path>, stage: Option<&str>) -> Result<(String, String)> {
    let followup = work_dir.zip(stage).is_some_and(|(dir, stage)| {
        store::load_rounds(dir, stage)
            .map(|rounds| rounds.iter().any(|round| round.counts_for_gate()))
            .unwrap_or(false)
    });
    if followup {
        resolve_code_reviewer_followup_model_effort(work_dir)
    } else {
        let stage_type = work_dir
            .zip(stage)
            .and_then(|(dir, id)| load_stage(id, dir).ok())
            .map(|s| s.stage_type);
        resolve_first_round_reviewer_model_effort(work_dir, stage_type)
    }
}

/// The line `loom stage review status` prints: the model and effort the next
/// reviewer spawn must carry, resolved as the spawn guard resolves them.
pub(crate) fn next_reviewer_line(work_dir: &Path, stage: &str) -> Result<String> {
    let pair = resolve_for(Some(work_dir), Some(stage))?;
    Ok(format!("Next reviewer: {}", render(&pair)))
}

/// [`next_reviewer_line`], or `Next reviewer: unavailable (<error>)` when the
/// reviewer configuration cannot be resolved, so the status output goes on.
pub(crate) fn next_reviewer_status(work_dir: &Path, stage: &str) -> String {
    next_reviewer_line(work_dir, stage).unwrap_or_else(|error| {
        let error = format!("{error:#}");
        format!(
            "Next reviewer: unavailable ({})",
            error.split_whitespace().collect::<Vec<_>>().join(" ")
        )
    })
}

fn render((model, effort): &(String, String)) -> String {
    format!("model={model} effort={effort}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_one_model_effort_line() {
        assert_eq!(
            render(&("opus".to_string(), "high".to_string())),
            "model=opus effort=high"
        );
    }

    #[test]
    fn only_standard_stages_use_the_standard_first_round_reviewer() {
        use crate::models::stage::{Stage, StageType};
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path();
        std::fs::create_dir_all(work.join("stages")).unwrap();
        std::fs::write(work.join("config.toml"), "[models]\nstandard_code_reviewer_model = 'haiku'\ncode_reviewer_model = 'opus'\ncode_reviewer_effort = 'medium'").unwrap();
        for (id, stage_type, model) in [
            ("standard", StageType::Standard, "haiku"),
            ("verify", StageType::IntegrationVerify, "opus"),
        ] {
            let stage = Stage {
                id: id.into(),
                stage_type,
                ..Stage::default()
            };
            crate::fs::stage_store::save_stage(&stage, work).unwrap();
            assert_eq!(
                render(&resolve_for(Some(work), Some(id)).unwrap()),
                format!("model={model} effort=medium")
            );
        }
    }

    fn record(work: &Path, number: u32, malformed: Option<&str>) {
        let round = store::ReviewRound {
            version: store::RECORD_VERSION,
            round: number,
            agent_id: format!("reviewer-{number}"),
            harvested_at: chrono::Utc::now(),
            fingerprint: "sha256:test".into(),
            base: "base".into(),
            behaviour: Default::default(),
            files: Default::default(),
            malformed: malformed.map(str::to_string),
            scope: None,
            findings: vec![],
            resolved: vec![],
            unresolved: vec![],
            suggestion_memory_ids: vec![],
        };
        store::write_round(work, "s1", &round).unwrap();
    }

    #[test]
    fn the_status_line_names_the_configured_followup_model_after_a_round() {
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path();
        let user = work.join("user.toml");
        std::fs::write(&user, "[models]\ncode_reviewer_model = \"opus\"\n").unwrap();
        let _redirect = crate::user_config::redirect_user_config(user);
        std::fs::write(
            work.join("config.toml"),
            "[models]\ncode_reviewer_followup_model = \"haiku\"\ncode_reviewer_effort = \"low\"\n",
        )
        .unwrap();
        assert_eq!(
            next_reviewer_line(work, "s1").unwrap(),
            "Next reviewer: model=opus effort=low"
        );
        record(work, 1, None);
        assert_eq!(
            next_reviewer_line(work, "s1").unwrap(),
            "Next reviewer: model=haiku effort=low"
        );
    }

    #[test]
    fn an_unresolvable_configuration_prints_an_unavailable_line() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("config.toml"), "[models\nbroken = ").unwrap();
        let line = next_reviewer_status(temp.path(), "s1");
        assert!(line.starts_with("Next reviewer: unavailable ("), "{line}");
        assert!(!line.contains('\n'), "{line}");
    }

    #[test]
    fn only_a_well_formed_round_selects_the_followup_model() {
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path();
        let user = work.join("user.toml");
        std::fs::write(&user, "[models]\ncode_reviewer_model = \"opus\"\n").unwrap();
        let _redirect = crate::user_config::redirect_user_config(user);
        assert_eq!(resolve_for(Some(work), Some("s1")).unwrap().0, "opus");
        record(work, 1, Some("missing block"));
        assert_eq!(resolve_for(Some(work), Some("s1")).unwrap().0, "opus");
        // A scoped round leaves the rest of the change without a first review.
        let mut scoped = store::load_rounds(work, "s1").unwrap().remove(0);
        (scoped.round, scoped.malformed, scoped.scope) = (2, None, Some(vec!["a.rs".into()]));
        store::write_round(work, "s1", &scoped).unwrap();
        assert_eq!(resolve_for(Some(work), Some("s1")).unwrap().0, "opus");
        record(work, 3, None);
        assert_eq!(resolve_for(Some(work), Some("s1")).unwrap().0, "sonnet");
        std::fs::write(
            work.join("config.toml"),
            "[models]\ncode_reviewer_followup_model = \"haiku\"\ncode_reviewer_effort = \"low\"\n",
        )
        .unwrap();
        assert_eq!(
            resolve_for(Some(work), Some("s1")).unwrap(),
            ("haiku".into(), "low".into())
        );
        assert_eq!(resolve_for(Some(work), None).unwrap().0, "opus");
        assert_eq!(resolve_for(None, Some("s1")).unwrap().0, "opus");
        std::fs::write(work.join("reviews/s1/round-2.json"), "invalid").unwrap();
        assert_eq!(resolve_for(Some(work), Some("s1")).unwrap().0, "opus");
    }
}
