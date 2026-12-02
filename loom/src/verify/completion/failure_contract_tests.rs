//! Contract: a completion failure is recognised by its type in the error
//! chain, never by searching the formatted message.

use super::CompletionFailure;
use anyhow::Context;

#[test]
fn completion_failure_is_found_by_type() {
    let failure = CompletionFailure::AcceptanceFailed {
        stage_id: "alpha".to_string(),
        failed: "cargo test".to_string(),
    };
    let typed = Err::<(), _>(anyhow::Error::from(failure))
        .context("running the completion checks")
        .context("stage completion failed")
        .unwrap_err();

    let expected = "Acceptance criteria failed for stage 'alpha': cargo test";
    assert_eq!(typed.root_cause().to_string(), expected);

    match CompletionFailure::find(&typed) {
        Some(CompletionFailure::AcceptanceFailed { stage_id, failed }) => {
            assert_eq!(stage_id, "alpha");
            assert_eq!(failed, "cargo test");
        }
        Some(other) => panic!("found the wrong variant: {other}"),
        None => panic!("a CompletionFailure under two context layers must be found"),
    }

    let quoting = anyhow::anyhow!(expected.to_string()).context("an unrelated failure");
    assert!(
        format!("{quoting:#}").contains(expected),
        "the unrelated error quotes the same text"
    );
    assert!(
        CompletionFailure::find(&quoting).is_none(),
        "an error that only quotes the phrase holds no CompletionFailure"
    );
}
