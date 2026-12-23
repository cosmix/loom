//! Contract of the relay guard's `loom subagents start` grammar for a fix request:
//! `--unit-id`, `--brief`, a bare `--mechanical` and up to eight repeatable
//! `--check` commands are pinned to the trusted binary; the removed flags
//! `--provider`, `--model`, `--effort` and `--after`, a ninth `--check`, and a
//! value after the bare `--mechanical` are refused.

use super::grammar::pin;

const TRUSTED: &str = "/opt/loom/bin/loom";
const FIX: &str =
    "loom subagents start --unit-id u1 --brief /w/b.md --mechanical --check 'make test'";
const START: &str = "loom subagents start --unit-id u1 --brief /w/b.md";
const CHECK: &str = " --check 'make test'";

#[track_caller]
fn expect_pinned(command: &str) {
    let expected = command.replacen("loom", TRUSTED, 1);
    match pin(command, TRUSTED) {
        Ok(pinned) => assert_eq!(pinned, expected, "{command} pinned wrong"),
        Err(error) => panic!("{command} refused: {error}"),
    }
}

#[track_caller]
fn expect_refused(command: &str, flag: &str) {
    match pin(command, TRUSTED) {
        Ok(pinned) => panic!("{command} must be refused, pinned as {pinned}"),
        Err(error) => assert!(
            error.contains(flag),
            "{command}: {error} does not name {flag}"
        ),
    }
}

#[test]
fn guard_pins_a_fix_request_and_refuses_native_flags() {
    let mechanical_last = format!("{START} --mechanical");
    let with_redirect = format!("{FIX} 2>&1");
    let eight_checks = format!("{START}{}", CHECK.repeat(8));
    for command in [
        FIX,
        START,
        mechanical_last.as_str(),
        with_redirect.as_str(),
        eight_checks.as_str(),
    ] {
        expect_pinned(command);
    }
    for (suffix, flag) in [
        (" --provider codex", "--provider"),
        (" --model x", "--model"),
        (" --effort high", "--effort"),
        (" --after codex:u0", "--after"),
    ] {
        expect_refused(&format!("{FIX}{suffix}"), flag);
    }
    let nine_checks = format!("{START}{}", CHECK.repeat(9));
    expect_refused(&nine_checks, "--check");
    let bare_with_value = format!("{START} --mechanical yes");
    assert!(
        pin(&bare_with_value, TRUSTED).is_err(),
        "{bare_with_value} must be refused"
    );
}
