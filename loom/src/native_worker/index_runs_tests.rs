use super::*;
use crate::native_worker::model::Outcome;

fn at(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_788_523_200 + secs, 0).expect("timestamp in range")
}

fn events(list: Vec<(i64, NativeEvent)>) -> Vec<EventRecord> {
    list.into_iter()
        .enumerate()
        .map(|(seq, (secs, event))| EventRecord {
            seq: seq as u64,
            at: at(secs),
            event,
        })
        .collect()
}

fn thread(id: &str) -> NativeEvent {
    NativeEvent::ThreadStarted {
        thread_id: id.to_owned(),
    }
}

fn child(id: &str, live: bool) -> NativeEvent {
    NativeEvent::Child {
        id: id.to_owned(),
        title: None,
        parent: None,
        live,
    }
}

fn terminal() -> NativeEvent {
    NativeEvent::Terminal {
        outcome: Outcome::Succeeded,
        reason: "done".to_owned(),
    }
}

fn run(id: &str, started: i64, ended: Option<i64>) -> NativeRun {
    NativeRun {
        id: id.to_owned(),
        started_at: at(started),
        ended_at: ended.map(at),
    }
}

#[test]
fn a_child_that_runs_again_has_no_end_until_it_ends_again() {
    let mut list = vec![
        (0, NativeEvent::Admitted),
        (5, thread("t")),
        (10, child("c", true)),
        (20, child("c", false)),
        (30, child("c", true)),
        (35, child("c", true)),
    ];
    assert_eq!(
        runs_of(&events(list.clone())),
        [run("t", 5, None), run("c", 30, None)]
    );

    list.push((40, child("c", false)));
    list.push((50, child("c", false)));
    assert_eq!(runs_of(&events(list))[1], run("c", 30, Some(40)));
}

#[test]
fn the_terminal_record_ends_every_run_and_nothing_after_it_counts() {
    let list = vec![
        (5, thread("t")),
        (10, child("c", true)),
        (20, child("c", false)),
        (30, terminal()),
        (40, child("c", true)),
    ];

    assert_eq!(
        runs_of(&events(list)),
        [run("t", 5, Some(30)), run("c", 10, Some(20))]
    );
}

#[test]
fn a_child_only_announced_as_idle_has_no_run() {
    assert!(runs_of(&events(vec![(5, child("c", false))])).is_empty());
}
