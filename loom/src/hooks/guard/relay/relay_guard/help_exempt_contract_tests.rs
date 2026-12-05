//! Frozen contract: a help call and a `--static` check relay nothing, so the relay guard allows
//! them piped or redirected; a call that relays keeps its relay line whatever follows a flag.

use serde_json::{json, Value};

use super::check;
use crate::hooks::guard::context::Context;
use crate::hooks::guard::verdict::Verdict;

fn payload(tool: &str, command: &str) -> Value {
    json!({"tool_name": tool, "tool_input": {"command": command}})
}

fn evaluate(command: &str) -> Verdict {
    check(&Context::for_test(&[], payload("Bash", command))).unwrap()
}

#[track_caller]
fn assert_allowed(command: &str) {
    let verdict = evaluate(command);
    assert!(
        matches!(verdict, Verdict::Allow),
        "{command}: expected Allow, got {verdict:?}"
    );
}

#[track_caller]
fn assert_relay_blocked(command: &str) {
    let verdict = evaluate(command);
    let Verdict::Block(block) = verdict else {
        panic!("{command}: expected a relay-stdout block, got {verdict:?}");
    };
    assert_eq!(block.rule, "relay-stdout", "{command}");
}

#[test]
fn a_piped_help_call_is_allowed() {
    for command in [
        "loom check --help 2>&1 | head -30",
        "loom check -h 2>&1 | head",
        "loom stage commit --help | head -3",
        "loom stage commit s1 --help > out",
    ] {
        assert_allowed(command);
    }
}

#[test]
fn a_flag_before_help_keeps_the_call_relaying() {
    assert_relay_blocked("loom stage commit s1 -m -h > log");
    assert_relay_blocked("loom stage commit s1 -m x --help > log");
    assert_allowed("loom stage commit s1 --help > log");
}

#[test]
fn a_piped_static_check_is_allowed() {
    for command in [
        "loom check s1 --static 2>&1 | head -30",
        "loom check s1 --static > log",
        "loom check s1 --static | rg gap",
    ] {
        assert_allowed(command);
    }
    assert_relay_blocked("loom check s1 --criterion 1 > log");
    assert_relay_blocked("loom check s1 > log");
}
