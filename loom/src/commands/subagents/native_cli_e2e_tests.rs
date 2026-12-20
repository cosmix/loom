//! One worker from admission to `loom subagents result`: a scripted session,
//! the supervisor's settlement, the stage gate and the operator's view.

use crate::native_worker::boundary::Quiescence;
use crate::native_worker::index::{stage_disposition, unit_state, NativeDisposition};
use crate::native_worker::model::{NativeEvent, Outcome, Ownership};
use crate::native_worker::store::read_events;
use crate::native_worker::supervisor::{run_session, settle};

use super::{native_control, native_view, CancelArgs, ResultArgs, StatusArgs};
use crate::native_worker::store;

// The harness is declared privately by each test module that uses it; this
// copy uses only the record fixture and a silent peer.
#[allow(clippy::duplicate_mod, dead_code)]
#[path = "../../native_worker/testkit/mod.rs"]
mod testkit;

use testkit::peer::{agent_message, turn_completed};
use testkit::{agy_invocation, invocation, End, ScriptedPeer, SteppingClock, STAGE, UNIT};

#[test]
#[serial_test::serial]
fn a_settled_worker_frees_the_stage_and_its_report_is_readable() {
    let record = invocation();
    let lines = vec![
        agent_message("m1", "All done: parser implemented.", "final_answer"),
        turn_completed("completed"),
    ];
    let mut peer = ScriptedPeer::through_turn_start(lines, End::Silent);
    let (outcome, reason) = run_session(
        &record.dir,
        &mut peer,
        &SteppingClock::new(&[]),
        crate::native_worker::protocol::wire::SandboxMode::WorkspaceWrite,
    )
    .expect("run_session");
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");
    settle(&record.dir, outcome, &reason, Quiescence::Released).expect("settle");
    assert_settled_tail(&record.dir);
    let state = unit_state(&record.work, STAGE, UNIT)
        .unwrap()
        .expect("unit");
    assert_eq!(state.ownership, Ownership::Released);
    assert_eq!(
        stage_disposition(&record.work, STAGE),
        NativeDisposition::None
    );

    let args = ResultArgs {
        worker: format!("codex:{UNIT}"),
        stage: Some(STAGE.to_string()),
        full: false,
        json: false,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = native_view::result_in(args, None, &record.work, &mut out, &mut err).unwrap();
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("All done: parser implemented."), "{text}");
}

fn assert_settled_tail(dir: &std::path::Path) {
    let events: Vec<_> = read_events(dir)
        .expect("events")
        .into_iter()
        .map(|record| record.event)
        .collect();
    let tail = &events[events.len() - 3..];
    assert!(
        matches!(tail[0], NativeEvent::ReportStored { .. }),
        "{events:?}"
    );
    assert!(
        matches!(
            tail[1],
            NativeEvent::Terminal {
                outcome: Outcome::Succeeded,
                ..
            }
        ),
        "{events:?}"
    );
    assert!(
        matches!(&tail[2], NativeEvent::OwnershipReleased { by } if by == "supervisor"),
        "{events:?}"
    );
}

fn operator_cancel(worker: &str, work: &std::path::Path) -> (i32, String) {
    let args = CancelArgs {
        worker: worker.into(),
        invocation: None,
        stage: Some(STAGE.into()),
        reason: "stop".into(),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut sink = super::VecSink::default();
    let code = native_control::cancel_in(args, None, work, &mut out, &mut err, &mut sink).unwrap();
    (code, String::from_utf8_lossy(&err).into_owned())
}

#[test]
fn operator_cancel_with_the_wrong_prefix_writes_no_cancel_file() {
    let record = agy_invocation();
    let (code, err) = operator_cancel(&format!("codex:{UNIT}"), &record.work);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains(&format!("use --worker agy:{UNIT}")), "{err}");
    assert!(store::read_cancel(&record.dir).unwrap().is_none());

    let (code, err) = operator_cancel(&format!("agy:{UNIT}"), &record.work);
    assert_eq!(code, 0, "{err}");
    assert!(store::read_cancel(&record.dir).unwrap().is_some());
}

#[test]
fn result_and_status_bind_an_agy_record_by_its_own_prefix() {
    let record = agy_invocation();
    let stage = Some(STAGE.to_string());
    let result = |worker: String| {
        let args = ResultArgs {
            worker,
            stage: stage.clone(),
            full: false,
            json: false,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = native_view::result_in(args, None, &record.work, &mut out, &mut err).unwrap();
        (code, String::from_utf8_lossy(&err).into_owned())
    };
    let (code, err) = result(format!("codex:{UNIT}"));
    assert_eq!(code, 3, "{err}");
    assert!(err.contains(&format!("agy:{UNIT}")), "{err}");
    // The right prefix binds: the refusal is gone and only the missing report remains.
    let (code, err) = result(format!("agy:{UNIT}"));
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains(&format!("no report is stored for agy:{UNIT}")),
        "{err}"
    );

    let args = StatusArgs {
        worker: format!("agy:{UNIT}"),
        stage,
        json: false,
    };
    let mut out = Vec::new();
    native_view::status_in(args, None, &record.work, &mut out, &mut Vec::new()).unwrap();
    assert!(String::from_utf8_lossy(&out).contains(&format!("worker: agy:{UNIT}")));
}
