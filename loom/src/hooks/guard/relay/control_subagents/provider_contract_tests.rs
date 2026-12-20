//! Contract of the relay guard's command grammar for the agy provider: it pins
//! an agy start with mixed `--after` selectors and an agy message, and refuses
//! an unknown provider.

use super::grammar::pin;

const TRUSTED: &str = "/opt/loom/bin/loom";
const AGY_START: &str = "loom subagents start --provider agy --unit-id p1 --brief /w/b.md --model gemini-helium --effort high --after codex:a --after agy:b";
const AGY_MESSAGE: &str = "loom subagents message --worker agy:p1 --invocation inv-0123456789abcdef0123456789abcdef --delivery steer --message-id m-1 --text hi";

#[test]
fn guard_pins_agy_start_and_selectors() {
    for command in [AGY_START, AGY_MESSAGE] {
        let pinned = pin(command, TRUSTED).unwrap_or_else(|error| panic!("{command}: {error}"));
        assert!(pinned.starts_with(TRUSTED), "{command} pinned as {pinned}");
    }
    let unknown = AGY_START.replace("--provider agy", "--provider gemini");
    let error = pin(&unknown, TRUSTED).expect_err("an unknown provider must be refused");
    assert!(error.contains("--provider"), "{error}");
}
