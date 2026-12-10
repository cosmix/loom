//! Contract: a pressure session's marker allow rule is the command its completion instruction
//! tells it to run, and Bash calls still never reach the deny-only planning guard.

use super::tests_kinds::Fixture;
use super::tests_kinds_fixture::kinds;
use crate::pressure::instruction::marker_command;
use crate::pressure::{completion_instruction, MarkerHome};

#[test]
fn the_marker_rule_is_the_instructed_command() {
    let f = Fixture::new();
    let settings = f.build(&kinds()[2], &[]).unwrap();
    let marker = f.session.marker();

    let allow = settings
        .pointer("/permissions/allow")
        .and_then(|value| value.as_array())
        .unwrap();
    let touches: Vec<&str> = allow
        .iter()
        .filter_map(|rule| rule.as_str())
        .filter(|rule| rule.starts_with("Bash(touch "))
        .collect();
    assert_eq!(touches.len(), 1, "{allow:?}");
    let command = touches[0]
        .strip_prefix("Bash(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap();
    assert_eq!(command, marker_command(&marker));
    assert!(completion_instruction(&marker, MarkerHome::PlanSession).contains(command));

    let pre_tool_use = settings
        .pointer("/hooks/PreToolUse")
        .and_then(|value| value.as_array())
        .unwrap();
    assert_eq!(pre_tool_use.len(), 1, "{pre_tool_use:?}");
    let matcher = pre_tool_use[0]["matcher"].as_str().unwrap_or_default();
    assert!(!matcher.contains("Bash"), "{matcher}");
}
