use super::*;
use crate::units::attempt::CheckCommand;
use crate::units::queue::{QueueEntry, UnitKind};
use chrono::Duration;

const PYTEST: &str = "python3 -m pytest test_fixture.py -q";
const CARGO: &str = "cargo test tests::alpha_passes -- --exact";

fn job() -> JobOutcome {
    JobOutcome {
        exit_code: Some(0),
        timed_out: false,
        output: String::new(),
        streams: Some((String::new(), String::new())),
        started_at: None,
        finished_at: None,
    }
}

fn run_of(stdout: &str, stderr: &str, exit_code: Option<i32>) -> JobOutcome {
    JobOutcome {
        exit_code,
        streams: Some((stdout.into(), stderr.into())),
        ..job()
    }
}

/// A recorded run under `testrun/fixtures/`, with the exit code its `.meta` names.
macro_rules! recorded {
    ($scenario:literal, $exit:literal) => {
        run_of(
            include_str!(concat!("../../testrun/fixtures/", $scenario, ".stdout")),
            include_str!(concat!("../../testrun/fixtures/", $scenario, ".stderr")),
            Some($exit),
        )
    };
}

fn simple(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command.into())
}

fn map(fields: serde_json::Value) -> AcceptanceCriterion {
    let mut object = serde_json::json!({ "command": "check" });
    object
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    AcceptanceCriterion::Extended(serde_json::from_value(object).unwrap())
}

#[test]
fn a_map_check_is_judged_by_exit_code_and_output() {
    let check = map(serde_json::json!({
        "exit_code": 1, "stdout_contains": ["ok"], "stdout_not_contains": ["bad"]
    }));
    assert!(passes(&check, &run_of("ok", "", Some(1))));
    assert!(!passes(&check, &run_of("ok", "", Some(0))));
    assert!(!passes(&check, &run_of("no", "", Some(1))));
    assert!(!passes(&check, &run_of("ok bad", "", Some(1))));
    let mut late = run_of("ok", "", Some(1));
    late.timed_out = true;
    assert!(!passes(&check, &late));
}

#[test]
fn an_assertion_reads_its_own_stream() {
    let contains = map(serde_json::json!({ "stdout_contains": ["ok"] }));
    let quiet = map(serde_json::json!({ "stderr_empty": true }));
    let without = map(serde_json::json!({ "stdout_not_contains": ["bad"] }));
    let mut mixed = run_of("", "ok", Some(0));
    mixed.output = "ok".into();
    assert!(!passes(&contains, &mixed));
    assert!(!passes(&quiet, &mixed));
    let mut cut = run_of("bad", "", Some(0));
    cut.output = "end of the log".into();
    assert!(!passes(&without, &cut));
    let mut bare = job();
    bare.streams = None;
    bare.output = "ok".into();
    for check in [&contains, &quiet, &without] {
        assert!(!passes(check, &bare));
    }
    assert!(passes(&simple("check"), &bare));
}

#[test]
fn a_string_check_passes_on_exit_zero() {
    assert!(passes(&simple("check"), &run_of("", "noise", Some(0))));
    assert!(!passes(&simple("check"), &run_of("", "", Some(1))));
    assert!(!passes(&simple("check"), &run_of("", "", None)));
}

fn span_job() -> (JobOutcome, DateTime<Utc>, DateTime<Utc>) {
    let start = Utc::now();
    let end = start + Duration::seconds(10);
    let mut ran = job();
    ran.started_at = Some(start);
    ran.finished_at = Some(end);
    (ran, start, end)
}

#[test]
fn a_failure_with_no_other_writer_running_is_attributable() {
    let (ran, start, end) = span_job();
    let second = Duration::seconds(1);
    let now = end + second;
    assert!(attributable(&ran, &[], now));
    assert!(attributable(&ran, &[(start - second, Some(start))], now));
    assert!(attributable(&ran, &[(end, Some(end + second))], now));
    assert!(attributable(&ran, &[(end, None)], now));
    assert!(!attributable(&job(), &[], now));
}

#[test]
fn a_failure_while_another_writer_ran_is_not() {
    let (mut ran, start, end) = span_job();
    let second = Duration::seconds(1);
    assert!(!attributable(
        &ran,
        &[(start - second, Some(start + second))],
        end
    ));
    assert!(!attributable(&ran, &[(start - second, None)], end));
    ran.finished_at = None;
    assert!(!attributable(&ran, &[(start + second, None)], end));
}

#[test]
fn a_runner_reported_failure_while_others_ran_is_not_attributable() {
    let mut ran = recorded!("pytest/suite", 1);
    assert_eq!(
        adapter_read(PYTEST, Path::new("/work"), &ran),
        AdapterRead::Classified(RunOutcome::Failed)
    );
    let (timed, start, end) = span_job();
    ran.started_at = timed.started_at;
    ran.finished_at = timed.finished_at;
    assert!(!attributable(&ran, &[(start, Some(end))], end));
}

/// The pytest summary for `count` failed tests, each named.
fn failures(count: usize) -> JobOutcome {
    let lines: String = (0..count)
        .map(|n| format!("FAILED test_fixture.py::test_{n} - AssertionError\n"))
        .collect();
    let stdout = format!(
        "=========================== short test summary info ============================\n\
         {lines}{count} failed in 0.01s\n"
    );
    run_of(&stdout, "", Some(1))
}

#[test]
fn rerun_command_narrows_a_recognised_runner_to_its_failed_tests() {
    let cwd = Path::new("/work");
    let failed = recorded!("pytest/suite", 1);
    let rerun = rerun_command(&simple(PYTEST), cwd, &failed).unwrap();
    assert!(
        rerun.command.contains("test_beta_fails"),
        "{}",
        rerun.command
    );
    assert_eq!(rerun.expected, 1);
    let cap = crate::host_verify::results::FAILED_TEST_CAP;
    assert!(rerun_command(&simple(PYTEST), cwd, &failures(cap)).is_some());
    assert_eq!(
        rerun_command(&simple(PYTEST), cwd, &failures(cap + 1)),
        None
    );

    let broken = recorded!("cargo-test/build-error", 101);
    assert_eq!(rerun_command(&simple(CARGO), cwd, &broken), None);
    let unparsed = run_of("garbage", "", Some(1));
    assert_eq!(rerun_command(&simple(PYTEST), cwd, &unparsed), None);
    let (stdout, stderr) = failed.streams.clone().unwrap();
    let short = run_of(
        &stdout.replace("1 failed", "2 failed"),
        &stderr,
        failed.exit_code,
    );
    assert_eq!(rerun_command(&simple(PYTEST), cwd, &short), None);
    let asserted = map(serde_json::json!({ "command": PYTEST, "stdout_contains": ["ok"] }));
    assert_eq!(rerun_command(&asserted, cwd, &failed), None);
    assert_eq!(
        rerun_command(&simple("./scripts/check.sh"), cwd, &failed),
        None
    );
}

#[test]
fn a_rerun_that_ran_too_few_tests_is_unproven() {
    let cwd = Path::new("/work");
    let rerun = Rerun {
        command: PYTEST.into(),
        expected: 2,
    };
    let read = |ran: &JobOutcome| rerun_read(&rerun, cwd, ran);
    let one = recorded!("pytest/one-pass.nocolor", 0);
    let (stdout, _) = one.streams.clone().unwrap();
    let two = run_of(&stdout.replace("1 passed", "2 passed"), "", Some(0));
    assert_eq!(read(&two), RerunRead::Passed);
    assert_eq!(read(&one), RerunRead::Unproven);
    assert_eq!(
        read(&recorded!("pytest/no-match.nocolor", 4)),
        RerunRead::Unproven
    );
    assert_eq!(read(&run_of("garbage", "", Some(0))), RerunRead::Unproven);
    let mut late = two;
    late.timed_out = true;
    assert_eq!(read(&late), RerunRead::Unproven);
    assert_eq!(read(&recorded!("pytest/suite", 1)), RerunRead::Failed);
}

#[test]
fn a_command_no_adapter_recognises_reads_none() {
    for command in ["./scripts/check.sh", "make check && make lint"] {
        assert_eq!(
            adapter_read(command, Path::new("."), &job()),
            AdapterRead::None
        );
    }
}

fn run(results: Vec<Option<CommandResult>>, confirming: bool) -> CheckRun {
    CheckRun {
        unit_id: "a".into(),
        attempt: 1,
        commands: results
            .into_iter()
            .map(|result| CheckCommand {
                job_id: None,
                result,
                rerun: None,
            })
            .collect(),
        confirming,
        void_confirmations: 0,
        first_failure: None,
        worker_ended_at: Utc::now(),
        lost_runs: 0,
        contract_writer_seen: false,
    }
}

fn failed_result(attributable: bool) -> Option<CommandResult> {
    Some(CommandResult::Failed {
        attributable,
        output_tail: "tail".into(),
    })
}

#[test]
fn the_run_verdict_follows_its_five_rules() {
    let passed = Some(CommandResult::Passed);
    let refused = Some(CommandResult::Refused {
        reason: "no".into(),
    });
    let cases = [
        (vec![failed_result(true), None], true, RunVerdict::Pending),
        (vec![refused, passed.clone()], false, RunVerdict::Passed),
        (vec![failed_result(true)], false, RunVerdict::Unconfirmed),
        (vec![failed_result(false)], false, RunVerdict::Unconfirmed),
        (vec![failed_result(false)], true, RunVerdict::Unconfirmed),
        (
            vec![failed_result(true)],
            true,
            RunVerdict::OwnFailure("tail".into()),
        ),
        (vec![passed], true, RunVerdict::Passed),
    ];
    for (results, confirming, verdict) in cases {
        assert_eq!(run_verdict(&run(results, confirming)), verdict);
    }
}

#[test]
fn submission_respects_the_room() {
    let mut open = run(vec![None, None, None], false);
    assert_eq!(to_submit(&open, 2), [0, 1]);
    open.commands[0].job_id = Some("job".into());
    assert_eq!(to_submit(&open, 2), [1, 2]);
}

#[test]
fn names_path_matches_whole_paths_only() {
    assert!(names_path("/abs/tree/src/a.rs", "src/a.rs"));
    assert!(names_path("./src/a.rs", "src/a.rs"));
    assert!(names_path("src/a.rs:12", "src/a.rs"));
    assert!(names_path("see src/a.rs.", "./src/a.rs"));
    assert!(names_path("src/store/x.py", "src/store/"));
    assert!(names_path("/ba/a/a", "a/a"));
    assert!(!names_path("ba/a/a", "a/a"));
    assert!(!names_path("src/a.rsx", "src/a.rs"));
    assert!(!names_path("src/a.rs.bak", "src/a.rs"));
    assert!(!names_path("mysrc/a.rs", "src/a.rs"));
    assert!(!names_path("src/a.rs", ""));
}

fn writer(id: &str, owns: &[&str]) -> QueueEntry {
    let mut entry = crate::units::decide::fill::entry_for(
        &crate::models::stage::units::UnitSpec {
            id: id.into(),
            owns: vec![],
            creates: vec![],
            changes: vec![],
            brief: "brief".into(),
            after: vec![],
            lane: crate::models::stage::units::Lane::Haiku,
            effort: None,
            facts: Default::default(),
            check: vec![],
            why: String::new(),
        },
        &Default::default(),
    );
    entry.kind = UnitKind::Implement;
    entry.owns = owns.iter().map(|path| (*path).into()).collect();
    entry
}

fn queue_of(units: Vec<QueueEntry>) -> UnitQueue {
    UnitQueue {
        v: 1,
        stage_id: "stage".into(),
        unscoped_review_queued: false,
        drained_at: None,
        units,
    }
}

#[test]
fn the_conflicting_unit_is_the_other_owner() {
    let queue = queue_of(vec![writer("a", &["src/a.rs"]), writer("b", &["src/b.rs"])]);
    assert_eq!(
        conflicting_unit("error in src/b.rs:3", "a", &queue, None),
        Some(("b".into(), vec!["src/b.rs".into()]))
    );
    assert_eq!(
        conflicting_unit("error in src/a.rs:3", "a", &queue, None),
        None
    );
}

#[test]
fn an_entry_that_declares_no_paths_has_no_conflict() {
    let queue = queue_of(vec![writer("fix", &[]), writer("b", &["src/b.rs"])]);
    assert_eq!(
        conflicting_unit("error in src/b.rs:3", "fix", &queue, None),
        None
    );
}

#[test]
fn a_path_the_failing_unit_also_owns_is_no_conflict() {
    let queue = queue_of(vec![
        writer("first", &["src/b.rs"]),
        writer("later", &["src/b.rs"]),
    ]);
    assert_eq!(conflicting_unit("src/b.rs", "later", &queue, None), None);
}

#[test]
fn a_path_printed_from_the_working_directory_is_a_conflict() {
    let queue = queue_of(vec![
        writer("a", &["app/src/a.ts"]),
        writer("b", &["app/src/b.ts"]),
    ]);
    for dir in ["app", "./app/"] {
        let other = conflicting_unit("src/b.ts:12", "a", &queue, Some(dir));
        assert_eq!(other.map(|(id, _)| id), Some("b".into()));
    }
    assert_eq!(conflicting_unit("src/b.ts:12", "a", &queue, None), None);
}

#[test]
fn a_match_after_a_slash_needs_an_absolute_or_dot_slash_token() {
    for text in [
        "(/abs/tree/src/a.rs:3)",
        "error(/abs/tree/src/a.rs)",
        "file:///abs/tree/src/a.rs",
        "at '/abs/app/(shop)/src/a.rs'",
        "--> ./src/a.rs",
    ] {
        assert!(names_path(text, "src/a.rs"), "{text}");
    }
    for text in [
        "web/src/a.rs",
        "../src/a.rs",
        "./web/src/a.rs",
        "web/(shop)/src/a.rs",
    ] {
        assert!(!names_path(text, "src/a.rs"), "{text}");
    }
    assert!(!names_path("web/src/a.ts", "src"));
}

#[test]
fn the_named_path_under_an_owned_directory_decides_the_conflict() {
    let queue = queue_of(vec![
        writer("types", &["app/src/store"]),
        writer("load", &["app/src/store/load.py"]),
    ]);
    for (output, dir) in [
        ("app/src/store/load.py:12: SyntaxError", None),
        ("src/store/load.py:12: SyntaxError", Some("app")),
        (
            "/abs/tree/app/src/store/load.py:12: SyntaxError",
            Some("app"),
        ),
    ] {
        let other = conflicting_unit(output, "load", &queue, dir);
        assert_eq!(other, None, "{output}");
    }
    for (output, dir) in [
        (
            "app/src/store/load.py:12 imports app/src/store/types.py:1",
            None,
        ),
        ("src/store/types.py(3,1): error", Some("app")),
    ] {
        let other = conflicting_unit(output, "load", &queue, dir);
        assert_eq!(other.map(|(id, _)| id), Some("types".into()), "{output}");
    }
}

#[test]
fn a_timed_out_or_incomplete_first_run_is_rerun_whole() {
    let cwd = Path::new("/work");
    let mut late = recorded!("pytest/suite", 1);
    late.timed_out = true;
    assert_eq!(rerun_command(&simple(PYTEST), cwd, &late), None);
    let mut cut = recorded!("pytest/suite", 1);
    cut.output = cut.streams.take().unwrap().0;
    assert_eq!(rerun_command(&simple(PYTEST), cwd, &cut), None);
}
