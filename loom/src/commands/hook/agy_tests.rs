use std::path::Path;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::{answer, claude_payload, joined, AgyHookEvent, MAX_TEXT_BYTES};
use crate::test_support::write_executable;

fn sent(cwd: &Path, invocation: u64) -> Value {
    json!({
        "cwd": cwd,
        "conversationId": "conv-1",
        "lastUserInput": "fix the failing test",
        "invocationNum": invocation,
    })
}

/// A script printing `text` as its additional context.
fn script(dir: &Path, name: &str, body: &str) {
    write_executable(
        &dir.join(name),
        &format!("#!/bin/sh\ncat >/dev/null\n{body}\n"),
    );
}

fn prints(text: &str) -> String {
    format!("printf '%s' '{{\"hookSpecificOutput\":{{\"additionalContext\":\"{text}\"}}}}'")
}

fn message(answer: &str) -> String {
    let answer: Value = serde_json::from_str(answer).unwrap();
    assert_eq!(answer.as_object().unwrap().len(), 1, "{answer}");
    answer["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_payload_takes_claudes_shape() {
    let cwd = TempDir::new().unwrap();
    let (start, dir) = claude_payload(AgyHookEvent::SessionStart, &sent(cwd.path(), 0)).unwrap();
    assert_eq!(start["source"], "startup");
    assert_eq!(start["session_id"], "conv-1");
    assert_eq!(dir, cwd.path());
    let (prompt, _) = claude_payload(AgyHookEvent::PreInvocation, &sent(cwd.path(), 0)).unwrap();
    assert_eq!(prompt["prompt"], "fix the failing test");
    assert_eq!(prompt["hook_event_name"], "UserPromptSubmit");
}

#[test]
fn only_the_first_call_of_a_turn_with_a_real_directory_is_answered() {
    let cwd = TempDir::new().unwrap();
    for payload in [
        sent(cwd.path(), 1),
        sent(Path::new("relative"), 0),
        sent(&cwd.path().join("missing"), 0),
        json!({"cwd": cwd.path(), "invocationNum": 0}),
        json!({"lastUserInput": "x", "invocationNum": 0}),
    ] {
        assert!(
            claude_payload(AgyHookEvent::PreInvocation, &payload).is_none(),
            "{payload}"
        );
    }
}

#[test]
fn both_prompt_scripts_answer_in_one_message() {
    let (hooks, cwd) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    script(hooks.path(), "skill-trigger.sh", &prints("skills"));
    script(hooks.path(), "user-prompt-context.sh", &prints("brief"));

    let out = answer(
        AgyHookEvent::PreInvocation,
        &sent(cwd.path(), 0),
        hooks.path(),
    )
    .unwrap();

    assert_eq!(message(&out), "brief\n\nskills");
}

/// Loom has already recorded the brief as delivered, so it is the skill text
/// that gives way when both do not fit.
#[test]
fn a_brief_near_the_cap_displaces_the_skill_text() {
    let (hooks, cwd) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let brief = "b".repeat(MAX_TEXT_BYTES - 2);
    script(hooks.path(), "skill-trigger.sh", &prints("skills"));
    script(hooks.path(), "user-prompt-context.sh", &prints(&brief));

    let out = answer(
        AgyHookEvent::PreInvocation,
        &sent(cwd.path(), 0),
        hooks.path(),
    )
    .unwrap();

    assert_eq!(message(&out), brief);
}

#[test]
fn a_failing_or_missing_script_is_silence() {
    let cwd = TempDir::new().unwrap();
    for body in ["exit 1", "echo not-json", "printf '{}'", "true"] {
        let hooks = TempDir::new().unwrap();
        script(hooks.path(), "knowledge-orient.sh", body);
        let out = answer(
            AgyHookEvent::SessionStart,
            &sent(cwd.path(), 0),
            hooks.path(),
        );
        assert_eq!(out, None, "{body}");
    }
    let empty = TempDir::new().unwrap();
    assert_eq!(
        answer(
            AgyHookEvent::SessionStart,
            &sent(cwd.path(), 0),
            empty.path()
        ),
        None
    );
}

#[test]
fn the_message_is_capped_without_cutting_a_piece() {
    let big = "a".repeat(MAX_TEXT_BYTES);
    assert_eq!(joined(vec![big.clone(), "b".into()]), Some(big));
    assert_eq!(
        joined(vec!["a".repeat(MAX_TEXT_BYTES + 1), "b".into()]),
        Some("b".into())
    );
    assert_eq!(joined(Vec::new()), None);
}
