//! Contract: a review whose scope names a file the stage did not change keeps its
//! findings. The path is dropped from the scope and recorded, and the round stays
//! scoped even when no path is left.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;

use crate::commands::hook::review_harvest::{harvest, Harvest, HarvestInput};
use crate::fs::stage_store::create_stage;
use crate::models::stage::Stage;
use crate::verify::contracts::test_support::contract_worktree;
use crate::verify::review::store::{has_unscoped_round, load_rounds};

const STAGE: &str = "review-stage";
const PARENT: &str = "parent-session";
const AGENT: &str = "a1b2c3";

/// Committed at the base and untouched by the stage.
const UNCHANGED: &str = "README.md";
const CLAIM: &str = "a() lost its body";

/// One finding, and a scope naming only `UNCHANGED`.
fn review() -> String {
    let block = json!({
        "findings": [{"severity": "major", "file": "a.rs", "line": 1, "claim": CLAIM,
            "scenario": "calling a() does nothing", "rule": null}],
        "suggestions": [],
        "resolved": [],
        "unresolved": [],
        "scope": [UNCHANGED],
    });
    format!("One finding.\n\n```loom-review\n{block}\n```\n")
}

struct Fixture {
    _temp: TempDir,
    work_dir: PathBuf,
    input: HarvestInput,
}

/// A project on `main` whose stage worktree changed one file, the stage record,
/// the reviewer's start evidence, and a transcript whose final assistant message
/// is `final_text`.
fn fixture(final_text: &str) -> Fixture {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let project = root.join("project");
    contract_worktree(&project, STAGE);
    let work_dir = project.join(".loom").join("work");
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        plan_version: 2,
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
fn unchanged_scope_path_keeps_findings() {
    let fx = fixture(&review());

    let outcome = harvest(&fx.work_dir, &fx.input)
        .unwrap_or_else(|error| panic!("the review was refused: {error:#}"));

    assert!(
        matches!(
            outcome,
            Harvest::Recorded {
                round: 1,
                malformed: None,
                ..
            }
        ),
        "the review was not recorded as well-formed: {outcome:?}"
    );
    let rounds = load_rounds(&fx.work_dir, STAGE).unwrap();
    assert_eq!(rounds.len(), 1);
    let round = &rounds[0];
    let claims: Vec<&str> = round
        .findings
        .iter()
        .map(|recorded| recorded.finding.claim.as_str())
        .collect();
    assert_eq!(claims, [CLAIM]);
    assert_eq!(round.scope, Some(Vec::new()), "the round lost its scope");
    assert!(!has_unscoped_round(&fx.work_dir, STAGE).unwrap());
    let record = serde_json::to_value(round).unwrap();
    assert_eq!(record["dropped_scope"], json!([UNCHANGED]));
}
