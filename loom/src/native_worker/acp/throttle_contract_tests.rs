//! Contract: an agy `session/prompt` error that is a throttle is persisted as
//! `Throttled { will_retry: false }` before the teardown; other errors are not.

use super::test_support::*;
use super::*;

fn prompt_error(code: i64, message: &str) -> Input {
    Input::Frame(Incoming::Response {
        id: TASK_PROMPT,
        result: Err(RpcError {
            code,
            message: message.into(),
        }),
    })
}

#[test]
fn agy_throttled_prompt_error_marks_before_teardown() {
    let throttled = NativeEvent::Throttled { will_retry: false };
    let cases = [
        (
            -32000,
            "Resource has been exhausted: RESOURCE_EXHAUSTED",
            true,
            "session/prompt failed: Resource has been exhausted: RESOURCE_EXHAUSTED",
        ),
        (429, "boom", true, "session/prompt failed: boom"),
        (-32000, "boom", false, "session/prompt failed: boom"),
    ];
    for (code, message, marked, reason) in cases {
        let (mut machine, _) = running();
        let actions = machine.step(prompt_error(code, message));
        assert_eq!(
            teardown(&actions),
            Some((Outcome::Failed, reason.into())),
            "{actions:?}"
        );
        if marked {
            let marks = actions
                .iter()
                .filter(|action| **action == Action::Persist(throttled.clone()))
                .count();
            assert_eq!(marks, 1, "code {code} {message:?}: {actions:?}");
            let mark_at = actions
                .iter()
                .position(|action| *action == Action::Persist(throttled.clone()));
            let end_at = actions
                .iter()
                .position(|action| matches!(action, Action::Teardown { .. }));
            assert!(
                mark_at.is_some_and(|mark| end_at.is_some_and(|end| mark < end)),
                "code {code} {message:?}: mark must precede teardown: {actions:?}"
            );
        } else {
            assert!(
                !persisted(&actions)
                    .iter()
                    .any(|event| matches!(event, NativeEvent::Throttled { .. })),
                "code {code} {message:?}: no Throttled event expected: {actions:?}"
            );
        }
    }
}
