use serde_json::{json, Value};

use super::*;

fn payload(command: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": command}})
}

fn evaluate(command: &str) -> Verdict {
    check(&Context::for_test(&[], payload(command))).unwrap()
}

#[track_caller]
fn assert_relays(command: &str) {
    let Verdict::Block(block) = evaluate(command) else {
        panic!("{command}: expected a relay-stdout block");
    };
    assert_eq!(block.rule, "relay-stdout", "{command}");
}

#[test]
fn help_calls_are_allowed() {
    for command in [
        "loom check --help 2>&1 | head -30",
        "loom check -h",
        "loom stage commit --help | head -3",
        "loom stage block --help > out",
        "loom memory note --help | rg x",
        "loom subagents start --help | head",
        "loom stage commit s1 --help | head",
    ] {
        assert_eq!(evaluate(command), Verdict::Allow, "{command}");
    }
}

#[test]
fn a_flag_before_help_keeps_the_call_relaying() {
    for command in [
        "loom stage commit s1 -m -h > log",
        "loom stage commit s1 -m x --help > log",
        "loom check s1 --criterion 1 -h | head",
    ] {
        assert_relays(command);
    }
}

/// The shell can turn any of these into `--` or an option, so the `-h` after it may be a value.
#[test]
fn a_word_that_expands_before_help_keeps_the_call_relaying() {
    for command in [
        "D=--; loom stage block s1 $D -h | head -3",
        "loom stage block s1 ${D:---} -h | head -3",
        "loom stage block s1 $(printf -- --) -h | head -3",
        "loom stage block s1 `printf -- --` -h | head -3",
        "loom stage block s1 \"$D\" -h | head -3",
        "loom stage block s1 $'\\x2d\\x2d' -h | head -3",
        "loom stage block s1 * -h | head -3",
        "loom stage block s1 ?? -h | head -3",
        "loom stage block s1 [-]- -h | head -3",
        "loom stage block s1 {--,x} -h | head -3",
        "loom stage block s1 ~ -h | head -3",
    ] {
        assert_relays(command);
    }
}

#[test]
fn an_expansion_after_help_does_not_matter() {
    let command = "loom stage block --help $D | head -3";
    assert_eq!(evaluate(command), Verdict::Allow, "{command}");
}

#[test]
fn a_call_without_help_still_relays() {
    for command in ["loom check s1 > log", "loom stage commit s1 | head -3"] {
        assert_relays(command);
    }
}

#[test]
fn static_checks_are_allowed() {
    for command in [
        "loom check s1 --static 2>&1 | head -30",
        "loom check s1 --static > log",
        "loom check s1 --static | rg gap",
        "loom check s1 --static",
    ] {
        assert_eq!(evaluate(command), Verdict::Allow, "{command}");
    }
}

#[test]
fn a_check_without_static_still_relays() {
    for command in [
        "loom check s1 --criterion 1 > log",
        "loom check s1 2>&1 | head -30",
    ] {
        assert_relays(command);
    }
}

#[test]
fn static_exempts_only_check() {
    assert_relays("loom stage commit s1 -m x --static > log");
}
