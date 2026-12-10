//! Contract: a missing Codex leaves the pressure offer open and says which part is missing.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::*;
use crate::plan_server::context::BindInfo;
use crate::plan_server::prereq::ReadOnly;
use crate::planning::watch::OwnWrites;
use crate::pressure::availability::CodexAvailability;

/// A writable context with one plan, no run in progress and no authoring holder.
fn available_context() -> (tempfile::TempDir, PlanContext, BrowserId) {
    let temp = tempfile::tempdir().unwrap();
    let plan = temp.path().join("doc/plans/PLAN-a.md");
    std::fs::create_dir_all(plan.parent().unwrap()).unwrap();
    std::fs::write(&plan, "# A\n").unwrap();
    let project = Project::load(temp.path()).unwrap();
    let ctx = PlanContext::new(
        project.root,
        ReadOnly::from_problems(Vec::new()),
        BindInfo::new("127.0.0.1:7272".parse().unwrap(), "token"),
        OwnWrites::default(),
    )
    .unwrap();
    ctx.services()
        .pressure_running()
        .0
        .store(false, Ordering::SeqCst);
    let browser = BrowserId::parse(&"a".repeat(32)).unwrap();
    (temp, ctx, browser)
}

#[test]
#[serial_test::serial]
fn a_missing_codex_leaves_the_offer_open() {
    let (_temp, ctx, browser) = available_context();
    let codex = PathBuf::from("/usr/bin/codex");

    let no_binary = options_for(&ctx, &browser, &CodexAvailability::from_parts(None, false));
    assert!(no_binary.available);
    assert_eq!(no_binary.disabled_reason, None);
    assert_eq!(
        no_binary.codex_missing.as_deref(),
        Some("The codex CLI is not installed.")
    );

    let no_skill = options_for(
        &ctx,
        &browser,
        &CodexAvailability::from_parts(Some(codex.clone()), false),
    );
    assert!(no_skill.available);
    let reason = no_skill.codex_missing.unwrap_or_default();
    assert!(
        reason.contains("pressure skill is not installed"),
        "{reason}"
    );

    let ready = options_for(
        &ctx,
        &browser,
        &CodexAvailability::from_parts(Some(codex), true),
    );
    assert_eq!(ready.codex_missing, None);
}
