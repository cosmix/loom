//! Contract of the relay guard's command grammar for the agy provider: it pins
//! a start that names no provider and an agy message, and refuses a start that
//! names a provider.

use super::grammar::pin;

const TRUSTED: &str = "/opt/loom/bin/loom";
const AGY_START: &str = "loom subagents start --unit-id p1 --brief /w/b.md";
const AGY_MESSAGE: &str = "loom subagents message --worker agy:p1 --invocation inv-0123456789abcdef0123456789abcdef --delivery steer --message-id m-1 --text hi";

#[test]
fn guard_pins_agy_start_and_selectors() {
    for command in [AGY_START, AGY_MESSAGE] {
        let pinned = pin(command, TRUSTED).unwrap_or_else(|error| panic!("{command}: {error}"));
        assert!(pinned.starts_with(TRUSTED), "{command} pinned as {pinned}");
    }
    let provider = format!("{AGY_START} --provider agy");
    let error = pin(&provider, TRUSTED).expect_err("a start that names a provider must be refused");
    assert!(error.contains("unknown flag --provider"), "{error}");
}
