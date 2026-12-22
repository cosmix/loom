//! Contract `pressure-checklist-states-the-gate-policy`: item 4 of the
//! /pressure checklist states the gate policy the code enforces (scoped tests
//! in standard stages, the one full-suite run in integration-verify), and the
//! Claude command, the Codex and agy skills and the agy review prompt state it
//! in the same words.

use std::path::PathBuf;

const ITEM: &str = "4. VERIFICATION HONESTY";
const QUESTION: &str = "Does each standard stage";

/// The line of `relative` (from the repository root) that opens item 4.
fn item_four(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let mut lines = text.lines().filter(|line| line.starts_with(ITEM));
    let line = lines
        .next()
        .unwrap_or_else(|| panic!("{relative} has no line starting {ITEM:?}"));
    assert!(lines.next().is_none(), "{relative} has two item-4 lines");
    line.to_string()
}

/// The gate-policy question: from `QUESTION` to the end of the line.
fn policy_question<'a>(relative: &str, line: &'a str) -> &'a str {
    let start = line
        .find(QUESTION)
        .unwrap_or_else(|| panic!("{relative} item 4 does not ask {QUESTION:?}: {line}"));
    &line[start..]
}

#[test]
fn pressure_checklist_states_the_gate_policy() {
    let files = [
        "commands/pressure.md",
        "codex/skills/pressure/SKILL.md",
        "loom/src/pressure/agy_review.md",
        "agy/skills/loom-pressure/SKILL.md",
    ];
    let mut questions = Vec::new();
    for relative in files {
        let line = item_four(relative);
        for stale in ["FULL canonical gate", "rather than a scoped subset"] {
            assert!(
                !line.contains(stale),
                "{relative} item 4 still asks for {stale:?}: {line}"
            );
        }
        for required in ["integration-verify", "scoped tests"] {
            assert!(
                line.contains(required),
                "{relative} item 4 must mention {required:?}: {line}"
            );
        }
        questions.push(policy_question(relative, &line).to_string());
    }
    assert_eq!(
        questions[0], questions[1],
        "the Claude command and the Codex skill must state the same gate policy"
    );
    assert_eq!(
        questions[0], questions[2],
        "the Claude command and the agy review prompt must state the same gate policy"
    );
    assert_eq!(
        questions[0], questions[3],
        "the Claude command and the agy skill must state the same gate policy"
    );
}
