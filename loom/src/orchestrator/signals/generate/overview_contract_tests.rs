//! Contract: a work directory whose `config.toml` holds a `[plan]` table still
//! gives the signal the plan's Overview section.

use super::build_embedded_context_with_stage;
use std::fs;

const PLAN_PATH: &str = "doc/plans/PLAN-example.md";
const OVERVIEW_SENTENCE: &str = "This plan teaches the parser to read dates.";

#[test]
fn overview_survives_a_config_table() {
    let project = tempfile::tempdir().unwrap();
    let work_dir = project.path().join(".loom").join("work");
    let plan = project.path().join(PLAN_PATH);
    fs::create_dir_all(&work_dir).unwrap();
    fs::create_dir_all(plan.parent().unwrap()).unwrap();
    fs::write(
        work_dir.join("config.toml"),
        format!("[plan]\nsource_path = \"{PLAN_PATH}\"\nplan_id = \"example\"\n"),
    )
    .unwrap();
    fs::write(
        &plan,
        format!("# PLAN: Example\n\n## Overview\n\n{OVERVIEW_SENTENCE}\n\n## Stages\n\nNone.\n"),
    )
    .unwrap();

    let resolved = crate::fs::resolve_source_path(&work_dir).unwrap().unwrap();
    assert!(resolved.is_file(), "the fixture's plan must resolve");

    let overview = build_embedded_context_with_stage(&work_dir, None, None)
        .plan_overview
        .expect("the plan has an Overview section, so the context must carry it");

    assert!(overview.contains(OVERVIEW_SENTENCE), "got: {overview}");
}
