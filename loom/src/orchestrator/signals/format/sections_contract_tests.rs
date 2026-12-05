//! Contract: splitting `sections` into a directory module keeps the bytes of
//! the semi-stable, dynamic and recitation sections. Each section is compared
//! by length and SHA-256 to values recorded from the tree before the split.

use sha2::{Digest, Sha256};

use super::sections::semi_stable::STAGE_MEMORY_TABLE;
use super::sections::{
    format_dynamic_section, format_recitation_section, format_semi_stable_section,
};
use crate::handoff::git_handoff::{CommitInfo, GitHistory};
use crate::handoff::schema::{CommitRef, CompletedTask, FileRef, HandoffV2, KeyDecision};
use crate::models::stage::{Implementer, Implementers, Stage, StageType};
use crate::models::worktree::Worktree;
use crate::orchestrator::signals::tests::{
    create_test_session, create_test_stage, create_test_worktree,
};
use crate::orchestrator::signals::types::{DependencyStatus, EmbeddedContext, SandboxSummary};
use crate::skills::SkillMatch;

/// (label, byte length, SHA-256) of each section, recorded before the split.
const RECORDED: &[(&str, usize, &str)] = &[
    (
        "standard semi-stable",
        4774,
        "64bc545d0c3f63f60cedcca9a6846eb3e57f881072d4ce341fe451a2de0bc29a",
    ),
    (
        "standard dynamic",
        3206,
        "6dc9b693a34d366355be9b84f2f5faf6f33201494c1bf8f02d0e25aaa43173a4",
    ),
    (
        "standard recitation",
        1459,
        "dcc5f6453e984b6d9b3c695cc6933b7c2bcf2fd856a32192d1072d0e26abc8e9",
    ),
    (
        "distill semi-stable",
        5393,
        "cf5d429cd09b9fad41e10cf4a4ccb0bc1a4ec58d98e61fa8beb131c6dea7b0b0",
    ),
    (
        "distill dynamic",
        2371,
        "c976b881099d95c13069c24372d5fa0b0791eb47e38f6e9ba93ba2407edf0d26",
    ),
    (
        "distill recitation",
        1459,
        "dcc5f6453e984b6d9b3c695cc6933b7c2bcf2fd856a32192d1072d0e26abc8e9",
    ),
    (
        "knowledge semi-stable",
        2153,
        "56eb66c7546dce4fc5108f1806244d6ec0641477f2dd89f08f669c22837c906c",
    ),
    (
        "knowledge dynamic",
        2675,
        "424d6c2fd68cedd48dfa25bcc7f6b5c644833cc2f7bb9dae4cbd0167664abcb7",
    ),
    (
        "knowledge recitation",
        2710,
        "319283a32a4eeca653896bbeca375926c6c91b8343c2fc587f84a4957fc2ff3a",
    ),
];

fn shared_context() -> EmbeddedContext {
    EmbeddedContext {
        plan_overview: Some("Plan overview </plan-overview> with a closer".to_string()),
        cross_stage_summary: Some("## Cross-Stage Changes\n\n- stage-0 touched src/a.rs".into()),
        dependency_findings: Some("## Dependency Findings\n\n- stage-0: a finding".to_string()),
        model_budget: Some("## Model Budget\n\n- opus: 40% left".to_string()),
        memory_content: Some("- note: the parser keeps order\n".to_string()),
        context_tokens: Some(41_000),
        context_ceiling_tokens: Some(120_000),
        ..Default::default()
    }
}

fn standard_semi_context() -> EmbeddedContext {
    EmbeddedContext {
        implementers: Implementers::new(vec![Implementer::Codex, Implementer::Claude]),
        subagent_timeout_secs: Some(900),
        ultracode: true,
        sandbox_summary: Some(SandboxSummary {
            enabled: true,
            deny_read: vec!["~/.ssh/**".to_string()],
            deny_write: vec![".loom/work/stages/**".to_string()],
            allow_write: vec!["target/**".to_string(), "missing/**".to_string()],
            missing_allow_write: vec!["missing/**".to_string()],
            allowed_domains: vec!["crates.io".to_string()],
            unix_sockets_allowed: true,
            excluded_commands: vec!["loom".to_string()],
        }),
        skill_recommendations: vec![SkillMatch::new(
            "loom-rust".to_string(),
            "Idiomatic Rust".to_string(),
            4.0,
            vec!["cargo".to_string()],
        )],
        ..Default::default()
    }
}

fn structured_handoff() -> HandoffV2 {
    let mut handoff = HandoffV2::new("session-prev-9", "stage-1");
    handoff.context_tokens = 88_000;
    let mut task = CompletedTask::new("Split the parser");
    task.files = vec!["src/parser.rs".to_string()];
    handoff.completed_tasks = vec![task];
    handoff.key_decisions = vec![KeyDecision::new("keep a | b order", "callers | tests rely")];
    handoff.discovered_facts = vec!["the cache keys on bytes".to_string()];
    handoff.open_questions = vec!["does recovery reuse it?".to_string()];
    handoff.next_actions = vec!["move tests".to_string(), "run fmt".to_string()];
    handoff.branch = Some("loom/stage-1".to_string());
    handoff.commits = vec![CommitRef::new("abc1234", "refactor: split parser")];
    handoff.uncommitted_files = vec!["src/lib.rs".to_string()];
    handoff.files_read = vec![FileRef::with_lines("src/a.rs", 3, 9, "the entry point")];
    handoff.files_modified = vec!["src/b.rs".to_string()];
    handoff
}

fn git_history() -> GitHistory {
    GitHistory {
        branch: "loom/stage-1".to_string(),
        base_branch: "main".to_string(),
        commits: vec![CommitInfo {
            hash: "def5678".to_string(),
            message: "feat: first half".to_string(),
        }],
        uncommitted_changes: vec!["src/c.rs".to_string()],
    }
}

fn dependency() -> DependencyStatus {
    DependencyStatus {
        stage_id: "stage-0".to_string(),
        name: "Foundation".to_string(),
        status: "completed".to_string(),
        outputs: Vec::new(),
    }
}

fn standard_sections(worktree: &Worktree) -> Vec<(&'static str, String)> {
    let session = create_test_session();
    let mut stage = create_test_stage();
    stage.plan_id = Some("PLAN-sample".to_string());
    stage.working_dir = Some("loom".to_string());
    let semi = standard_semi_context();
    let dynamic = EmbeddedContext {
        parsed_handoff: Some(structured_handoff()),
        ..shared_context()
    };
    let deps = [dependency()];
    vec![
        (
            "standard semi-stable",
            format_semi_stable_section(&semi, StageType::Standard, &stage.id),
        ),
        (
            "standard dynamic",
            format_dynamic_section(&session, &stage, worktree, &deps, None, None, &dynamic),
        ),
        (
            "standard recitation",
            format_recitation_section(&stage, &dynamic),
        ),
    ]
}

fn distill_sections(worktree: &Worktree) -> Vec<(&'static str, String)> {
    let session = create_test_session();
    let stage: Stage = create_test_stage();
    let empty_tree = EmbeddedContext {
        knowledge_tree_empty: true,
        ..Default::default()
    };
    let content_branch = EmbeddedContext {
        handoff_content: Some("# Handoff\n\nprevious notes".to_string()),
        ..shared_context()
    };
    let distill = StageType::KnowledgeDistill;
    vec![
        (
            "distill semi-stable",
            format_semi_stable_section(&empty_tree, distill, &stage.id),
        ),
        (
            "distill dynamic",
            format_dynamic_section(&session, &stage, worktree, &[], None, None, &content_branch),
        ),
        (
            "distill recitation",
            format_recitation_section(&stage, &content_branch),
        ),
    ]
}

fn knowledge_sections(worktree: &Worktree) -> Vec<(&'static str, String)> {
    let session = create_test_session();
    let stage: Stage = create_test_stage();
    let file_branch = EmbeddedContext {
        memory_content: None,
        ..shared_context()
    };
    let history = git_history();
    vec![
        (
            "knowledge semi-stable",
            format_semi_stable_section(
                &EmbeddedContext::default(),
                StageType::Knowledge,
                &stage.id,
            ),
        ),
        (
            "knowledge dynamic",
            format_dynamic_section(
                &session,
                &stage,
                worktree,
                &[],
                Some("stage-1-handoff-001"),
                Some(&history),
                &file_branch,
            ),
        ),
        (
            "knowledge recitation",
            format_recitation_section(&stage, &file_branch),
        ),
    ]
}

fn check_stage_memory_table(table: &str, standard_semi_stable: &str) {
    assert!(table.starts_with("## Stage Memory\n\n"), "{table}");
    assert!(
        table
            .trim_end()
            .ends_with("anything else is invisible to loom."),
        "{table}"
    );
    assert!(
        standard_semi_stable.contains(table),
        "the table left the standard section"
    );
}

#[test]
fn signal_sections_keep_their_bytes() {
    let worktree = create_test_worktree();
    assert!(
        !worktree.path.exists(),
        "the fixture worktree path must not exist"
    );
    let mut sections = standard_sections(&worktree);
    sections.extend(distill_sections(&worktree));
    sections.extend(knowledge_sections(&worktree));
    check_stage_memory_table(STAGE_MEMORY_TABLE, &sections[0].1);
    let actual: Vec<(String, usize, String)> = sections
        .iter()
        .map(|(label, text)| {
            let digest = Sha256::digest(text.as_bytes());
            let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            (label.to_string(), text.len(), hex)
        })
        .collect();
    let recorded: Vec<(String, usize, String)> = RECORDED
        .iter()
        .map(|(label, len, hex)| (label.to_string(), *len, hex.to_string()))
        .collect();
    assert_eq!(
        actual, recorded,
        "section bytes changed; sections:\n{sections:#?}"
    );
}
