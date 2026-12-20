use super::*;

use std::fs;

use crate::agy::AGY_EFFORTS;
use crate::plan_server::authoring::Take;
use crate::plan_server::context::BindInfo;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
use crate::planning::runtime::runtime_paths_under;
use crate::planning::watch::OwnWrites;
use crate::pressure::availability::CodexAvailability;
use tempfile::TempDir;

type SlotField = fn(&mut PressureSlots) -> &mut String;

const SLOT_VOCABULARIES: [(SlotField, &[&str]); 8] = [
    (|s| &mut s.claude_model, CLAUDE_MODELS),
    (|s| &mut s.claude_effort, ALLOWED_REASONING_EFFORTS),
    (|s| &mut s.codex_model, CODEX_MODELS),
    (|s| &mut s.codex_effort, CODEX_EFFORTS),
    (|s| &mut s.address_model, CLAUDE_MODELS),
    (|s| &mut s.address_effort, ALLOWED_REASONING_EFFORTS),
    (|s| &mut s.agy_model, AGY_MODELS),
    // Every effort: the slots' model (neon) offers all four.
    (|s| &mut s.agy_effort, AGY_EFFORTS),
];

fn project(files: &[(&str, &str)]) -> (TempDir, Project) {
    let temp = tempfile::tempdir().unwrap();
    for (relative, contents) in files {
        let path = temp.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let project = Project::load(temp.path()).unwrap();
    (temp, project)
}

fn slots() -> PressureSlots {
    PressureSlots {
        rounds: 2,
        claude_model: CLAUDE_MODELS[0].into(),
        claude_effort: ALLOWED_REASONING_EFFORTS[0].into(),
        codex_model: CODEX_MODELS[0].into(),
        codex_effort: CODEX_EFFORTS[0].into(),
        agy_model: crate::agy::AGY_MODEL_NEON.into(),
        agy_effort: "high".into(),
        address_model: CLAUDE_MODELS[0].into(),
        address_effort: ALLOWED_REASONING_EFFORTS[0].into(),
    }
}

fn start(plan: &str) -> PressureStart {
    PressureStart {
        plan: plan.into(),
        slots: slots(),
    }
}

fn context(read_only: bool) -> (TempDir, PlanContext, BrowserId) {
    let (temp, project) = project(&[("doc/plans/PLAN-a.md", "# A\n")]);
    let problems = if read_only {
        vec![MissingPrereq {
            what: PrereqKind::Tmux,
            message: "missing tmux".into(),
            fix: "install tmux".into(),
        }]
    } else {
        Vec::new()
    };
    let ctx = PlanContext::new(
        project.root,
        ReadOnly::from_problems(problems),
        BindInfo::new("127.0.0.1:7272".parse().unwrap(), "token"),
        OwnWrites::default(),
    )
    .unwrap();
    ctx.services()
        .pressure_running()
        .0
        .store(true, Ordering::SeqCst);
    let browser = BrowserId::parse(&"a".repeat(32)).unwrap();
    (temp, ctx, browser)
}

fn assert_disabled(result: PressureOptions, reason: &str) {
    assert!(!result.available);
    assert_eq!(result.disabled_reason.as_deref(), Some(reason));
    assert!(
        result.running,
        "running remains visible behind earlier refusals"
    );
}

fn no_agy() -> AgyLane {
    AgyLane::Unavailable("agy CLI not found".into())
}

fn ready() -> CodexAvailability {
    CodexAvailability::from_parts(Some("/usr/bin/codex".into()), true)
}

#[test]
#[serial_test::serial]
fn a_missing_codex_binary_leaves_read_only_to_disable() {
    let (_temp, ctx, browser) = context(true);
    let none = CodexAvailability::from_parts(None, false);
    let result = options_with(&ctx, &browser, &none, &no_agy());
    assert_eq!(result.codex_missing.as_deref(), none.missing_reason());
    assert!(result.codex_missing.is_some());
    assert_disabled(result, disabled_reason::READ_ONLY);
}

#[test]
#[serial_test::serial]
fn a_missing_skill_leaves_read_only_and_running_to_disable() {
    let skill_missing = CodexAvailability::from_parts(Some("/usr/bin/codex".into()), false);
    let (_temp, ctx, browser) = context(true);
    let result = options_with(&ctx, &browser, &skill_missing, &no_agy());
    assert_eq!(
        result.codex_missing.as_deref(),
        skill_missing.missing_reason()
    );
    assert_disabled(result, disabled_reason::READ_ONLY);

    let (_temp, ctx, browser) = context(false);
    ctx.require_authoring(&browser, Take::TakeIfFree).unwrap();
    assert_disabled(
        options_with(&ctx, &browser, &skill_missing, &no_agy()),
        disabled_reason::RUNNING,
    );
}

#[test]
#[serial_test::serial]
fn read_only_precedes_running() {
    let (_temp, ctx, browser) = context(true);
    assert_disabled(
        options_with(&ctx, &browser, &ready(), &no_agy()),
        disabled_reason::READ_ONLY,
    );
}

#[test]
#[serial_test::serial]
fn another_holder_precedes_running() {
    let (_temp, ctx, holder) = context(false);
    ctx.require_authoring(&holder, Take::TakeIfFree).unwrap();
    let viewer = BrowserId::parse(&"b".repeat(32)).unwrap();
    assert_disabled(
        options_with(&ctx, &viewer, &ready(), &no_agy()),
        disabled_reason::NOT_HOLDER,
    );
}

#[test]
#[serial_test::serial]
fn running_disables_the_holder() {
    let (_temp, ctx, browser) = context(false);
    ctx.require_authoring(&browser, Take::TakeIfFree).unwrap();
    assert_disabled(
        options_with(&ctx, &browser, &ready(), &no_agy()),
        disabled_reason::RUNNING,
    );
}

#[test]
#[serial_test::serial]
fn available_with_free_authoring_or_the_requesters_lease() {
    let (_temp, ctx, browser) = context(false);
    ctx.services()
        .pressure_running()
        .0
        .store(false, Ordering::SeqCst);
    for held in [false, true] {
        if held {
            ctx.require_authoring(&browser, Take::TakeIfFree).unwrap();
        }
        let result = options_with(&ctx, &browser, &ready(), &no_agy());
        assert!(result.available);
        assert_eq!(result.disabled_reason, None);
        assert!(!result.running);
        assert_eq!(result.plans, ["doc/plans/PLAN-a.md"]);
        assert_eq!(result.defaults, default_slots(ctx.root()));
        assert_eq!(result.defaults.rounds, 1);
        assert_eq!(result.claude_models, CLAUDE_MODELS);
        assert_eq!(result.claude_efforts, ALLOWED_REASONING_EFFORTS);
        assert_eq!(result.codex_models, CODEX_MODELS);
        assert_eq!(result.codex_efforts, CODEX_EFFORTS);
    }
}

#[test]
fn written_plans_follow_metaplan_then_filename_order_without_duplicates() {
    let (_temp, project) = project(&[
        (
            "doc/plans/feature/index.md",
            "# Plans\n\n## First `PLAN-z.md`\n\n## Again `PLAN-z.md`\n\n\
             ## Follow-ups\n\n## Next `PLAN-y.md`\n\n## Again `PLAN-z.md`\n",
        ),
        ("doc/plans/feature/PLAN-a.md", "# A\n"),
        ("doc/plans/feature/PLAN-a-child.md", "# A child\n"),
        ("doc/plans/feature/PLAN-b.md", "# B\n"),
        ("doc/plans/feature/PLAN-y.md", "# Y\n"),
        ("doc/plans/feature/PLAN-z.md", "# Z\n"),
    ]);
    assert_eq!(
        written_plans(&project),
        [
            "doc/plans/feature/PLAN-z.md",
            "doc/plans/feature/PLAN-y.md",
            "doc/plans/feature/PLAN-a-child.md",
            "doc/plans/feature/PLAN-a.md",
            "doc/plans/feature/PLAN-b.md",
        ]
    );
}

#[test]
#[serial_test::serial]
fn plan_not_written_refuses_locked_outside_archived_and_superseded_paths() {
    let (_temp, project) = project(&[
        ("doc/plans/PLAN-a.md", "# A\n"),
        ("doc/plans/IN_PROGRESS-PLAN-b.md", "# B\n"),
        ("doc/plans/PLAN-b.md", "# Stray B\n"),
        ("doc/plans/DONE-PLAN-c.md", "# C\n"),
        ("doc/plans/RETIRED-PLAN-d.md", "# D\n"),
        ("doc/plans/archive/PLAN-e.md", "# E\n"),
        ("doc/product/index.md", "# Vision\n"),
    ]);
    for path in [
        "doc/plans/IN_PROGRESS-PLAN-b.md",
        "doc/plans/PLAN-b.md",
        "doc/plans/DONE-PLAN-c.md",
        "doc/plans/RETIRED-PLAN-d.md",
        "doc/plans/archive/PLAN-e.md",
        "doc/product/index.md",
        "doc/plans/PLAN-missing.md",
        "doc/plans/../plans/PLAN-a.md",
        "doc/plans/./PLAN-a.md",
        "/doc/plans/PLAN-a.md",
    ] {
        assert_eq!(
            validate_start(&project, &start(path)),
            Err("plan_not_written".into()),
            "{path}"
        );
    }
    assert_eq!(written_plans(&project), ["doc/plans/PLAN-a.md"]);
    assert_eq!(
        validate_start(&project, &start("doc/plans/PLAN-a.md")),
        Ok(())
    );
}

#[test]
fn resolve_start_replaces_a_superseded_codex_model_and_leaves_others_for_validation() {
    let mut request = start("doc/plans/PLAN-a.md");
    request.slots.codex_model = "gpt-0.1-astra".into();
    resolve_start(&mut request);
    assert_eq!(
        request.slots.codex_model,
        crate::codex::CODEX_IMPLEMENTER_MODEL_ASTRA
    );
    for id in ["gpt-0.1-nova", "gpt-999-astra", ""] {
        request.slots.codex_model = id.into();
        resolve_start(&mut request);
        assert_eq!(request.slots.codex_model, id);
    }
}

#[test]
#[serial_test::serial]
fn invalid_model_refuses_each_slot() {
    let (_temp, project) = project(&[("doc/plans/PLAN-a.md", "# A\n")]);
    for (field, _) in SLOT_VOCABULARIES {
        for invalid in ["", "unknown", "HIGH"] {
            let mut request = start("doc/plans/PLAN-a.md");
            *field(&mut request.slots) = invalid.into();
            assert_eq!(
                validate_start(&project, &request),
                Err("invalid_model".into())
            );
        }
    }
    let mut request = start("doc/plans/PLAN-a.md");
    request.slots.codex_effort = "max".into();
    assert_eq!(
        validate_start(&project, &request),
        Err("invalid_model".into())
    );
}

#[test]
fn every_declared_model_and_effort_is_accepted_in_its_slot() {
    for (field, values) in SLOT_VOCABULARIES {
        for value in values {
            let mut selected = slots();
            *field(&mut selected) = (*value).into();
            assert_eq!(validate_slots(&selected), Ok(()), "{value}");
        }
    }
}

#[test]
#[serial_test::serial]
fn invalid_rounds_refuses_zero_and_values_above_ten() {
    let (_temp, project) = project(&[("doc/plans/PLAN-a.md", "# A\n")]);
    for rounds in [0, 11, u32::MAX] {
        let mut request = start("doc/plans/PLAN-a.md");
        request.slots.rounds = rounds;
        assert_eq!(
            validate_start(&project, &request),
            Err("invalid_rounds".into())
        );
    }
    for rounds in [1, 10] {
        assert_eq!(validate_slots(&PressureSlots { rounds, ..slots() }), Ok(()));
    }
}

#[test]
fn config_blocked_refuses_persisted_blocks_and_clearing_allows_start() {
    let (temp, project) = project(&[("doc/plans/PLAN-a.md", "# A\n")]);
    let runtime = runtime_paths_under(&temp.path().join("user"), &project.root).unwrap();
    assert_eq!(validate_config(&runtime), Ok(()));
    StartBlocks::block(&runtime, "hooks changed", &[".claude/settings.json".into()]).unwrap();
    assert_eq!(validate_config(&runtime), Err("config_blocked".into()));
    StartBlocks::clear(&runtime).unwrap();
    assert_eq!(validate_config(&runtime), Ok(()));
}

#[test]
fn config_blocked_fails_closed_on_malformed_state() {
    let (temp, project) = project(&[("doc/plans/PLAN-a.md", "# A\n")]);
    let runtime = runtime_paths_under(&temp.path().join("user"), &project.root).unwrap();
    StartBlocks::block(&runtime, "hooks changed", &[]).unwrap();
    fs::write(runtime.dir.join("config-block.json"), "not json").unwrap();
    assert_eq!(validate_config(&runtime), Err("config_blocked".into()));
}

#[test]
fn carbon_offers_no_xhigh() {
    let carbon = PressureSlots {
        agy_model: crate::agy::AGY_MODEL_CARBON.into(),
        agy_effort: "xhigh".into(),
        ..slots()
    };
    assert_eq!(validate_slots(&carbon), Err("invalid_model".into()));
}

#[test]
#[serial_test::serial]
fn agy_missing_carries_the_lane_reason() {
    let (_temp, ctx, browser) = context(false);
    let result = options_with(&ctx, &browser, &ready(), &no_agy());
    assert_eq!(result.agy_missing.as_deref(), Some("agy CLI not found"));
    let native = options_with(&ctx, &browser, &ready(), &AgyLane::Native);
    assert_eq!(native.agy_missing, None);
    assert_eq!(native.agy_models, AGY_MODELS);
    let carbon = &native.agy_efforts[crate::agy::AGY_MODEL_CARBON];
    assert_eq!(carbon, &["low", "medium", "high"]);
}

#[test]
#[serial_test::serial]
fn without_agy_a_start_takes_the_agy_defaults() {
    let (_temp, project) = project(&[("doc/plans/PLAN-a.md", "# A\n")]);
    let mut request = start("doc/plans/PLAN-a.md");
    request.slots.agy_model = crate::agy::AGY_MODEL_CARBON.into();
    request.slots.agy_effort = "xhigh".into();
    let mut native = request.clone();
    settle_agy_slots(&mut native, &AgyLane::Native);
    assert_eq!(
        validate_start(&project, &native),
        Err("invalid_model".into())
    );
    settle_agy_slots(&mut request, &no_agy());
    assert_eq!(request.slots.agy_model, DEFAULT_PRESSURE_AGY_MODEL);
    assert_eq!(request.slots.agy_effort, DEFAULT_PRESSURE_AGY_EFFORT);
    assert_eq!(validate_start(&project, &request), Ok(()));
}

#[cfg(unix)]
#[test]
#[serial_test::serial]
fn a_plans_shelf_outside_the_repository_is_why_agy_is_missing() {
    let (_temp, ctx, browser) = context(false);
    let elsewhere = tempfile::tempdir().unwrap();
    let plans = ctx.root().join("doc/plans");
    fs::rename(&plans, elsewhere.path().join("plans")).unwrap();
    std::os::unix::fs::symlink(elsewhere.path().join("plans"), &plans).unwrap();
    let result = options_with(&ctx, &browser, &ready(), &AgyLane::Native);
    let reason = result
        .agy_missing
        .expect("the shelf is outside the repository");
    assert!(reason.contains("is outside the repository"), "{reason}");
}

#[test]
#[serial_test::serial]
fn a_configured_agy_effort_its_model_lacks_falls_back_to_the_defaults() {
    let config = "[pressure]\nagy_model = \"gemini-4-carbon\"\nagy_effort = \"xhigh\"\n";
    let (_temp, project) = project(&[(".loom/work/config.toml", config)]);
    let defaults = default_slots(&project.root);
    assert_eq!(defaults.agy_model, DEFAULT_PRESSURE_AGY_MODEL);
    assert_eq!(defaults.agy_effort, DEFAULT_PRESSURE_AGY_EFFORT);
    assert_eq!(validate_slots(&defaults), Ok(()));
}
