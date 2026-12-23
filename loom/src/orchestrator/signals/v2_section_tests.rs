//! Tests for the plan-version-2 signal section: `v2_section.rs` and its
//! review blocks in `v2_section_review.rs`.

use super::*;
use crate::fs::memory::{
    append_entry, append_to_spool, MemoryEntry, MemoryEntryType, Receipt, ReceiptOutcome,
};
use crate::verify::contracts::test_support::{contract, write_test_freeze};
use serial_test::serial;
use std::path::PathBuf;

/// DESIGN D16 BLOCK-E, copied from the design so the renderer is pinned to it.
const BLOCK_E: &str = "**Review order (plan v2):** review comes first and the gate after it. One fix worker handles all findings of a round, then one re-review on the follow-up model, until the review is clean. Then read `loom check <stage-id>` (the daemon also starts the gate itself when workers return), run `loom check <stage-id> --static`, commit and complete. A failed criterion goes to a fix worker and back through re-review before the gate is read again. `loom stage complete` verifies every criterion from the recorded results. After the final round, code edits including formatting need re-review. Two kinds of file need none: an intact frozen file while the latest unscoped round is on the current merge base, and prose markdown outside skills/, agents/, commands/, loom-hooks/, .claude/, .codex/, tests/, fixtures/ and guidance/ whose name does not start with CLAUDE or AGENTS. Every other edit, comments and blank lines included, needs re-review. Commits do not change it.";

/// The review order names everything the gate's `is_prose` protects, so it
/// never tells a session that editing one of them needs no re-review.
#[test]
fn block_e_names_every_protected_markdown_location() {
    for protected in [
        "skills/",
        "agents/",
        "commands/",
        "loom-hooks/",
        ".claude/",
        ".codex/",
        "tests/",
        "fixtures/",
        "guidance/",
        "CLAUDE",
        "AGENTS",
    ] {
        assert!(BLOCK_E.contains(protected), "BLOCK-E omits {protected}");
    }
}

fn v2_stage() -> Stage {
    Stage {
        id: "s1".to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        contracts: vec![contract()],
        harness: vec!["tests/fixtures/**".to_string()],
        ..Stage::default()
    }
}

fn v2_stage_of(stage_type: StageType) -> Stage {
    Stage {
        stage_type,
        ..v2_stage()
    }
}

fn render(stage: &Stage, work_dir: &Path) -> String {
    let mut content = String::new();
    append_v2_section(&mut content, stage, work_dir);
    content
}

#[test]
#[serial]
fn the_sole_standard_stage_renders_review_dimensions() {
    use super::super::generate::append_stage_feedback;
    use crate::fs::stage_store::create_stage;
    use crate::plan::schema::CodeReviewConfig;

    let mut stage = v2_stage();
    stage.code_review = Some(CodeReviewConfig {
        dimensions: vec!["correctness".into()],
        require_all: true,
    });
    let renders_dimensions = |stage: &Stage, work_dir: &Path| {
        let mut content = String::new();
        append_stage_feedback(&mut content, stage, work_dir);
        content.contains("## Review Dimensions")
    };

    let temp = tempfile::tempdir().unwrap();
    create_stage(&stage, temp.path()).unwrap();
    assert!(renders_dimensions(&stage, temp.path()));
    let second = Stage {
        id: "s2".into(),
        ..v2_stage()
    };
    create_stage(&second, temp.path()).unwrap();
    assert!(!renders_dimensions(&stage, temp.path()));

    let with_verify = tempfile::tempdir().unwrap();
    let verify = Stage {
        id: "verify".into(),
        stage_type: StageType::IntegrationVerify,
        code_review: stage.code_review.clone(),
        ..v2_stage()
    };
    create_stage(&stage, with_verify.path()).unwrap();
    create_stage(&verify, with_verify.path()).unwrap();
    assert!(!renders_dimensions(&stage, with_verify.path()));
    assert!(renders_dimensions(&verify, with_verify.path()));
}

/// Record a pending `suggestion` entry in `stage_id`'s journal; returns its id.
fn record_suggestion(work_dir: &Path, stage_id: &str, text: &str) -> String {
    let entry = MemoryEntry::new(MemoryEntryType::Suggestion, text.to_string());
    append_entry(work_dir, stage_id, &entry).unwrap();
    entry.id
}

/// Write `reviews/<stage_id>/carried.json` in the DESIGN D12 shape, with one
/// finding whose claim spans two lines.
fn write_carried(work_dir: &Path, stage_id: &str) {
    let dir = work_dir.join("reviews").join(stage_id);
    std::fs::create_dir_all(&dir).unwrap();
    let carried = serde_json::json!({
        "version": 1,
        "carried": [{
            "id": "origin/F-1-2",
            "origin_stage": "origin",
            "finding": {
                "severity": "major", "file": "src/a.rs", "line": 42,
                "claim": "the cache\nnever expires", "scenario": "a stale entry is served",
                "rule": null
            },
            "dispute": 3
        }]
    });
    std::fs::write(dir.join("carried.json"), carried.to_string()).unwrap();
}

#[test]
fn frozen_contracts_block_names_contracts_and_commands() {
    let temp = tempfile::tempdir().unwrap();
    write_test_freeze(temp.path(), "s1", "session-1");
    let content = render(&v2_stage(), temp.path());

    assert!(content.contains("## Frozen Contracts"));
    assert!(content.contains("| `rejects-x` | `tests/x_contract.rs` | `tests::rejects_x` |"));
    assert!(content.contains("`tests/fixtures/**`"));
    assert!(content.contains("Never edit a frozen file"));
    assert!(content.contains("loom stage contracts show s1"));
    assert!(content.contains("loom stage contracts restore s1"));
    assert!(content.contains(
        "loom stage dispute-contract s1 --contract <contract-id> [--contract <contract-id> ...] \
         --reason"
    ));
    assert!(content.contains("One filing names every contract with the same cause."));
    assert!(content.contains("A filing is refused while a frozen file in the worktree is edited"));
}

/// The exact instruction, not just the flag: a signal that names `--replacement`
/// but sends the agent to edit the frozen file in place would pass a bare grep.
/// A replacement is the only way a frozen file changes.
#[test]
fn frozen_contracts_block_teaches_the_replacement_dispute() {
    let temp = tempfile::tempdir().unwrap();
    write_test_freeze(temp.path(), "s1", "session-1");
    let content = render(&v2_stage(), temp.path());

    assert!(content.contains(
        "- Every change to a frozen file travels as a replacement. Copy the frozen file to \
         `$LOOM_SCRATCH_DIR`, edit the copy there, run the stage's formatter check on it, trial \
         it with `loom check s1 --contracts --replacement <frozen-file>=<path>` (one \
         `--replacement` for each file), and when the trial passes file ONE `loom stage \
         dispute-contract s1 --replacement <frozen-file>=<path> --reason \"...\"` with the \
         same `--replacement` values; loom names the contracts of each replaced file. On accept \
         the daemon writes it into the worktree, uncommitted: stage it with `git add` and commit \
         it. It is then an intact frozen file, \
         not due for review while the latest unscoped review round is on the current merge base."
    ));
    // One sequence: no bullet files a replacement before its trial.
    assert!(!content.contains("formatter check on it, and file"));
    assert_eq!(content.matches("travels as a replacement").count(), 1);
}

/// The agent runs the contracts early and disputes an environment red with a
/// trial-checked replacement, filed as one dispute.
#[test]
fn frozen_contracts_block_teaches_the_early_check_and_the_trial() {
    let temp = tempfile::tempdir().unwrap();
    write_test_freeze(temp.path(), "s1", "session-1");
    let content = render(&v2_stage(), temp.path());

    assert!(content
        .contains("- The gate runs the contracts. `loom check s1 --contracts` runs them alone."));
    assert!(content.contains(
        "A contract that fails there for a reason no implementation can change is disputed at \
         once with a replacement that checks the same scenario in a form that runs under \
         confinement, trialled and filed as above."
    ));
}

#[test]
fn unfrozen_stage_renders_no_frozen_contracts_block() {
    let temp = tempfile::tempdir().unwrap();
    let content = render(&v2_stage(), temp.path());

    assert!(
        !content.contains("## Frozen Contracts"),
        "nothing is frozen yet"
    );
    assert!(content.contains("## Review Gate"));
}

#[test]
fn an_unfrozen_stage_is_told_its_writer_works_beside_it() {
    let temp = tempfile::tempdir().unwrap();
    let mut stage = v2_stage();
    stage.contracts.push(crate::plan::schema::ContractSpec {
        id: "rejects-y".into(),
        file: "tests/y_contract.rs".into(),
        scenario: "y arrives".into(),
        ..contract()
    });

    let unfrozen = render(&stage, temp.path());
    assert!(unfrozen.lines().any(|line| line == "## Contracts"));
    for needle in [
        "| `rejects-x` | `tests/x_contract.rs` | x arrives |",
        "| `rejects-y` | `tests/y_contract.rs` | y arrives |",
        "works beside you",
        "Harness globs: `tests/fixtures/**`",
        "loom stage contracts show s1",
    ] {
        assert!(unfrozen.contains(needle), "missing {needle}: {unfrozen}");
    }
    assert!(!unfrozen.lines().any(|line| line == "## Frozen Contracts"));

    write_test_freeze(temp.path(), "s1", "session-1");
    let frozen = render(&stage, temp.path());
    assert!(frozen.lines().any(|line| line == "## Frozen Contracts"));
    assert!(!frozen.lines().any(|line| line == "## Contracts"));

    let v1 = Stage {
        plan_version: 1,
        ..stage.clone()
    };
    stage.contracts.clear();
    for ineligible in [&v1, &stage] {
        let content = render(ineligible, temp.path());
        assert!(!content
            .lines()
            .any(|line| matches!(line, "## Contracts" | "## Frozen Contracts")));
    }
}

#[test]
fn review_section_names_loosening_only() {
    let temp = tempfile::tempdir().unwrap();
    let content = render(&v2_stage(), temp.path());
    let (_, review) = content.split_once("## Review Gate\n").unwrap();

    assert!(review.contains("a ratchet file loosened"));
    assert!(review.contains("lowering or removing a ratchet entry raises nothing"));
    assert!(!review.contains("ratchet file changed"));
}

#[test]
fn review_section_limits_the_ratchet_allowance_to_key_integer_ledgers() {
    let temp = tempfile::tempdir().unwrap();
    let content = render(&v2_stage(), temp.path());
    let (_, review) = content.split_once("## Review Gate\n").unwrap();

    assert!(review.contains("raises nothing in a `<key> <integer>` ledger"));
    assert!(review.contains("any change to a ratchet file in another format raises an event"));
}

#[test]
fn v1_stage_renders_no_v2_block() {
    let temp = tempfile::tempdir().unwrap();
    write_test_freeze(temp.path(), "s1", "session-1");
    write_carried(temp.path(), "s1");
    record_suggestion(temp.path(), "s0", "src/a.rs:1 name the constant");

    for stage_type in [
        StageType::Standard,
        StageType::IntegrationVerify,
        StageType::KnowledgeDistill,
    ] {
        let v1 = Stage {
            plan_version: 1,
            ..v2_stage_of(stage_type)
        };
        assert!(
            render(&v1, temp.path()).is_empty(),
            "a v1 {stage_type:?} stage never gets a v2 block"
        );
    }
}

#[test]
fn review_gate_block_carries_block_e_verbatim() {
    let temp = tempfile::tempdir().unwrap();
    for stage_type in [StageType::Standard, StageType::IntegrationVerify] {
        let content = render(&v2_stage_of(stage_type), temp.path());

        assert!(content.contains("## Review Gate"), "{stage_type:?}");
        assert!(content.contains(BLOCK_E), "{stage_type:?} lacks BLOCK-E");
        assert!(
            content.contains("A `minor` finding is recorded as a `[minor]` suggestion"),
            "{stage_type:?}"
        );
        assert!(content.contains("no finding is open"), "{stage_type:?}");
        assert!(content.contains("`loom-code-reviewer`"));
        assert!(content.contains("`models.code_reviewer_followup_model` (sonnet by default)"));
        assert!(content.contains("ONE fix worker before ONE re-review on the follow-up model"));
        assert!(content.contains("`loom stage review status s1`"));
        assert!(
            content.contains("`loom stage dispute-findings s1 --finding <id> ... --reason ...`")
        );
        assert!(content.contains("File every dispute from one review round in one command"));
        assert!(content.contains("`loom stage verdict s1 --wait 540`"));
        assert!(content.contains("`scope:`"));
        assert!(content.contains("when the last writing worker returns"));
        assert!(!content.contains("each filing ends this session by design"));
        assert!(content.contains("`loom stage dispute-integrity s1 --event <id> ... --reason ...`"));
        assert!(
            !content.contains("### Carried Findings"),
            "nothing is carried"
        );
    }
    let distill = render(&v2_stage_of(StageType::KnowledgeDistill), temp.path());
    assert!(!distill.contains("## Review Gate"));
    assert!(!distill.contains("loom-reviewer-brief"));
}

#[test]
fn review_gate_names_the_reviewer_brief_section() {
    let temp = tempfile::tempdir().unwrap();
    for stage_type in [StageType::Standard, StageType::IntegrationVerify] {
        let content = render(&v2_stage_of(stage_type), temp.path());
        assert!(
            content.contains(
                "SubagentStart hook gives every reviewer a `loom-reviewer-brief` section"
            ),
            "{stage_type:?} lacks the reviewer-brief bullet"
        );
        assert!(content.contains("Do not paste them."), "{stage_type:?}");
    }
}

#[test]
fn review_gate_lists_carried_findings_with_ids() {
    let temp = tempfile::tempdir().unwrap();
    write_carried(temp.path(), "s1");
    let content = render(&v2_stage(), temp.path());

    assert!(content.contains("### Carried Findings"));
    assert!(content.contains("- `origin/F-1-2` (major) `src/a.rs:42`: the cache never expires\n"));
}

#[test]
fn iv_stage_lists_pending_suggestion_by_id() {
    let temp = tempfile::tempdir().unwrap();
    let pending = record_suggestion(temp.path(), "s0", "src/a.rs:10 use a BTreeMap");
    let settled = record_suggestion(temp.path(), "s0", "src/b.rs:3 rename the helper");
    let receipt = MemoryEntry::receipt(
        Receipt {
            event_id: settled.clone(),
            outcome: ReceiptOutcome::Discarded,
            target: None,
        },
        "not worth it".to_string(),
    );
    append_entry(temp.path(), "s2", &receipt).unwrap();

    let content = render(&v2_stage_of(StageType::IntegrationVerify), temp.path());

    assert!(content.contains("## Reviewer Suggestions"));
    assert!(content.contains(&format!("- `{pending}` (s0): src/a.rs:10 use a BTreeMap\n")));
    assert!(
        !content.contains(&settled),
        "a receipt in any journal settles a suggestion"
    );
    assert!(content
        .contains("`loom memory resolve <id> --outcome implemented --reason <what changed>`"));
}

/// Restores the process cwd on drop, even if the test panics:
/// `set_current_dir` is process-global.
struct CwdGuard(PathBuf);

impl Drop for CwdGuard {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.0).unwrap();
    }
}

/// The IV block reads the journals only. The cwd sits in stage `s0`'s
/// worktree and `s0` has a journal, so a reader that also takes the current
/// worktree's undrained spool (as `loom memory pending` does) would list the
/// spooled suggestion here.
#[test]
#[serial]
fn iv_signal_ignores_suggestions_still_in_the_spool() {
    let temp = tempfile::tempdir().unwrap();
    let worktree_root = temp.path().join(".worktrees").join("s0");
    std::fs::create_dir_all(&worktree_root).unwrap();
    let _cwd = CwdGuard(std::env::current_dir().unwrap());
    std::env::set_current_dir(&worktree_root).unwrap();

    let spooled = MemoryEntry::new(
        MemoryEntryType::Suggestion,
        "src/a.rs:1 spooled".to_string(),
    );
    append_to_spool(&worktree_root, &spooled).unwrap();
    let journaled = record_suggestion(temp.path(), "s0", "src/b.rs:2 journaled");

    let content = render(&v2_stage_of(StageType::IntegrationVerify), temp.path());

    assert!(content.contains(&format!("- `{journaled}` (s0): src/b.rs:2 journaled\n")));
    assert!(
        !content.contains(&spooled.id),
        "a suggestion still in the spool is in no journal yet"
    );
}

#[test]
fn suggestion_blocks_render_only_for_their_stage_types() {
    let temp = tempfile::tempdir().unwrap();
    let iv = render(&v2_stage_of(StageType::IntegrationVerify), temp.path());
    assert!(
        !iv.contains("## Reviewer Suggestions"),
        "nothing is pending"
    );

    record_suggestion(temp.path(), "s0", "src/a.rs:10 use a BTreeMap");
    let standard = render(&v2_stage(), temp.path());
    assert!(!standard.contains("## Reviewer Suggestions"));
    assert!(!standard.contains("## Unimplemented Suggestions"));

    let distill = render(&v2_stage_of(StageType::KnowledgeDistill), temp.path());
    assert!(distill.contains("## Unimplemented Suggestions"));
    assert!(distill.contains("`loom memory pending --group`"));
    assert!(!distill.contains("## Reviewer Suggestions"));
}
