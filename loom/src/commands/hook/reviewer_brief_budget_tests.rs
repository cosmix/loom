//! Brief tests for the integration file-list budget and a failed stage listing.

use super::*;
use tempfile::TempDir;

fn realistic_paths(count: usize) -> Vec<String> {
    (0..count)
        .map(|i| format!("loom/src/commands/hook/reviewer/file_{i:03}_x.rs"))
        .collect()
}

#[test]
fn two_hundred_realistic_paths_are_all_listed() {
    let files = realistic_paths(200);
    assert!(files.iter().all(|path| path.len() >= 45));
    let mut ctx = context(&[]);
    ctx.changed = Ok(PlanChange {
        files: files.clone(),
        missing: Vec::new(),
    });
    let text = render_integration(&ctx, usize::MAX);
    for path in &files {
        assert!(
            text.contains(&format!("  - {path}\n")),
            "{path} is not listed"
        );
    }
    assert!(!text.contains("more\n"), "{text}");
    assert!(!text.contains("by directory"), "{text}");
}

#[test]
fn unlisted_paths_are_summarised_by_directory() {
    let mut files = realistic_paths(250);
    files.extend(["skills/a/SKILL.md".to_string(), "zzz.md".to_string()]);
    let mut ctx = context(&[]);
    ctx.changed = Ok(PlanChange {
        files,
        missing: Vec::new(),
    });
    let text = render_integration(&ctx, usize::MAX);
    assert!(
        text.ends_with(
            "  - ... 52 more not listed, by directory: loom/src (50), (repository root) (1), skills/a (1)\n"
        ),
        "{text}"
    );
}

#[test]
fn a_failed_stage_listing_is_reported_not_read_as_an_empty_plan() {
    let temp = TempDir::new().expect("tempdir");
    let ctx = IntegrationContext::collect(
        temp.path(),
        temp.path(),
        "main",
        Err(anyhow::anyhow!("Failed to parse stage from: stages/bad.md")),
        "stage-x",
    );
    let text = render_integration(&ctx, MAX_BRIEF_BYTES);
    assert!(
        text.contains("- Files the plan changed: unavailable (stage listing failed: Failed to parse stage from: stages/bad.md)\n"),
        "{text}"
    );
    assert!(!text.contains("has completed"), "{text}");
}

/// An integration-verify context at every fixed-list budget: a long briefs
/// directory, more `consumer_deferred` stages and stages not found than are listed,
/// and `files` long paths.
fn worst_context(files: usize) -> IntegrationContext {
    let long = |i: usize| format!("{}-{i:03}", "s".repeat(60));
    IntegrationContext {
        briefs_dir: Some(format!("doc/plans/briefs/{}/", "b".repeat(300))),
        changed: Ok(PlanChange {
            files: (0..files)
                .map(|i| format!("loom/src/commands/{}/file_{i:03}.rs", "d".repeat(40)))
                .collect(),
            missing: (0..80).map(long).collect(),
        }),
        deferred: (0..80).map(|i| (long(i), "r".repeat(400))).collect(),
    }
}

/// The whole brief, integration section included, and the Rule 5 preamble share
/// one SubagentStart `additionalContext`, which Claude Code caps at 10,000
/// characters; `subagent-start.sh` uses the same cap.
#[test]
fn a_capped_brief_fits_beside_the_preamble_in_one_hook_context() {
    let hook = crate::fs::permissions::constants::HOOK_SUBAGENT_START;
    assert!(
        hook.contains(&format!("\nCONTEXT_MAX_BYTES={HOOK_CONTEXT_MAX_BYTES}\n")),
        "subagent-start.sh and the brief disagree on the hook context cap"
    );
    let statements: Vec<String> = (0..25).map(|i| format!("assert!(x > {i});")).collect();
    let refs: Vec<&str> = statements.iter().map(String::as_str).collect();
    for events in [
        Vec::new(),
        vec![edit_view(&refs, None)],
        (0..20).map(|_| edit_view(&refs, None)).collect(),
    ] {
        let context = worst_context(300);
        let brief =
            render(NONCE, "stage-x", "main", &events, Some(&context), None).expect("a brief");
        assert!(
            brief.len() <= MAX_BRIEF_BYTES,
            "{} bytes:\n{brief}",
            brief.len()
        );
        let deferred = brief
            .find("(consumer_deferred):")
            .expect("deferred stages listed");
        let not_found = brief
            .find("- Stages not found")
            .expect("missing stages listed");
        let files = brief
            .find("- Files the plan changed (300):")
            .expect("file list title");
        assert!(deferred < files && not_found < files, "{brief}");
        assert!(
            brief.contains("- Plan briefs: `doc/plans/briefs/"),
            "{brief}"
        );
        assert!(brief.contains(" more not listed"), "{brief}");
    }
}

/// The fixed part reserved ahead of the events always leaves the events their
/// omission line and the file list its title.
#[test]
fn the_worst_integration_head_leaves_room_in_the_brief() {
    let head = integration_head(&worst_context(0)).len();
    let marker = format!("{MARKER_PREFIX}reviewer-brief nonce={NONCE} --> \n").len();
    assert!(
        marker + head + OMISSION_RESERVE + 64 <= MAX_BRIEF_BYTES,
        "head is {head} bytes"
    );
}
