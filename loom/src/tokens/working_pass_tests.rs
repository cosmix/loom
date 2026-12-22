//! The working-agent history through real passes: the checkpoint it is kept
//! in, a restart from it, and the plan totals it reaches.

use super::checkpoint::Checkpoint;
use super::model::BUCKET_SECS;
use super::plan_totals::plan_tokens;
use super::tests_fixture::{append, body, claude_line, usage, Fixture, SESSION_UUID};
use super::tracker::{final_scan, scan_pass};
use super::working::{WorkingHistory, MAX_HISTORY_LEN, MAX_UNIT};
use std::collections::BTreeSet;

/// A bucket start (divisible by 30).
const NOW: i64 = 1_788_523_200;
const NOW_BUCKET: i64 = NOW / BUCKET_SECS;

fn line(msg_id: &str, ts: i64) -> String {
    claude_line(msg_id, ts, "claude-opus-5-6", &usage(0, 10, 0, 0))
}

/// Stage `alpha` whose main session used tokens in the two buckets before `NOW`'s
/// bucket minus one: `NOW - 90` and `NOW - 60`.
fn fixture() -> Fixture {
    let fx = Fixture::new();
    let lines = [line("m1", NOW - 90), line("m2", NOW - 60)];
    fx.add_session("alpha", SESSION_UUID, &body(&lines));
    fx
}

fn saved_history(fx: &Fixture) -> WorkingHistory {
    Checkpoint::load(&fx.work_root.join("tokens")).working
}

fn ids() -> BTreeSet<String> {
    BTreeSet::from(["alpha".to_owned()])
}

#[test]
fn a_pass_checkpoints_the_buckets_that_ended() {
    let fx = fixture();

    fx.scan(NOW);

    let history = saved_history(&fx);
    assert_eq!(history.start, NOW_BUCKET - 3);
    assert_eq!(history.counts.main, [1, 1, 1]);
}

#[test]
fn passes_in_the_same_bucket_leave_the_history_as_it_was() {
    let fx = fixture();
    fx.scan(NOW);
    let first = saved_history(&fx);

    let flow = fx.scan(NOW + 5);
    fx.scan(NOW + 25);

    assert_eq!(saved_history(&fx), first);
    assert_eq!(flow.plan.working.main.last(), Some(&1), "tail of m2");
}

#[test]
fn a_restarted_tracker_continues_the_history_without_double_counting() {
    let fx = fixture();
    fx.scan(NOW);
    let line = line("m3", NOW + 30);
    append(&fx.transcript(SESSION_UUID), &body(&[line]));
    let (work_root, codex) = (fx.work_root.clone(), fx.codex_sessions());

    // A new thread has no pass memo, as a restarted daemon has none.
    std::thread::spawn(move || scan_pass(&work_root, Some(&codex), NOW + 60))
        .join()
        .expect("the restarted pass panicked")
        .expect("the restarted pass failed");

    let history = saved_history(&fx);
    assert_eq!(history.start, NOW_BUCKET - 3);
    assert_eq!(history.counts.main, [1, 1, 1, 1, 1]);
}

#[test]
fn a_gap_while_the_tracker_was_down_is_zeros() {
    let fx = fixture();
    fx.scan(NOW);
    let later = NOW + 60 * BUCKET_SECS;
    append(&fx.transcript(SESSION_UUID), &body(&[line("m3", later)]));

    fx.scan(later + 2 * BUCKET_SECS);

    let history = saved_history(&fx);
    let mut expected = vec![0; 65];
    expected[..5].fill(1);
    expected[63..].fill(1);
    assert_eq!(history.counts.main, expected);
}

#[test]
fn the_final_scan_hands_the_plan_the_closed_history() {
    let fx = fixture();
    fx.scan(NOW);

    final_scan(&fx.work_root, Some(&fx.codex_sessions()), NOW + 5).expect("final scan");

    let working = plan_tokens(&fx.work_root, &ids())
        .expect("plan tokens")
        .working
        .expect("a history");
    assert_eq!(working.start, NOW_BUCKET - 3);
    assert_eq!(working.unit, 1);
    assert_eq!(
        working.counts.main,
        [1, 1, 1, 1, 1],
        "m2's tail is included"
    );
    assert_eq!(working.counts.subagent, [0; 5]);
    assert_eq!(
        saved_history(&fx).counts.main,
        [1, 1, 1],
        "the checkpoint stays open"
    );
}

#[test]
fn a_plan_read_from_the_checkpoint_alone_gets_the_closed_history_too() {
    let fx = fixture();
    fx.scan(NOW);

    let working = plan_tokens(&fx.work_root, &ids())
        .expect("plan tokens")
        .working
        .expect("a history");

    assert_eq!(working.counts.main, [1, 1, 1, 1, 1]);
}

#[test]
fn a_plan_without_token_evidence_has_no_history() {
    let fx = Fixture::new();
    fx.scan(NOW);

    let tokens = plan_tokens(&fx.work_root, &ids()).expect("plan tokens");

    assert_eq!(tokens.working, None);
}

/// A valid history over two buckets, the base the planted shapes break.
fn planted() -> WorkingHistory {
    let mut history = WorkingHistory {
        start: 100,
        unit: 1,
        ..WorkingHistory::default()
    };
    history.counts.main = vec![1, 1];
    history.counts.subagent = vec![0, 0];
    history.counts.codex = vec![0, 0];
    history.counts.agy = vec![0, 0];
    history
}

fn planted_shapes() -> Vec<(&'static str, WorkingHistory)> {
    let mut shapes = Vec::new();
    for unit in [0, -4, MAX_UNIT + 1] {
        shapes.push(("unit", WorkingHistory { unit, ..planted() }));
    }
    for start in [-1, i64::MAX - 1] {
        shapes.push(("start", WorkingHistory { start, ..planted() }));
    }
    let mut uneven = planted();
    uneven.counts.codex.push(1);
    shapes.push(("lengths", uneven));
    let mut uneven_agy = planted();
    uneven_agy.counts.agy.push(1);
    shapes.push(("agy length", uneven_agy));
    let mut long = planted();
    for column in [
        &mut long.counts.main,
        &mut long.counts.subagent,
        &mut long.counts.codex,
        &mut long.counts.agy,
    ] {
        column.resize(MAX_HISTORY_LEN + 1, 1);
    }
    shapes.push(("bound", long));
    shapes
}

/// A history no pass can trust is refused with the checkpoint, so the next
/// pass reads every transcript from the start: the whole run comes back where
/// transcripts exist, and no series where they do not.
#[test]
fn a_planted_history_is_dropped_where_the_checkpoint_is_loaded() {
    for (shape, history) in planted_shapes() {
        let plant = |fx: &Fixture| {
            let mut checkpoint = Checkpoint::empty();
            checkpoint.working = history.clone();
            checkpoint.save(&fx.tokens_dir()).expect("save");
        };
        let bare = Fixture::new();
        plant(&bare);
        assert!(
            plan_tokens(&bare.work_root, &ids()).is_err(),
            "offline, planted {shape}"
        );
        final_scan(&bare.work_root, Some(&bare.codex_sessions()), NOW).expect("final scan");
        let scanned = plan_tokens(&bare.work_root, &ids()).expect("plan tokens");
        assert_eq!(scanned.working, None, "no transcripts, planted {shape}");

        let run = fixture();
        plant(&run);
        final_scan(&run.work_root, Some(&run.codex_sessions()), NOW + 5).expect("final scan");
        let rebuilt = plan_tokens(&run.work_root, &ids())
            .expect("plan tokens")
            .working
            .expect("a history");
        assert_eq!(rebuilt.start, NOW_BUCKET - 3, "planted {shape}");
        assert_eq!(rebuilt.counts.main, [1, 1, 1, 1, 1], "planted {shape}");
    }
}

#[test]
fn a_valid_history_survives_the_load() {
    let fx = Fixture::new();
    let dir = fx.tokens_dir();
    let mut checkpoint = Checkpoint::empty();
    checkpoint.working = planted();
    checkpoint.save(&dir).expect("save");

    assert_eq!(Checkpoint::load(&dir).working, planted());
}

#[test]
fn idle_passes_leave_the_checkpoint_file_as_it_was() {
    let fx = fixture();
    // The tail of the last line ends in the bucket after `NOW`'s.
    fx.scan(NOW + 4 * BUCKET_SECS);
    let path = fx.work_root.join("tokens").join("checkpoint.json");
    let first = std::fs::read_to_string(&path).expect("checkpoint");

    for pass in 5..=12 {
        fx.scan(NOW + pass * BUCKET_SECS + 5);
    }

    assert_eq!(std::fs::read_to_string(&path).expect("checkpoint"), first);
}

#[test]
fn activity_after_an_idle_stretch_lands_in_its_bucket_with_zeros_between() {
    let fx = fixture();
    fx.scan(NOW);
    for pass in 1..=8 {
        fx.scan(NOW + pass * BUCKET_SECS);
    }
    let later = NOW + 40 * BUCKET_SECS;
    append(&fx.transcript(SESSION_UUID), &body(&[line("m3", later)]));

    fx.scan(later + 2 * BUCKET_SECS);

    let history = saved_history(&fx);
    let mut expected = vec![0; 45];
    expected[..5].fill(1);
    expected[43..].fill(1);
    assert_eq!(history.counts.main, expected);
    assert_eq!(history.start, NOW_BUCKET - 3);
}

#[test]
fn live_totals_survive_an_idle_chart_and_a_tracker_restart() {
    let fx = fixture();
    let first = fx.scan(NOW).plan.concurrency.unwrap();
    assert_eq!(first.peak, 1);
    assert_eq!(first.mean_while_working, 1.0);
    let (root, codex) = (fx.work_root.clone(), fx.codex_sessions());
    let flow = std::thread::spawn(move || scan_pass(&root, Some(&codex), NOW + 7200))
        .join()
        .unwrap()
        .unwrap();
    assert!(flow.plan.working.main.iter().all(|n| *n == 0));
    assert_eq!(flow.plan.concurrency, Some(first));
}
