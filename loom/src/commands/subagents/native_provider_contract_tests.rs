//! Contract of the worker selector in `loom subagents status`: a selector binds
//! a unit only when its provider prefix matches the unit's record.

use super::native_args::StatusArgs;
use super::native_view;

// The harness is declared privately by each test module that uses it; this
// copy uses only the agy record fixture.
#[allow(clippy::duplicate_mod, dead_code)]
#[path = "../../native_worker/testkit/mod.rs"]
mod testkit;

use testkit::{agy_invocation, STAGE, UNIT};

fn status(worker: &str, work: &std::path::Path) -> (i32, String, String) {
    let args = StatusArgs {
        worker: worker.to_string(),
        stage: Some(STAGE.to_string()),
        json: false,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = native_view::status_in(args, None, work, &mut out, &mut err).expect("status_in");
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[test]
fn status_refuses_a_codex_selector_on_an_agy_unit() {
    let record = agy_invocation();
    let (code, out, err) = status(&format!("codex:{UNIT}"), &record.work);
    assert_eq!(code, 3, "out: {out}\nerr: {err}");
    assert!(err.contains(&format!("agy:{UNIT}")), "err: {err}");
    assert!(!out.contains("invocation:"), "the unit was shown: {out}");

    let (code, out, err) = status(&format!("agy:{UNIT}"), &record.work);
    assert_eq!(code, 0, "err: {err}");
    assert!(out.contains(&format!("worker: agy:{UNIT}")), "out: {out}");
}
