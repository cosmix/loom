use super::host::{self, version_line};
use super::*;
use crate::tokens::children::ChildTokens;
use crate::user_config::redirect_user_config;
use chrono::TimeZone;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

const NOT_TOGETHER: &str =
    "no two subagents the worker itself started were seen running at the same time";
const ONE_CHILD: &str =
    "the worker started one subagent where the probe asks for two at the same time, so the \
     capture shows nothing of subagents that run together";
const BOTH: [Provider; 2] = [Provider::Codex, Provider::Agy];

fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 20, 9, 30, 0).unwrap()
}

fn child(id: &str, parent: Option<&str>) -> NativeChild {
    NativeChild {
        id: id.into(),
        title: None,
        parent: parent.map(Into::into),
        live: false,
        ended: true,
        first_seen: at(),
    }
}

fn figures(id: &str) -> ChildTokens {
    ChildTokens {
        unit_id: "probe".into(),
        child_id: id.into(),
        reported: true,
        total: 900,
        replayed_rows: 0,
    }
}

fn lives(events: &[(&str, bool)]) -> Vec<(String, bool)> {
    let owned = events.iter().map(|(id, live)| ((*id).to_owned(), *live));
    owned.collect()
}

/// Two children of the worker that ran together: the least the probe accepts.
fn family() -> ProbeFacts {
    ProbeFacts {
        provider: Provider::Codex,
        children: vec![child("c1", None), child("c2", None)],
        lives: lives(&[("c1", true), ("c2", true), ("c1", false), ("c2", false)]),
        tokens: vec![figures("c1"), figures("c2")],
        log_capped: false,
        unattributed: Some(Vec::new()),
    }
}

/// The reasons of the passing family after `change`.
fn reasons_with(change: impl FnOnce(&mut ProbeFacts)) -> Vec<String> {
    let mut facts = family();
    change(&mut facts);
    evaluate(&facts)
}

fn record(provider: Provider, verdict: ProbeVerdict, reasons: &[&str]) -> ProbeRecord {
    ProbeRecord {
        v: 1,
        provider,
        program_version: "1.2.3".into(),
        loom_version: "0.0.0".into(),
        probed_at: at(),
        verdict,
        reasons: reasons.iter().map(|reason| (*reason).to_owned()).collect(),
        children: vec![ProbeChild {
            name: "child-1".into(),
            started: true,
            ended: true,
            asked: false,
            tokens: Some(900),
        }],
        capture: None,
    }
}

/// A temporary loom user directory in force for this thread.
struct UserDir {
    dir: tempfile::TempDir,
    _redirect: crate::user_config::UserConfigRedirect,
}

fn user_dir() -> UserDir {
    let dir = tempfile::tempdir().unwrap();
    let redirect = redirect_user_config(dir.path().join("config.toml"));
    UserDir {
        dir,
        _redirect: redirect,
    }
}

impl UserDir {
    fn probes(&self) -> PathBuf {
        self.dir.path().join("native-probes")
    }

    fn write_config(&self, text: &str) {
        std::fs::write(self.dir.path().join("config.toml"), text).unwrap();
    }

    fn write_record(&self, provider: Provider, text: &str) {
        std::fs::create_dir_all(self.probes()).unwrap();
        std::fs::write(record_path(provider).unwrap(), text).unwrap();
    }
}

fn off_text(launch: SubagentLaunch) -> String {
    assert!(!launch.on, "{launch:?}");
    launch.off_reason.expect("an off decision names its reason")
}

fn state_reason(provider: Provider) -> String {
    match state(provider) {
        GateState::Off(reason) => reason,
        other => panic!("expected off with a reason, got {other:?}"),
    }
}

#[test]
fn evaluate_passes_only_a_complete_family() {
    assert_eq!(evaluate(&family()), Vec::<String>::new());
    let nested = reasons_with(|facts| {
        facts.children.push(child("c3", Some("c2")));
        facts.lives.insert(2, ("c3".into(), true));
        facts.lives.insert(3, ("c3".into(), false));
        facts.tokens.push(figures("c3"));
    });
    assert_eq!(nested, Vec::<String>::new());

    type Defect = (fn(&mut ProbeFacts), &'static str);
    let defects: [Defect; 5] = [
        (
            |facts| facts.log_capped = true,
            "the provider log reached its cap, so the capture is incomplete",
        ),
        (
            |facts| facts.children[1].ended = false,
            "child-2: the worker's stream reported no end",
        ),
        (
            |facts| facts.tokens[0].reported = false,
            "child-1: no token figures of its own",
        ),
        (
            |facts| facts.tokens.truncate(1),
            "child-2: no token figures of its own",
        ),
        (
            |facts| facts.tokens[1].total = 0,
            "child-2: its token figures are zero",
        ),
    ];
    for (defect, reason) in defects {
        assert_eq!(reasons_with(defect), [reason]);
    }
}

#[test]
fn a_worker_without_children_does_not_pass() {
    let reasons = reasons_with(|facts| {
        facts.children.clear();
        facts.lives.clear();
        facts.tokens.clear();
    });
    assert_eq!(
        reasons,
        ["the worker started no subagent, so the capture shows nothing of one"]
    );
}

#[test]
fn a_record_of_an_unreported_child_fails_the_gate() {
    assert_eq!(
        reasons_with(|facts| facts.unattributed = Some(vec!["t-9".into()])),
        [
            "1 record(s) the provider wrote for this run belong to neither the worker nor a \
          reported subagent"
        ]
    );
    assert_eq!(
        reasons_with(|facts| facts.unattributed = None),
        [
            "the probe cannot tell whether the provider wrote records for subagents it did not \
          report"
        ]
    );
}

#[test]
fn children_that_did_not_run_together_do_not_pass() {
    let in_turn = [("c1", true), ("c1", false), ("c2", true), ("c2", false)];
    assert_eq!(
        reasons_with(|facts| facts.lives = lives(&in_turn)),
        [NOT_TOGETHER]
    );
    assert_eq!(
        reasons_with(|facts| facts.children[1].parent = Some("c1".into())),
        [NOT_TOGETHER]
    );
    let no_start = reasons_with(|facts| {
        facts.lives = lives(&[("c1", true), ("c2", false), ("c1", false)]);
    });
    assert_eq!(
        no_start,
        [
            NOT_TOGETHER,
            "child-2: the worker's stream reported no start"
        ]
    );
    let ran_again = reasons_with(|facts| {
        facts.lives.push(("c1".into(), true));
        facts.children[0].ended = false;
    });
    assert_eq!(ran_again, ["child-1: the worker's stream reported no end"]);
}

#[test]
fn one_child_does_not_pass() {
    let reasons = reasons_with(|facts| {
        facts.children.truncate(1);
        facts.tokens.truncate(1);
        facts.lives = lives(&[("c1", true), ("c1", false)]);
    });
    assert_eq!(reasons, [ONE_CHILD]);
}

#[test]
fn one_figure_for_the_family_does_not_pass() {
    assert_eq!(
        reasons_with(|facts| facts.tokens.clear()),
        [
            "child-1: no token figures of its own",
            "child-2: no token figures of its own"
        ]
    );
}

#[test]
fn a_voided_record_keeps_subagents_off() {
    let user = user_dir();
    let provider = Provider::Codex;
    void_record(provider, "nothing to void").unwrap();
    assert!(!user.probes().exists());

    save_record(&record(provider, ProbeVerdict::Pass, &[])).unwrap();
    let decided = || {
        let saved = load_record(provider).unwrap();
        decide(provider, true, saved.as_ref(), Ok("1.2.3"))
    };
    assert!(decided().on);
    let reason = "unit w1 of stage s: 1 record(s) of no reported subagent";
    void_record(provider, reason).unwrap();
    assert!(off_text(decided()).contains(reason));
}

#[test]
fn state_never_starts_a_probe() {
    let user = user_dir();
    for provider in BOTH {
        assert!(matches!(state(provider), GateState::Off(_)));
    }
    assert!(!user.probes().exists());
}

#[test]
fn no_record_runs_no_program() {
    // Where a version is asked the test binary answers "no provider program runs in a
    // unit test", so the reasons below show that none was asked.
    for provider in BOTH {
        assert!(state_reason(provider).starts_with("no probe yet"));
        assert!(load_record(provider).unwrap().is_none());
        assert!(save_record(&record(provider, ProbeVerdict::Pass, &[])).is_err());
    }
    let _user = user_dir();
    for provider in BOTH {
        assert!(state_reason(provider).starts_with("no probe yet"));
        assert!(off_text(launch_decision(provider)).starts_with("no probe yet"));
    }
}

#[test]
fn a_probe_that_did_not_run_says_when_it_is_tried_again() {
    let provider = Provider::Codex;
    let not_run = record(provider, ProbeVerdict::NotRun, &["no login", "no network"]);
    let text = off_text(decide(provider, true, Some(&not_run), Ok("1.2.3")));
    assert!(text.contains("2026-12-20"), "{text}");
    assert!(text.contains("no login; no network"), "{text}");
    assert!(text.contains("6 h"), "{text}");

    let mut failed = record(provider, ProbeVerdict::Fail, &["no end"]);
    let decided =
        |failed: &ProbeRecord| off_text(decide(provider, true, Some(failed), Ok("1.2.3")));
    assert!(!decided(&failed).contains("see"));
    failed.capture = Some("/x/codex-capture.jsonl".into());
    assert!(decided(&failed).ends_with("failed: no end; see /x/codex-capture.jsonl"));
}

#[test]
fn the_agy_line_states_the_limit() {
    let limit = "may still use subagents";
    for off in [GateState::OffByKey, GateState::Off("why".into())] {
        let agy = state_line(Provider::Agy, &off);
        assert!(agy.starts_with("agy subagents: off: not reported separately"));
        assert!(agy.contains(limit), "{agy}");
        assert!(!state_line(Provider::Codex, &off).contains(limit));
    }
    let by_key = state_line(Provider::Agy, &GateState::OffByKey);
    assert!(by_key.ends_with("(native.agy_subagents = false)"));
    assert_eq!(
        state_line(Provider::Agy, &GateState::On),
        "agy subagents: on"
    );

    let user = user_dir();
    user.write_config("[native]\ncodex_subagents = false\n");
    let lines = state_lines(&BOTH);
    assert_eq!(
        lines[0],
        "codex subagents: off (native.codex_subagents = false)"
    );
    assert!(lines[1].contains("(no probe yet"), "{}", lines[1]);
}

#[test]
fn agy_without_subagent_reporting_gets_the_short_line() {
    let provider = Provider::Agy;
    let reason = no_reporting(provider);
    let fail = record(provider, ProbeVerdict::Fail, &[reason.as_str()]);
    let text = off_text(decide(provider, true, Some(&fail), Ok("1.2.3")));
    assert_eq!(text, "not reported by agy 1.2.3");
    assert_eq!(
        state_line(provider, &GateState::Off(text)),
        "agy subagents: not reported by agy 1.2.3; their tokens count in the worker's total"
    );
}

#[test]
fn the_short_line_needs_the_exact_reason_alone() {
    let provider = Provider::Agy;
    let reason = no_reporting(provider);
    let other = record(provider, ProbeVerdict::Fail, &["no end"]);
    let both = record(provider, ProbeVerdict::Fail, &[reason.as_str(), "no end"]);
    for fail in [other, both] {
        let text = off_text(decide(provider, true, Some(&fail), Ok("1.2.3")));
        let line = state_line(provider, &GateState::Off(text));
        assert!(line.contains("may still use subagents"), "{line}");
        assert!(!line.contains(NOT_REPORTED), "{line}");
    }
}

#[test]
fn a_codex_line_never_takes_the_short_form() {
    let provider = Provider::Codex;
    let reason = no_reporting(provider);
    let fail = record(provider, ProbeVerdict::Fail, &[reason.as_str()]);
    let text = off_text(decide(provider, true, Some(&fail), Ok("1.2.3")));
    let line = state_line(provider, &GateState::Off(text));
    assert_eq!(
        line,
        "codex subagents: off: the probe of 2026-12-20 09:30 UTC failed: this codex version has no subagent reporting"
    );
    assert!(!line.contains(NOT_REPORTED), "{line}");
}

#[test]
fn decide_fails_closed() {
    let provider = Provider::Codex;
    let pass = record(provider, ProbeVerdict::Pass, &[]);
    let fail = record(provider, ProbeVerdict::Fail, &["no end"]);
    let not_run = record(provider, ProbeVerdict::NotRun, &["quota"]);
    let same = Ok("1.2.3");
    let unreadable = "the installed codex version cannot be read: timed out";
    let differs = "the probe was made with codex 1.2.3; 1.2.4 is installed";
    let cases = [
        (false, Some(&pass), same, "native.codex_subagents is false"),
        (true, None, same, "no probe yet; the daemon starts one"),
        (true, Some(&pass), Err("timed out"), unreadable),
        (true, Some(&pass), Ok("1.2.4"), differs),
        (true, Some(&not_run), same, "the probe of 2026-12-20"),
        (true, Some(&fail), same, "the probe of 2026-12-20"),
    ];
    for (key_on, record, installed, text) in cases {
        let reason = off_text(decide(provider, key_on, record, installed));
        assert!(reason.starts_with(text), "{reason}");
    }
    let on = decide(provider, true, Some(&pass), same);
    assert_eq!((on.on, on.off_reason), (true, None));
}

#[test]
fn the_key_never_turns_a_failure_on() {
    let user = user_dir();
    user.write_config("[native]\nagy_subagents = true\n");
    let fail = record(Provider::Agy, ProbeVerdict::Fail, &["no end"]);
    let reason = off_text(decide(Provider::Agy, true, Some(&fail), Ok("1.2.3")));
    assert!(reason.contains("failed: no end"), "{reason}");
    save_record(&fail).unwrap();
    assert!(!launch_decision(Provider::Agy).on);
}

#[test]
fn an_unreadable_key_reads_off() {
    let user = user_dir();
    for text in ["[native]\ncodex_subagents = \"false\"\n", "[native"] {
        user.write_config(text);
        let reason = off_text(launch_decision(Provider::Codex));
        assert!(
            reason.starts_with("native.codex_subagents cannot be read: "),
            "{reason}"
        );
        assert_eq!(state(Provider::Codex), GateState::Off(reason));
    }
    user.write_config("[native]\nagy_subagents = 1\n");
    assert!(state_reason(Provider::Codex).starts_with("no probe yet"));
}

#[test]
fn record_round_trip_and_damage() {
    let user = user_dir();
    let provider = Provider::Codex;
    let mut saved = record(provider, ProbeVerdict::Pass, &[]);
    saved.capture = Some(user.probes().join("codex-capture.jsonl"));
    save_record(&saved).unwrap();
    assert_eq!(load_record(provider).unwrap(), Some(saved.clone()));
    let mode = |path: PathBuf| std::fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode(user.probes()) & 0o077, 0);
    assert_eq!(mode(record_path(provider).unwrap()) & 0o077, 0);

    let damaged = |key: &str, value: serde_json::Value| {
        let mut json = serde_json::to_value(&saved).unwrap();
        json[key] = value;
        json.to_string()
    };
    for text in [
        damaged("v", 2.into()),
        damaged("unknown", true.into()),
        damaged("provider", "agy".into()),
        damaged("loom_version", "x".repeat(70_000).into()),
        String::new(),
    ] {
        user.write_record(provider, &text);
        assert!(load_record(provider).is_err());
        let reason = off_text(launch_decision(provider));
        assert!(
            reason.starts_with("the probe record cannot be read: "),
            "{reason}"
        );
    }
}

#[test]
fn a_linked_record_is_not_read() {
    let user = user_dir();
    let provider = Provider::Codex;
    save_record(&record(provider, ProbeVerdict::Pass, &[])).unwrap();
    let elsewhere = user.dir.path().join("elsewhere.json");
    std::fs::rename(record_path(provider).unwrap(), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, record_path(provider).unwrap()).unwrap();
    assert!(load_record(provider).is_err());
}

#[test]
fn version_line_is_bounded() {
    let long = "x".repeat(500);
    assert_eq!(version_line(long.as_bytes()).unwrap().len(), 200);
    let odd = format!("x{}", "\u{e9}".repeat(150));
    assert_eq!(version_line(odd.as_bytes()).unwrap().len(), 199);
    let second = version_line(b"\n  \n codex-cli 0.179.0 \nmore\n");
    assert_eq!(second.as_deref(), Some("codex-cli 0.179.0"));
    assert_eq!(version_line(b""), None);
    assert_eq!(version_line(b" \n\n"), None);
}

#[test]
fn only_a_pass_is_voided() {
    let _user = user_dir();
    let provider = Provider::Agy;
    for verdict in [ProbeVerdict::NotRun, ProbeVerdict::Fail] {
        let saved = record(provider, verdict, &["because"]);
        save_record(&saved).unwrap();
        void_record(provider, "a hidden subagent").unwrap();
        assert_eq!(load_record(provider).unwrap(), Some(saved));
    }
}

#[test]
fn a_symlinked_user_directory_keeps_the_record() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir(&real).unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let _redirect = redirect_user_config(link.join("config.toml"));
    let saved = record(Provider::Codex, ProbeVerdict::Pass, &[]);
    save_record(&saved).unwrap();
    assert_eq!(load_record(Provider::Codex).unwrap(), Some(saved));
}

#[test]
fn a_native_section_that_is_no_table_reads_off() {
    let user = user_dir();
    for text in ["native = false\n", "[[native]]\ncodex_subagents = false\n"] {
        user.write_config(text);
        let reason = state_reason(Provider::Codex);
        assert!(
            reason.starts_with("native.codex_subagents cannot be read: "),
            "{text}: {reason}"
        );
        assert!(!launch_decision(Provider::Codex).on);
    }
    user.write_config("native = { codex_subagents = false }\n");
    assert_eq!(state(Provider::Codex), GateState::OffByKey);
}

/// A wrapper whose answer is what `name` holds; each run adds a line to `runs`.
fn wrapper(dir: &std::path::Path, end: &str) -> PathBuf {
    let program = dir.join("wrapper");
    let body = format!(
        "#!/bin/sh\necho run >> {0}/runs\ncat {0}/name\n{end}\n",
        dir.display()
    );
    crate::test_support::write_executable(&program, &body);
    program
}

#[test]
fn a_wrapped_program_that_changed_is_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let program = wrapper(dir.path(), "");
    let ask = |age| host::version_of(Provider::Codex, &program, age);
    let name = dir.path().join("name");
    std::fs::write(&name, "codex 1\n").unwrap();
    assert_eq!(ask(Duration::ZERO), Ok("codex 1".to_owned()));
    std::fs::write(&name, "codex 2\n").unwrap();
    // A caller that allows an age may repeat an answer; one that allows none asks.
    assert_eq!(ask(Duration::from_secs(60)), Ok("codex 1".to_owned()));
    assert_eq!(ask(Duration::ZERO), Ok("codex 2".to_owned()));
}

#[test]
fn an_answer_is_repeated_inside_the_launch_window_only() {
    let dir = tempfile::tempdir().unwrap();
    let program = wrapper(dir.path(), "");
    let ask = |age| host::version_of(Provider::Codex, &program, age);
    let name = dir.path().join("name");
    std::fs::write(&name, "codex 1\n").unwrap();
    assert_eq!(ask(host::LAUNCH_VERSION_AGE), Ok("codex 1".to_owned()));
    std::fs::write(&name, "codex 2\n").unwrap();
    assert_eq!(ask(host::LAUNCH_VERSION_AGE), Ok("codex 1".to_owned()));
    // A shorter window stands in for waiting out the launch's own.
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(ask(Duration::from_millis(20)), Ok("codex 2".to_owned()));
}

#[test]
fn a_failing_version_command_is_not_rerun_by_a_status_surface() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("name"), "codex 1\n").unwrap();
    let program = wrapper(dir.path(), "exit 3");
    for _ in 0..3 {
        let answer = host::version_of(Provider::Codex, &program, Duration::from_secs(60));
        assert!(answer.is_err(), "{answer:?}");
    }
    let runs = std::fs::read_to_string(dir.path().join("runs")).unwrap();
    assert_eq!(runs.lines().count(), 1);
}
