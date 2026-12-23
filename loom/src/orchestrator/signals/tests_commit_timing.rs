//! Pins the commit-timing doctrine (`append_commit_timing_rules`, `helpers.rs`):
//! commits are the ORCHESTRATOR's, made at completion after verification or
//! before filing a block or dispute. The doctrine is shared across prefixes and
//! `CLAUDE.md.template`; these tests pin the sentinel phrases across every
//! surface so a reword in one place cannot silently drift from the others.

use std::fs;

use tempfile::TempDir;

use super::super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_knowledge_stable_prefix, generate_stable_prefix,
};
use super::super::format::format_signal_content;
use super::super::generate::generate_signal_with_metrics;
use super::super::merge::format_merge_signal_content;
use super::super::test_prose::{stable_prefix_generators, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL};
use super::{create_test_session, create_test_stage, create_test_worktree};

#[test]
fn commit_timing_doctrine_present_in_all_stable_prefixes() {
    for (name, generator) in stable_prefix_generators() {
        let prefix = generator();
        assert!(
            prefix.contains("When to Commit (ORCHESTRATOR ONLY"),
            "{name} must carry the When-to-Commit header"
        );
        assert!(
            prefix.contains("ONLY as the final step of the stage"),
            "{name} must frame commits as ONLY the final step of the stage"
        );
        assert!(
            prefix.contains("never mid-stage"),
            "{name} must forbid mid-stage commits"
        );
        let exception =
            "Exception: commit before filing a block or dispute when the stage cannot finish.";
        assert!(
            prefix.contains(exception),
            "{name} must state the filing exception"
        );
        assert!(CLAUDE_MD_TEMPLATE.contains(exception));
    }
}

#[test]
fn code_prefixes_gate_commits_on_the_adversarial_review() {
    let standard = generate_stable_prefix();
    let iv = generate_integration_verify_stable_prefix();
    let knowledge = generate_knowledge_stable_prefix();
    let distill = generate_knowledge_distill_stable_prefix();

    for (name, prefix) in [("standard", &standard), ("integration-verify", &iv)] {
        assert!(
            prefix.contains("The mini adversarial code review has RETURNED"),
            "{name} must gate commits on the adversarial review having returned"
        );
    }

    for (name, prefix) in [("knowledge", &knowledge), ("knowledge-distill", &distill)] {
        assert!(
            !prefix.contains("The mini adversarial code review has RETURNED"),
            "{name} emits no code, so it must not gate commits on a code review"
        );
        assert!(
            prefix.contains("re-read every knowledge file you wrote"),
            "{name} must gate commits on re-reading the knowledge files it wrote"
        );
    }
}

#[test]
fn commit_timing_sentinels_agree_with_claude_md_template() {
    assert!(
        CLAUDE_MD_TEMPLATE.contains("ONLY as the final step of the stage"),
        "CLAUDE.md.template must frame commits as ONLY the final step of the stage"
    );
    assert!(
        CLAUDE_MD_TEMPLATE.contains("never mid-stage"),
        "CLAUDE.md.template must forbid mid-stage commits"
    );
    assert!(
        CLAUDE_MD_TEMPLATE.contains("When to commit — at exit."),
        "CLAUDE.md.template's Rule 4 must carry the When-to-commit header"
    );

    let sentinel = "commits happen ONLY as the final step of the stage";
    let occurrences = CLAUDE_MD_TEMPLATE.matches(sentinel).count();
    assert_eq!(
        occurrences, 1,
        "hard stop 3's commit-timing sentence must appear exactly once in \
         CLAUDE.md.template, in Rule 4's body - this test does not care which \
         section carries it, only that there is exactly one copy: 0 means the \
         sentence was dropped from Rule 4, 2+ means the verbatim hard-stops \
         recap this stage deleted has been reintroduced; found {occurrences}"
    );
}

#[test]
fn retired_commit_wording_is_gone() {
    let retired = concat!(
        "**Commit to your worktree branch** - it will be ",
        "merged after verification"
    );
    for (name, generator) in stable_prefix_generators() {
        let prefix = generator();
        assert!(
            !prefix.contains(retired),
            "{name} must not carry the retired commit-timing wording"
        );
    }
}

#[test]
fn recitation_carries_the_stage_end_sequence() {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");
    fs::create_dir_all(&work_dir).unwrap();

    let session = create_test_session();
    let stage = create_test_stage();
    let worktree = create_test_worktree();

    let (signal_path, _) =
        generate_signal_with_metrics(&session, &stage, &worktree, &[], None, None, &work_dir)
            .unwrap();
    let content = fs::read_to_string(&signal_path).unwrap();

    let tasks_pos = content
        .find("## Immediate Tasks")
        .expect("signal must carry an Immediate Tasks section");
    let sequence_pos = content
        .find("Stage end sequence (in this order, nothing skipped)")
        .expect("signal must carry the stage end sequence recap");
    assert!(
        sequence_pos > tasks_pos,
        "the stage end sequence recap must be recited AFTER the task list, at \
         the end of the recitation section for maximum attention"
    );
}

#[test]
fn stage_end_sequence_has_no_retired_check_timing() {
    let content = format_signal_content(
        &create_test_session(),
        &create_test_stage(),
        &create_test_worktree(),
        &[],
        None,
        None,
        &Default::default(),
    );
    assert!(content.contains("which verifies every criterion."));
    let (_, sequence) = content
        .split_once("Stage end sequence (in this order, nothing skipped)")
        .expect("stage end sequence");
    let order = [
        "the review round",
        "until clean",
        "the gate: `loom check <stage-id>`",
        "`loom stage commit`",
        "`loom stage complete <stage-id>`",
    ]
    .map(|step| {
        sequence
            .find(step)
            .unwrap_or_else(|| panic!("stage end sequence lost: {step}"))
    });
    assert!(order.is_sorted(), "{sequence}");
    for retired in [
        concat!("ONCE, ", "beside"),
        concat!("Run no `loom check` ", "between"),
    ] {
        assert!(
            !content.contains(retired),
            "standard stage signal still contains `{retired}`"
        );
    }
}

#[test]
fn sandbox_section_names_the_package_cache_grant() {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");
    fs::create_dir_all(&work_dir).unwrap();

    let session = create_test_session();
    let worktree = create_test_worktree();

    let mut enabled_stage = create_test_stage();
    enabled_stage.sandbox.enabled = Some(true);
    let (enabled_path, _) = generate_signal_with_metrics(
        &session,
        &enabled_stage,
        &worktree,
        &[],
        None,
        None,
        &work_dir,
    )
    .unwrap();
    let enabled_content = fs::read_to_string(&enabled_path).unwrap();
    assert!(
        enabled_content.contains("**Package-manager caches:**"),
        "an enabled sandbox must name the package-manager-cache carve-out"
    );

    let mut disabled_stage = create_test_stage();
    disabled_stage.sandbox.enabled = Some(false);
    let (disabled_path, _) = generate_signal_with_metrics(
        &session,
        &disabled_stage,
        &worktree,
        &[],
        None,
        None,
        &work_dir,
    )
    .unwrap();
    let disabled_content = fs::read_to_string(&disabled_path).unwrap();
    assert!(
        !disabled_content.contains("**Package-manager caches:**"),
        "a disabled sandbox has nothing to carve an exception out of"
    );
}

#[test]
fn sandbox_section_says_whether_unix_sockets_are_allowed() {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");
    fs::create_dir_all(&work_dir).unwrap();
    let session = create_test_session();
    let worktree = create_test_worktree();
    let signal_for = |allow_all_unix_sockets: bool| {
        let mut stage = create_test_stage();
        stage.sandbox.network = Some(crate::plan::schema::NetworkConfig {
            allow_all_unix_sockets,
            ..Default::default()
        });
        let (path, _) =
            generate_signal_with_metrics(&session, &stage, &worktree, &[], None, None, &work_dir)
                .unwrap();
        fs::read_to_string(path).unwrap()
    };

    let denied = signal_for(false);
    assert!(
        denied.contains("**Unix sockets:** none can be created"),
        "the default sandbox must say a Unix socket cannot be created"
    );
    let allowed = signal_for(true);
    assert!(
        allowed.contains("**Unix sockets:** this stage may create Unix sockets"),
        "a stage granted every Unix socket must be told it may create them"
    );
}

#[test]
fn commit_command_doctrine_is_on_every_surface() {
    let mut surfaces: Vec<(&str, String)> = stable_prefix_generators()
        .into_iter()
        .map(|(name, generator)| (name, generator()))
        .collect();
    surfaces.push(("CLAUDE.md.template", CLAUDE_MD_TEMPLATE.to_string()));
    surfaces.push(("loom-orchestration skill", ORCHESTRATION_SKILL.to_string()));

    for (name, text) in &surfaces {
        for needle in ["loom stage commit", "--wait 90"] {
            assert!(text.contains(needle), "{name} must carry `{needle}`");
        }
    }
}

#[test]
fn knowledge_prefix_carries_the_doctrine_without_specific_files() {
    let prefix = generate_knowledge_stable_prefix();
    assert!(
        prefix.contains("git add doc/loom/knowledge/"),
        "the knowledge prefix stages the knowledge directory"
    );
    assert!(
        !prefix.contains("git add <specific-files>"),
        "the knowledge prefix must not carry the generic placeholder"
    );
}

#[test]
fn retired_session_commit_wording_is_gone() {
    let retired = [
        concat!("Then stage your ", "files, commit"),
        concat!("git add <specific-files> &&", " git commit -m"),
        concat!("git add doc/loom/knowledge/ &&", " git commit"),
    ];
    let mut surfaces: Vec<(&str, String)> = stable_prefix_generators()
        .into_iter()
        .map(|(name, generator)| (name, generator()))
        .collect();
    surfaces.push(("CLAUDE.md.template", CLAUDE_MD_TEMPLATE.to_string()));
    surfaces.push(("loom-orchestration skill", ORCHESTRATION_SKILL.to_string()));

    for (name, text) in &surfaces {
        for phrase in retired {
            assert!(
                !text.contains(phrase),
                "{name} must not carry the retired commit wording `{phrase}`"
            );
        }
    }
}

#[test]
fn merge_signal_merges_without_committing() {
    let session = create_test_session();
    let stage = create_test_stage();

    let content = format_merge_signal_content(&session, &stage, "loom/stage-1", "main", &[], "");
    assert!(
        content.contains("git merge --no-commit --no-ff main"),
        "the resolver merges without committing: {content}"
    );
    assert!(
        content.contains("loom stage commit"),
        "the resolver commits through loom stage commit: {content}"
    );
}
