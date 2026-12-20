use super::spawn::claude_args;
use super::*;
use crate::pressure::codex_run::{codex_args, spawn_codex_with_fallback, CodexOutcome};
use crate::pressure::{completion_instruction, MarkerHome};
use std::{fs, path::PathBuf};
use tempfile::TempDir;

fn canonical(dir: &TempDir) -> PathBuf {
    dir.path().canonicalize().unwrap()
}

#[test]
fn test_resolve_plan_path_direct_relative() {
    let temp = TempDir::new().unwrap();
    let root = canonical(&temp);
    let plans = root.join("doc/plans");
    fs::create_dir_all(&plans).unwrap();
    fs::write(plans.join("PLAN-foo.md"), "# plan").unwrap();

    let resolved = resolve_plan_path("doc/plans/PLAN-foo.md", &root).unwrap();
    assert_eq!(resolved.invocation, "doc/plans/PLAN-foo.md");
    assert_eq!(resolved.fs_path, plans.join("PLAN-foo.md"));
}

#[test]
fn test_resolve_plan_path_falls_back_to_doc_plans() {
    let temp = TempDir::new().unwrap();
    let root = canonical(&temp);
    let plans = root.join("doc/plans");
    fs::create_dir_all(&plans).unwrap();
    fs::write(plans.join("PLAN-bar.md"), "# plan").unwrap();

    // Bare filename: not present at root, present under doc/plans.
    let resolved = resolve_plan_path("PLAN-bar.md", &root).unwrap();
    assert_eq!(resolved.invocation, "doc/plans/PLAN-bar.md");
}

#[test]
fn test_resolve_plan_path_no_double_prefix() {
    let temp = TempDir::new().unwrap();
    let root = canonical(&temp);
    fs::create_dir_all(root.join("doc/plans")).unwrap();
    // arg starts with doc/plans/ but the file is absent → must NOT try
    // doc/plans/doc/plans/..., it should bail outright.
    let err = resolve_plan_path("doc/plans/missing.md", &root).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("plan file not found"), "got: {msg}");
    assert!(
        !msg.contains("doc/plans/doc/plans"),
        "double-prefixed: {msg}"
    );
}

#[test]
fn test_resolve_plan_path_absolute_outside_repo() {
    let repo = TempDir::new().unwrap();
    let other = TempDir::new().unwrap();
    let root = canonical(&repo);
    let plan = canonical(&other).join("PLAN-ext.md");
    fs::write(&plan, "# plan").unwrap();

    let resolved = resolve_plan_path(plan.to_str().unwrap(), &root).unwrap();
    // Outside the repo → invocation is the absolute path, never cwd-relative.
    assert_eq!(resolved.invocation, plan.to_string_lossy());
    assert!(Path::new(&resolved.invocation).is_absolute());
}

#[test]
fn test_resolve_plan_path_rejects_directory() {
    let temp = TempDir::new().unwrap();
    let root = canonical(&temp);
    // A directory that happens to be named like a plan must not be accepted.
    fs::create_dir_all(root.join("doc/plans/PLAN-dir.md")).unwrap();
    let err = resolve_plan_path("doc/plans/PLAN-dir.md", &root).unwrap_err();
    assert!(
        err.to_string().contains("plan file not found"),
        "got: {err}"
    );
}

#[test]
fn test_codex_report_path_is_sibling() {
    let report = codex_report_path(Path::new("/repo/doc/plans/PLAN-foo.md"));
    assert_eq!(report, PathBuf::from("/repo/doc/plans/codex-PLAN-foo.md"));
}

#[test]
fn test_claude_marker_path_is_inside_repo_not_temp_dir() {
    let repo = Path::new("/repo");
    let marker = claude_marker_path(repo);
    // The agent's sandbox mounts /tmp read-only, so a temp-dir marker can never
    // be created and the session would never auto-close.
    assert!(
        !marker.starts_with(std::env::temp_dir()),
        "marker in temp dir: {}",
        marker.display()
    );
    assert!(
        marker.starts_with(repo.join(".loom").join("work").join("pressure")),
        "got: {}",
        marker.display()
    );
    assert_eq!(marker.extension().unwrap(), "done");
}

fn default_models() -> PressureModels {
    PressureModels::resolve(
        crate::cli::types_pressure::PressureModelFlags::default(),
        &crate::fs::work_dir::PressureConfig::default(),
        &crate::user_config::UserConfig::default(),
    )
}

/// A one-round preview of `doc/plans/PLAN-foo.md` with Codex ready.
fn dry_run_of(models: &PressureModels, codex_log: &str) -> String {
    render_dry_run(&DryRun {
        rounds: 1,
        invocation: "doc/plans/PLAN-foo.md",
        report: Path::new("/repo/doc/plans/codex-PLAN-foo.md"),
        repo_root: Path::new("/repo"),
        marker: Path::new("/repo/.loom/work/pressure/claude-1.done"),
        codex_log: Path::new(codex_log),
        models,
        codex: &CodexAvailability::Ready("/usr/bin/codex".into()),
        loom_bin: Path::new("/usr/local/bin/loom"),
        agy_report: Path::new("/repo/doc/plans/agy-PLAN-foo.md"),
        agy: &agy::AgyPlan::Unavailable,
    })
}

#[test]
fn test_render_dry_run_quotes_arguments_with_spaces() {
    let out = dry_run_of(&default_models(), "/repo/.loom/work/pressure/codex-1.log");
    let codex = out
        .lines()
        .find(|line| line.trim_start().starts_with("codex "))
        .unwrap();
    assert!(
        codex.ends_with("-C /repo '$pressure doc/plans/PLAN-foo.md'"),
        "{codex}"
    );
}

#[test]
fn test_render_dry_run_shows_real_argv() {
    let out = dry_run_of(&default_models(), "/tmp/loom-pressure-codex-1.log");
    assert!(out.contains("Dry run: 1 round"));
    assert!(out.contains("  5. write the ## Pressure tests record in doc/plans/PLAN-foo.md\n"));
    assert!(out.contains("  6. delete report /repo/doc/plans/codex-PLAN-foo.md\n"));
    assert!(out.ends_with("  7. delete report /repo/doc/plans/agy-PLAN-foo.md\n"));
    assert!(out.contains("--permission-mode auto --model opus --effort high"));
    assert!(out.contains("--append-system-prompt"));
    assert!(out.contains("/pressure doc/plans/PLAN-foo.md"));
    assert!(out.contains(
        "codex exec --sandbox workspace-write -m gpt-6.2-sol -c model_reasoning_effort=high \
         -C /repo '$pressure doc/plans/PLAN-foo.md'"
    ));
    assert!(out.contains("/address doc/plans/PLAN-foo.md"));
    assert!(out.contains("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1"));
    assert!(out.contains("codex-PLAN-foo.md"));
    // The parallel pressure step is labelled and the codex log path shown.
    assert!(out.contains("[parallel]"));
    assert!(out.contains("loom-pressure-codex-1.log"));
    assert!(out.contains(".loom/work/pressure/claude-1.done"));
    assert!(out.contains(
        "Models:                  claude=opus/high  codex=gpt-6.2-sol/high  address=opus/high\n"
    ));
    // A host without the agy lane previews the header it showed before agy existed.
    for absent in ["Reviewers:", "Agy report", "agy=", "agy review skipped"] {
        assert!(!out.contains(absent), "{absent:?} shown:\n{out}");
    }
}

#[test]
fn test_render_dry_run_shows_a_non_default_model_selection_per_step() {
    // A non-default, all-distinct selection must reach the right step's argv -
    // this is the whole point of three independently-resolved slots.
    let models = PressureModels {
        claude: "fable".to_string(),
        claude_effort: "low".to_string(),
        codex: "gpt-6.3-astra".to_string(),
        codex_effort: "medium".to_string(),
        address: "sonnet".to_string(),
        address_effort: "max".to_string(),
        agy: "gemini-4-neon".to_string(),
        agy_effort: "medium".to_string(),
    };
    let out = dry_run_of(&models, "/tmp/loom-pressure-codex-1.log");
    // The header shows model AND effort for all three slots.
    assert!(out.contains(
        "Models:                  claude=fable/low  codex=gpt-6.3-astra/medium  address=sonnet/max"
    ));
    assert!(out.contains("--permission-mode auto --model fable --effort low"));
    assert!(out.contains("-m gpt-6.3-astra"));
    assert!(out.contains("-c model_reasoning_effort=medium"));
    assert!(out.contains("--model sonnet --effort max --append-system-prompt"));
}

#[test]
fn test_claude_args_shape() {
    let marker = PathBuf::from("/repo/.loom/work/pressure/claude-1.done");
    let loom_bin = Path::new("/usr/local/bin/loom");
    let slash = "/pressure doc/plans/PLAN-foo.md";
    let args = claude_args(slash, &marker, "opus", "xhigh", loom_bin);
    assert!(!args.iter().any(|a| a == "-p" || a == "--print"));
    assert_eq!(args[0], "--permission-mode");
    assert_eq!(args[1], "auto");
    assert_eq!(args[2], "--model");
    assert_eq!(args[3], "opus");
    assert_eq!(args[4], "--effort");
    assert_eq!(args[5], "xhigh");
    // The slash invocation is the final positional argument.
    assert_eq!(args.last().unwrap(), "/pressure doc/plans/PLAN-foo.md");
    // The appended system prompt names the marker so the driver can auto-close.
    let joined = args.join(" ");
    assert!(joined.contains("--append-system-prompt"));
    assert!(joined.contains("/repo/.loom/work/pressure/claude-1.done"));
    assert!(joined.contains("--settings"));
    assert!(joined.contains("/usr/local/bin/loom hook pressure-marker"));
}

/// Fake codex for the runner tests: accepts only `gpt-9-good`, fails
/// `gpt-9-broken` with an unrelated error, and reports every other `-m`
/// model as not supported, the way the ChatGPT-account API does.
const FAKE_CODEX: &str = r#"for arg in "$@"; do
  [ "$prev" = "-m" ] && model="$arg"
  prev="$arg"
done
case "$model" in
  gpt-9-good) exit 0 ;;
  gpt-9-broken) echo "stream error talking to $model"; exit 3 ;;
  gpt-9-quoted) echo "the '$model' model is not supported (quoted output)"; exit 1 ;;
esac
echo "ERROR: The '$model' model is not supported when using Codex with a ChatGPT account."
exit 1
"#;

/// `/bin/sh` reads `exec` in the repo dir, avoiding ETXTBSY; each attempt exits
/// immediately, and `join` waits for the runner before its temp dir is removed.
fn run_fake_codex(candidates: &[&str]) -> CodexOutcome {
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("exec"), FAKE_CODEX).unwrap();
    let log = repo.path().join("codex.log");
    let run = spawn_codex_with_fallback(
        Path::new("/bin/sh"),
        repo.path(),
        "$pressure doc/plans/PLAN-foo.md",
        &log,
        candidates.iter().map(|model| model.to_string()).collect(),
        "xhigh",
    )
    .unwrap();
    run.join().unwrap()
}

#[test]
fn test_codex_fallback_moves_on_when_the_model_is_unsupported() {
    let outcome = run_fake_codex(&["gpt-9-gone", "gpt-9-good"]);
    assert!(outcome.status.success());
    assert_eq!(outcome.model_used, "gpt-9-good");
    assert_eq!(outcome.tried, ["gpt-9-gone", "gpt-9-good"]);
    assert!(!outcome.exhausted);
    assert_eq!(outcome.notes.len(), 1);
    // The note carries the failed attempt's error: its log was re-created.
    assert!(outcome.notes[0].starts_with(
        "codex model gpt-9-gone is unavailable to this account — fell back to gpt-9-good\n"
    ));
    assert!(outcome.notes[0].contains("The 'gpt-9-gone' model is not supported"));
}

#[test]
fn test_codex_fallback_exhausted_keeps_the_last_failure() {
    let outcome = run_fake_codex(&["gpt-9-gone", "gpt-9-also-gone"]);
    assert_eq!(outcome.status.code(), Some(1));
    assert_eq!(outcome.model_used, "gpt-9-also-gone");
    assert_eq!(outcome.tried, ["gpt-9-gone", "gpt-9-also-gone"]);
    assert!(outcome.exhausted);
    assert_eq!(outcome.notes.len(), 1);
}

#[test]
fn test_codex_fallback_walks_three_candidates() {
    let outcome = run_fake_codex(&["gpt-9-gone", "gpt-9-also-gone", "gpt-9-good"]);
    assert!(outcome.status.success());
    assert_eq!(outcome.model_used, "gpt-9-good");
    assert_eq!(
        outcome.tried,
        ["gpt-9-gone", "gpt-9-also-gone", "gpt-9-good"]
    );
    assert!(!outcome.exhausted);
    assert_eq!(outcome.notes.len(), 2);
}

#[test]
fn test_codex_fallback_ignores_unprefixed_unavailable_text() {
    let outcome = run_fake_codex(&["gpt-9-quoted", "gpt-9-good"]);
    assert_eq!(outcome.status.code(), Some(1));
    assert_eq!(outcome.tried, ["gpt-9-quoted"]);
    assert!(!outcome.exhausted);
    assert!(outcome.notes.is_empty());
}

#[test]
fn test_codex_fallback_ignores_unrelated_failures() {
    let outcome = run_fake_codex(&["gpt-9-broken", "gpt-9-good"]);
    assert_eq!(outcome.status.code(), Some(3));
    assert_eq!(outcome.tried, ["gpt-9-broken"]);
    assert!(!outcome.exhausted);
    assert!(outcome.notes.is_empty());
}

#[test]
fn test_codex_args_shape() {
    let repo = Path::new("/repo");
    let args = codex_args(
        repo,
        "$pressure doc/plans/PLAN-foo.md",
        "gpt-6.2-sol",
        "high",
    );
    assert_eq!(args[0], "exec");
    assert!(args.contains(&"gpt-6.2-sol".to_string()));
    assert!(args.contains(&"model_reasoning_effort=high".to_string()));
    assert_eq!(args.last().unwrap(), "$pressure doc/plans/PLAN-foo.md");
}

#[test]
fn test_outcome_lines_recorded() {
    let outcome = PipelineOutcome::Recorded {
        line: "record line".into(),
    };
    assert_eq!(
        outcome_lines(&outcome, "doc/plans/PLAN-foo.md"),
        [
            "✓ Pressure test complete.",
            "✓ recorded in doc/plans/PLAN-foo.md: record line",
        ]
    );
}

#[test]
fn test_outcome_lines_record_skipped() {
    let outcome = PipelineOutcome::RecordSkipped {
        line: "record line".into(),
        why: "plan moved".into(),
    };
    assert_eq!(
        outcome_lines(&outcome, "doc/plans/PLAN-foo.md"),
        ["! doc/plans/PLAN-foo.md is no longer at the path the run started with; not recorded: record line"]
    );
}

#[test]
fn test_completion_instruction_workspace_preserves_original_text() {
    let marker = Path::new("/repo/.loom/work/pressure/claude-1.done");
    let expected = format!(
        "AUTONOMOUS RUN: this Claude session was launched by `loom pressure`; no human will end it for you. \
         When the task is FULLY complete and the plan file is fully updated (after every subagent has finished), \
         or when your command finds nothing to do or tells you to stop without changing anything, \
         your FINAL action MUST be to run exactly this shell command and nothing after it: touch -- {}. \
         Do not run it earlier. That path is inside the repo's gitignored `.loom/work/` because the agent sandbox \
         mounts /tmp read-only; creating this one marker is the sanctioned exception to the rule against \
         writing under `.loom/work/` directly. Once that file exists the driver closes this session.",
        marker.display()
    );
    assert_eq!(
        completion_instruction(marker, MarkerHome::Workspace),
        expected
    );
}

#[test]
fn test_outcome_lines_stopped_is_silent() {
    let outcome = PipelineOutcome::Stopped {
        step: "round 1 /pressure".into(),
        reason: "interrupted".into(),
    };
    assert!(outcome_lines(&outcome, "doc/plans/PLAN-foo.md").is_empty());
}

#[test]
fn models_line_names_no_address_model_without_codex() {
    let models = default_models();
    let without = super::dry_run::models_line(&models, false, None);
    assert_eq!(without, "claude=opus/high  codex=not installed");
    assert_eq!(
        super::dry_run::models_line(&models, true, None),
        "claude=opus/high  codex=gpt-6.2-sol/high  address=opus/high"
    );
    let agy_only = super::dry_run::models_line(&models, false, Some("gemini-4-carbon-high"));
    assert_eq!(
        agy_only,
        "claude=opus/high  codex=not installed  address=opus/high  agy=gemini-4-carbon-high"
    );
}

thread_local! {
    static AGY_SPAWNS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn counting_spawn(
    request: &crate::agy::print::PrintRequest,
    stop: &crate::agy::print::PrintStop,
) -> anyhow::Result<Box<dyn crate::pressure::agy_review::AgyProcess>> {
    AGY_SPAWNS.with(|count| count.set(count.get() + 1));
    crate::pressure::agy_env::test_support::recording_spawn(request, stop)
}

/// A repository with `doc/plans/PLAN-x.md`, a plan outside it, a symlink in `doc/plans` to
/// that plan, and an alias of `doc/plans`.
#[cfg(unix)]
struct PlanLayout {
    _repo: TempDir,
    _other: TempDir,
    root: PathBuf,
    plans: PathBuf,
    inside: PathBuf,
    outside: PathBuf,
    link: PathBuf,
}

#[cfg(unix)]
impl PlanLayout {
    fn new() -> Self {
        let repo = TempDir::new().unwrap();
        let root = canonical(&repo);
        let plans = root.join("doc/plans");
        fs::create_dir_all(&plans).unwrap();
        let inside = plans.join("PLAN-x.md");
        fs::write(&inside, "# plan\n").unwrap();
        let other = TempDir::new().unwrap();
        let outside = canonical(&other).join("PLAN-y.md");
        fs::write(&outside, "# plan\n").unwrap();
        let link = plans.join("PLAN-link.md");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        std::os::unix::fs::symlink(&plans, root.join("plans-alias")).unwrap();
        Self {
            _repo: repo,
            _other: other,
            root,
            plans,
            inside,
            outside,
            link,
        }
    }

    /// The preview of a one-round run of `plan` on a host without Codex.
    fn dry_run(&self, plan: &Path, models: &PressureModels, agy: &agy::AgyPlan) -> String {
        let report = crate::pressure::paths::codex_report_path(plan);
        let agy_report = crate::pressure::paths::agy_report_path(plan);
        let invocation = plan.to_string_lossy().into_owned();
        render_dry_run(&DryRun {
            rounds: 1,
            invocation: &invocation,
            report: &report,
            repo_root: &self.root,
            marker: Path::new("/repo/.loom/work/pressure/claude-1.done"),
            codex_log: Path::new("/repo/.loom/work/pressure/codex-1.log"),
            models,
            codex: &crate::pressure::agy_env::test_support::no_codex(),
            loom_bin: Path::new("/usr/local/bin/loom"),
            agy_report: &agy_report,
            agy,
        })
    }
}

#[cfg(unix)]
#[test]
fn agy_sees_only_plans_inside_the_repository() {
    use crate::pressure::agy_review::agy_plan_visible;

    let layout = PlanLayout::new();
    let root = &layout.root;
    for plan in [&layout.outside, &layout.link] {
        let reason = agy_plan_visible(root, plan).expect_err("outside the repository");
        assert!(reason.contains("is outside the repository"), "{reason}");
    }
    assert_eq!(agy_plan_visible(root, &layout.inside), Ok(()));
    assert_eq!(
        agy_plan_visible(root, &root.join("plans-alias/PLAN-x.md")),
        Ok(())
    );
    let missing = agy_plan_visible(root, &layout.plans.join("PLAN-gone.md")).unwrap_err();
    assert!(
        missing.starts_with("cannot resolve the plan path"),
        "{missing}"
    );
}

#[cfg(unix)]
#[test]
fn external_plan_skips_agy_with_a_reason() {
    use crate::pressure::agy_env::test_support::{install, native, no_codex};
    use crate::pressure::agy_review::agy_plan_visible;

    let layout = PlanLayout::new();
    let _seam = install(native, counting_spawn, no_codex);
    let models = default_models();
    let decide = |plan: &Path| {
        let visible = agy_plan_visible(&layout.root, plan);
        agy::AgyPlan::decide(&models, crate::pressure::agy_env::agy_lane(), visible).unwrap()
    };
    let decision = decide(&layout.outside);
    let agy::AgyPlan::Skip(reason) = &decision else {
        panic!("an external plan runs no agy review: {decision:?}");
    };
    assert!(reason.contains("is outside the repository"), "{reason}");
    assert_eq!(
        decide(&layout.inside),
        agy::AgyPlan::Run {
            label: "gemini-4-carbon-high".into()
        }
    );

    let out = layout.dry_run(&layout.outside, &models, &decision);
    assert!(
        out.contains(&format!("agy review skipped: {reason}")),
        "{out}"
    );
    assert!(!out.contains("read-only review"), "{out}");
    assert_eq!(AGY_SPAWNS.with(std::cell::Cell::get), 0);
}

#[cfg(unix)]
#[test]
fn an_unavailable_agy_lane_prints_no_agy_line() {
    let layout = PlanLayout::new();
    let models = default_models();
    let lane = crate::agy::AgyLane::Unavailable("agy CLI not found".into());
    let decision = agy::AgyPlan::decide(&models, lane, Err("outside".into())).unwrap();
    assert_eq!(decision, agy::AgyPlan::Unavailable);
    assert_eq!(decision.skip_notice(), None);
    let out = layout.dry_run(&layout.inside, &models, &decision);
    // The header, above the step list (whose stale-report deletes name the agy file).
    let header = out.split("\n  1. ").next().unwrap();
    for absent in ["agy", "Agy", "Reviewers:"] {
        assert!(!header.contains(absent), "{absent:?} shown:\n{out}");
    }
}

#[test]
fn an_effort_the_model_does_not_offer_fails_whatever_the_lane() {
    let mut models = default_models();
    models.agy_effort = "xhigh".into();
    let error = agy::AgyPlan::decide(&models, crate::agy::AgyLane::Native, Ok(()))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("agy effort xhigh is not offered by gemini-4-carbon"),
        "{error}"
    );
}
