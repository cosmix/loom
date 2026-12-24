//! Contract: a held sign-in value is never printed, and an unattended session
//! gets the API key under a name that raises no question.

use super::sign_in::SignInEnv;
use std::ffi::OsString;

const INVENTED_KEY: &str = "invented-key-for-the-debug-contract";
const INVENTED_TOKEN: &str = "invented-token-for-the-debug-contract";

#[test]
fn held_key_is_never_printed() {
    let source = [
        ("ANTHROPIC_API_KEY", INVENTED_KEY),
        ("CLAUDE_CODE_OAUTH_TOKEN", INVENTED_TOKEN),
    ]
    .map(|(name, value)| (OsString::from(name), OsString::from(value)));
    let held = SignInEnv::from_source(source);

    for rendered in [format!("{held:?}"), format!("{held:#?}")] {
        for value in [INVENTED_KEY, INVENTED_TOKEN] {
            assert!(!rendered.contains(value), "Debug prints a held value");
        }
        for name in ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"] {
            assert!(rendered.contains(name), "Debug must name {name}");
        }
    }

    let mut pairs = held.session_pairs();
    pairs.sort();
    assert_eq!(
        pairs,
        vec![
            ("CLAUDE_CODE_OAUTH_TOKEN", OsString::from(INVENTED_TOKEN)),
            ("LOOM_CLAUDE_API_KEY", OsString::from(INVENTED_KEY)),
        ],
        "a session gets the key as LOOM_CLAUDE_API_KEY only, and the token unchanged"
    );
}
