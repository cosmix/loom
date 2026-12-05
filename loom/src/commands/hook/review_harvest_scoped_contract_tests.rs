//! Contracts (D5): a reviewer's `loom-review` block may name a `scope`, the
//! changed files it reviewed. Such a round is recorded when only files outside
//! the scope changed while the reviewer ran, refused while a scope file
//! differs from what the reviewer started on, and malformed when a scope path
//! leaves the worktree.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;

use crate::commands::hook::review_harvest::{harvest, Harvest, HarvestInput};
use crate::fs::stage_store::create_stage;
use crate::models::stage::Stage;
use crate::verify::contracts::test_support::{contract_worktree, CONTRACT_CONTENT, CONTRACT_FILE};
use crate::verify::review::store::load_rounds;

const STAGE: &str = "review-stage";
const PARENT: &str = "parent-session";
const AGENT: &str = "a1b2c3";

const REFUSAL: &str = "the worktree changed since this reviewer started";

/// `review_harvest_tests::REVIEW` with a `scope` naming `CONTRACT_FILE`.
const SCOPED_REVIEW: &str = "One finding.\n\n```loom-review\n\
    {\"findings\":[{\"severity\":\"major\",\"file\":\"a.rs\",\"line\":1,\
    \"claim\":\"a() lost its body\",\"scenario\":\"calling a() does nothing\",\"rule\":null}],\
    \"suggestions\":[{\"file\":\"a.rs\",\"line\":2,\"text\":\"name the\\nhelper\"}],\
    \"resolved\":[],\"unresolved\":[],\"scope\":[\"tests/x_contract.rs\"]}\n```\n";

/// As `SCOPED_REVIEW`, with a scope path that leaves the worktree.
const ESCAPING_REVIEW: &str = "One finding.\n\n```loom-review\n\
    {\"findings\":[{\"severity\":\"major\",\"file\":\"a.rs\",\"line\":1,\
    \"claim\":\"a() lost its body\",\"scenario\":\"calling a() does nothing\",\"rule\":null}],\
    \"suggestions\":[],\"resolved\":[],\"unresolved\":[],\"scope\":[\"../outside.rs\"]}\n```\n";

struct Fixture {
    _temp: TempDir,
    work_dir: PathBuf,
    worktree: PathBuf,
    input: HarvestInput,
}

/// A project on `main` whose stage worktree holds one untracked file
/// (`CONTRACT_FILE`), the stage record at `plan_version`, the reviewer's start
/// evidence, and a transcript whose final assistant message is `final_text`.
fn fixture(plan_version: u32, final_text: &str) -> Fixture {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let project = root.join("project");
    let worktree = contract_worktree(&project, STAGE);
    let work_dir = project.join(".loom").join("work");
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        plan_version,
        ..Stage::default()
    };
    create_stage(&stage, &work_dir).unwrap();
    let transcript = root
        .join("claude")
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{AGENT}.jsonl"));
    let input = HarvestInput {
        stage_id: STAGE.to_string(),
        session_id: PARENT.to_string(),
        agent_id: AGENT.to_string(),
        transcript_path: transcript,
    };
    crate::commands::hook::review_start::capture(&work_dir, &input.invocation()).unwrap();
    write_transcript(&input.transcript_path, final_text);
    Fixture {
        _temp: temp,
        work_dir,
        worktree,
        input,
    }
}

fn write_transcript(path: &Path, final_text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let assistant = |block: Value| json!({"type": "assistant", "message": {"content": [block]}});
    let rows = [
        json!({"type": "user", "message": {"content": "review the stage"}}),
        assistant(json!({"type": "text", "text": final_text})),
        assistant(json!({"type": "thinking", "thinking": "done"})),
    ];
    let body: String = rows.iter().map(|row| format!("{row}\n")).collect();
    fs::write(path, body).unwrap();
}

#[test]
fn a_scoped_round_is_recorded_when_another_file_changed() {
    let fx = fixture(2, SCOPED_REVIEW);
    fs::write(fx.worktree.join("changed.txt"), "written by a worker\n").unwrap();

    let outcome = harvest(&fx.work_dir, &fx.input)
        .unwrap_or_else(|error| panic!("the scoped round was refused: {error:#}"));

    assert!(
        matches!(
            outcome,
            Harvest::Recorded {
                round: 1,
                malformed: None,
                ..
            }
        ),
        "{outcome:?}"
    );
    let rounds = load_rounds(&fx.work_dir, STAGE).unwrap();
    assert_eq!(rounds.len(), 1);
    assert_eq!(rounds[0].scope, Some(vec![CONTRACT_FILE.to_string()]));
    assert!(rounds[0].files.contains_key(CONTRACT_FILE), "{rounds:?}");
    assert!(!rounds[0].files.contains_key("changed.txt"), "{rounds:?}");
}

#[test]
fn a_scoped_round_is_refused_when_a_scope_file_changed() {
    let fx = fixture(2, SCOPED_REVIEW);
    fs::write(fx.worktree.join("changed.txt"), "written by a worker\n").unwrap();
    fs::write(fx.worktree.join(CONTRACT_FILE), "fn superseded() {}\n").unwrap();

    let error = harvest(&fx.work_dir, &fx.input)
        .expect_err("a round over a changed scope file was recorded");
    let text = format!("{error:#}");
    assert!(text.contains(REFUSAL), "{text}");
    assert!(load_rounds(&fx.work_dir, STAGE).unwrap().is_empty());

    fs::write(fx.worktree.join(CONTRACT_FILE), CONTRACT_CONTENT).unwrap();
    let outcome = harvest(&fx.work_dir, &fx.input).unwrap_or_else(|error| {
        panic!("the round was refused after its scope was restored: {error:#}")
    });
    assert!(
        matches!(outcome, Harvest::Recorded { round: 1, .. }),
        "{outcome:?}"
    );
}

#[test]
fn a_scope_path_leaving_the_worktree_makes_the_round_malformed() {
    let fx = fixture(2, ESCAPING_REVIEW);

    let outcome = harvest(&fx.work_dir, &fx.input).unwrap();

    let Harvest::Recorded {
        malformed: Some(text),
        ..
    } = &outcome
    else {
        panic!("a scope leaving the worktree was not malformed: {outcome:?}");
    };
    assert!(text.contains("../outside.rs"), "{text}");
    let rounds = load_rounds(&fx.work_dir, STAGE).unwrap();
    assert_eq!(rounds.len(), 1);
    assert_eq!(rounds[0].scope, None);
}
