//! No test here starts a provider or a supervisor; every user directory is a temporary one.

use std::cell::Cell;
use std::fs;

use chrono::TimeDelta;
use serde_json::json;
use tempfile::TempDir;

use super::background::{check, holds_subagent_reporting, probe_due, READ_BYTES};
use super::scrub::Scrubber;
use super::*;
use crate::native_worker::model::{NativeManifest, NATIVE_DEADLINE_SECS};
use crate::native_worker::store::{create_invocation, EventLog};
use crate::user_config::{redirect_user_config, UserConfigRedirect};

const UUID_A: &str = "019a7c1e-5b2d-7c40-9e11-3f0a6d2b8c55";
const UUID_B: &str = "019a7c1e-6666-7c40-9e11-aaaaaaaaaaaa";
const VERSION: &str = "1.2.3";

fn user_home() -> (TempDir, UserConfigRedirect) {
    let home = TempDir::new().unwrap();
    let redirect = redirect_user_config(home.path().join("config.toml"));
    (home, redirect)
}

fn scrub(lines: &[Value]) -> Vec<Value> {
    let log: String = lines.iter().map(|line| format!("{line}\n")).collect();
    Scrubber::new(vec!["jdoe".into()])
        .capture(&log)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn invocation(digit: char) -> String {
    format!("inv-{}", digit.to_string().repeat(32))
}

fn seed(
    work: &Path,
    (stage, unit): (&str, &str),
    invocation_id: &str,
    subagents: bool,
    events: Vec<NativeEvent>,
) -> std::path::PathBuf {
    fs::create_dir_all(work).unwrap();
    let manifest = NativeManifest {
        v: 1,
        stage_id: stage.into(),
        unit_id: unit.into(),
        invocation_id: invocation_id.into(),
        owner_session_id: "session-1".into(),
        workspace_root: work.to_path_buf(),
        brief_path: "brief.md".into(),
        brief_sha256: crate::utils::sha256_hex(b"brief"),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: Provider::Agy,
        subagents,
        subagents_off: None,
    };
    let dir = create_invocation(work, &manifest, b"brief").unwrap();
    let mut log = EventLog::open(&dir).unwrap();
    for event in events {
        log.append(event).unwrap();
    }
    dir
}

fn started() -> NativeEvent {
    NativeEvent::ThreadStarted {
        thread_id: "s-parent".into(),
    }
}

fn child(id: &str, live: bool) -> NativeEvent {
    NativeEvent::Child {
        id: id.into(),
        title: live.then(|| "list files".into()),
        parent: None,
        live,
    }
}

fn terminal(outcome: Outcome, reason: &str) -> NativeEvent {
    NativeEvent::Terminal {
        outcome,
        reason: reason.into(),
    }
}

fn released() -> NativeEvent {
    NativeEvent::OwnershipReleased {
        by: "supervisor".into(),
    }
}

fn unproven() -> NativeEvent {
    NativeEvent::OwnershipUnverified {
        detail: "still there".into(),
    }
}

fn record(verdict: ProbeVerdict, version: &str, probed_at: DateTime<Utc>) -> ProbeRecord {
    ProbeRecord {
        v: 1,
        provider: Provider::Agy,
        program_version: version.into(),
        loom_version: "0".into(),
        probed_at,
        verdict,
        reasons: match verdict {
            ProbeVerdict::Pass => Vec::new(),
            _ => vec!["because".into()],
        },
        children: Vec::new(),
        capture: None,
    }
}

#[test]
fn scrub_replaces_paths_ids_and_user() {
    let scrubbed = scrub(&[
        // constructed from the Codex app-server documentation, 2026-12-20; not observed
        json!({"method": "item/agentMessage/delta", "params": {"threadId": UUID_A,
            "cwd": "/home/jdoe/src/app", "delta": format!("see /home/jdoe/x/{UUID_A}.log, ~/notes and jdoe's -I/opt/inc/a")}}),
        // constructed from the Agent Client Protocol documentation, 2026-12-20; not observed
        json!({"method": "session/update", "params": {"sessionId": UUID_B,
            "update": {"sessionUpdate": "agent_message_chunk", "content": {"text": format!("{UUID_A} file:///home/jdoe/y")}}}}),
        json!({"id": 3, "result": {"sessionId": UUID_A, "changes": {"/home/jdoe/src/a.rs": 1, "/home/jdoe/src/b.rs": 2}}}),
    ]);
    let text = format!("{scrubbed:?}");
    for original in [UUID_A, UUID_B, "/home", "jdoe", "notes", "/opt", ".rs"] {
        assert!(!text.contains(original), "leaked {original}: {text}");
    }
    assert_eq!(scrubbed[0]["method"], "item/agentMessage/delta");
    assert_eq!(scrubbed[0]["params"]["cwd"], "<path>");
    let id = &scrubbed[0]["params"]["threadId"];
    assert_eq!(id, &scrubbed[2]["result"]["sessionId"]);
    assert_ne!(id, &scrubbed[1]["params"]["sessionId"]);
    let content = scrubbed[1]["params"]["update"]["content"]["text"].as_str();
    assert!(content.unwrap().starts_with(id.as_str().unwrap()));
    let changes = scrubbed[2]["result"]["changes"].as_object().unwrap();
    assert_eq!(changes.len(), 2, "one path key dropped the other");
}

#[test]
fn scrub_replaces_ids_in_keys_and_lists() {
    // constructed from the Codex app-server documentation, 2026-12-20; not observed
    let scrubbed = scrub(&[json!({"params": {"item": {
        "receiverThreadIds": [UUID_A, UUID_B],
        "agentsStates": {UUID_B: {"status": "running"}},
        "thread_id": "thread-abc",
    }}})]);
    let text = scrubbed[0].to_string();
    for original in [UUID_A, UUID_B, "thread-abc"] {
        assert!(!text.contains(original), "leaked {original}: {text}");
    }
    let item = &scrubbed[0]["params"]["item"];
    let listed = item["receiverThreadIds"][1].as_str().unwrap();
    assert_eq!(item["agentsStates"][listed]["status"], "running");
}

#[test]
fn scrub_keeps_forms() {
    let frame = json!({"id": 7, "params": {"title": null, "parentId": null, "n": 1.5, "on": true, "list": []}});
    assert_eq!(scrub(std::slice::from_ref(&frame)), [frame]);
}

#[test]
fn a_short_user_name_is_replaced_only_as_a_word() {
    let scrubbed = Scrubber::new(vec!["me".into(), String::new()])
        .capture("{\"name\":\"me and some name\"}\n");
    assert_eq!(scrubbed, "{\"name\":\"<user> and some name\"}\n");
}

#[test]
fn scrub_replaces_percent_encoded_paths_and_addresses() {
    let mut scrubber = Scrubber::new(vec!["bob".into()]);
    let line = json!({"a": "open?file=%2Fhome%2Fbob%2Fclient-x%2Fa.txt by bob%40example.org",
        "b": "at ~%2fnotes and %2Fhome%2fbob/x", "c": "dir%2Fbob and to%40bob"});
    let expected = json!({"a": "open?file=<path> by <email>",
        "b": "at <path> and <path>", "c": "dir%2F<user> and to%40<user>"});
    let scrubbed = scrubber.capture(&format!("{line}\n"));
    assert_eq!(serde_json::from_str::<Value>(&scrubbed).unwrap(), expected);
}

#[test]
fn scrub_survives_garbage() {
    let log = format!("not json /home/jdoe/x\n{CAPPED_MARKER}\n");
    let expected = format!("{{\"loom\":\"unparsed line\"}}\n{CAPPED_MARKER}\n");
    assert_eq!(scrub_capture(&log), expected);
}

fn ended(events: Vec<NativeEvent>) -> (NativeUnitState, Vec<EventRecord>) {
    let work = TempDir::new().unwrap();
    let id = invocation('a');
    seed(work.path(), (PROBE_STAGE, "probe-agy"), &id, true, events);
    index::unit_snapshot(work.path(), PROBE_STAGE, "probe-agy")
        .unwrap()
        .unwrap()
}

#[test]
fn facts_from_a_constructed_record() {
    let (state, events) = ended(vec![
        started(),
        child("c1", true),
        child("c2", true),
        child("c1", false),
        child("c2", false),
        terminal(Outcome::Succeeded, "done"),
        released(),
    ]);
    let tokens = vec![ChildTokens {
        unit_id: "probe-agy".into(),
        child_id: "c1".into(),
        reported: true,
        total: 12,
        replayed_rows: 0,
    }];
    let capped = format!("{{}}\n{CAPPED_MARKER}\n");
    let facts = facts_of(&state, &events, Some(&capped), tokens, Some(Vec::new()));
    let lives: Vec<(&str, bool)> = facts
        .lives
        .iter()
        .map(|(id, live)| (id.as_str(), *live))
        .collect();
    let expected = [("c1", true), ("c2", true), ("c1", false), ("c2", false)];
    assert_eq!(lives, expected);
    assert!(facts.log_capped);
    let children = probe_children(&facts);
    assert_eq!(children[0].name, "child-1");
    assert!(children[0].started && children[0].ended && children[0].asked);
    assert_eq!((children[0].tokens, children[1].tokens), (Some(12), None));
    assert!(!facts_of(&state, &events, Some("{}\n"), Vec::new(), None).log_capped);
}

// constructed from the Agent Client Protocol `session/update` notification, 2026-12-20; not observed
fn frames(sessions: &[&str]) -> String {
    sessions
        .iter()
        .map(|id| json!({"method": "session/update", "params": {"sessionId": id}}))
        .map(|frame| format!("{frame}\n"))
        .collect()
}

#[test]
fn agy_sessions_outside_the_family_are_unattributed() {
    let family = ["c1".to_owned()];
    let log = frames(&["s-parent", "c1", "s-hidden", "s-hidden"]);
    assert_eq!(
        foreign_sessions(&log, "s-parent", &family),
        Some(vec!["s-hidden".to_owned()])
    );
    let log = frames(&["s-parent", "c1"]);
    assert_eq!(
        foreign_sessions(&log, "s-parent", &family),
        Some(Vec::new())
    );
    assert_eq!(
        foreign_sessions(&frames(&["c1"]), "s-parent", &family),
        None
    );
}

#[test]
fn a_probe_is_due_once_per_version() {
    let now = Utc::now();
    let due =
        |verdict, version, age| probe_due(Some(&record(verdict, version, now - age)), VERSION, now);
    let hour = TimeDelta::hours(1);
    assert!(probe_due(None, VERSION, now));
    assert!(due(ProbeVerdict::Pass, "1.2.2", hour));
    assert!(!due(ProbeVerdict::Pass, VERSION, TimeDelta::days(90)));
    assert!(!due(ProbeVerdict::Fail, VERSION, TimeDelta::days(90)));
    let early = TimeDelta::hours(6) - TimeDelta::minutes(1);
    assert!(!due(ProbeVerdict::NotRun, VERSION, early));
    assert!(due(ProbeVerdict::NotRun, VERSION, TimeDelta::hours(6)));
}

#[test]
fn a_second_probe_is_refused_while_one_runs() {
    let (_home, _redirect) = user_home();
    let probes = probes_dir().unwrap();
    let left = probes.join(format!("run-codex-{}", invocation('a')));
    fs::create_dir(&left).unwrap();
    let held = lock(&probes, Provider::Codex).unwrap();
    assert!(held.is_some());
    let error = run_probe(Provider::Codex).unwrap_err();
    assert_eq!(error.to_string(), "a probe of codex is already running");
    assert!(left.exists());
    assert!(lock(&probes, Provider::Agy).unwrap().is_some());
    drop(held);
    assert!(lock(&probes, Provider::Codex).unwrap().is_some());
}

#[test]
fn a_run_that_did_not_succeed_is_not_evaluated() {
    let judge = |events| {
        let (state, events) = ended(events);
        let facts = facts_of(&state, &events, None, Vec::new(), Some(Vec::new()));
        record_of(&state, &facts, VERSION)
    };
    let throttled = judge(vec![
        started(),
        terminal(Outcome::Failed, "429 Too Many Requests"),
        released(),
    ]);
    assert_eq!(throttled.verdict, ProbeVerdict::NotRun);
    assert_eq!(
        throttled.reasons,
        ["the probe's worker ended failed: 429 Too Many Requests"]
    );
    let done = || terminal(Outcome::Succeeded, "done");
    let unverified = judge(vec![started(), done(), unproven()]);
    assert_eq!(unverified.verdict, ProbeVerdict::NotRun);
    let childless = judge(vec![started(), done(), released()]);
    assert_eq!(childless.verdict, ProbeVerdict::Fail);
    assert!(!childless.reasons.is_empty());
}

#[test]
fn a_program_that_changed_gives_no_verdict() {
    let mut same = record(ProbeVerdict::Pass, VERSION, Utc::now());
    expect_version(&mut same, Ok(VERSION.into()));
    assert_eq!(same.verdict, ProbeVerdict::Pass);
    expect_version(&mut same, Ok("1.3.0".into()));
    assert_eq!(same.verdict, ProbeVerdict::NotRun);
    assert_eq!(
        same.reasons,
        ["agy changed from 1.2.3 to 1.3.0 while the probe ran"]
    );
}

#[test]
fn a_run_without_an_answer_keeps_a_verdict() {
    let (_home, _redirect) = user_home();
    let probes = probes_dir().unwrap();
    let capture = probes.join("agy-capture.jsonl");
    let mut pass = record(ProbeVerdict::Pass, VERSION, Utc::now());
    keep(&probes, &mut pass, Some("{\"n\":1}\n"), Some(VERSION)).unwrap();
    assert_eq!(pass.capture.as_ref(), Some(&capture));

    let mut unanswered = record(ProbeVerdict::NotRun, VERSION, Utc::now());
    keep(&probes, &mut unanswered, Some("{\"n\":2}\n"), Some(VERSION)).unwrap();
    assert_eq!(load_record(Provider::Agy).unwrap(), Some(pass));
    assert_eq!(fs::read_to_string(&capture).unwrap(), "{\"n\":1}\n");

    let mut other = record(ProbeVerdict::NotRun, "2.0.0", Utc::now());
    keep(&probes, &mut other, None, Some("2.0.0")).unwrap();
    assert_eq!(load_record(Provider::Agy).unwrap(), Some(other));

    // The program was updated while the run was out, and its new version has a verdict.
    let installed = record(ProbeVerdict::Pass, "3.0.0", Utc::now());
    save_record(&installed).unwrap();
    let mut late = record(ProbeVerdict::NotRun, VERSION, Utc::now());
    keep(&probes, &mut late, None, Some("3.0.0")).unwrap();
    assert_eq!(load_record(Provider::Agy).unwrap(), Some(installed));
}

#[test]
fn a_program_without_the_update_name_has_no_reporting() {
    let holds = |bytes: &[u8]| holds_subagent_reporting(bytes).unwrap();
    assert!(!holds(b"xx agent_message_chunk xx"));
    assert!(holds(b"agent_message_chunk subagent_update"));
    assert!(holds(b"#!/bin/sh\nexec agy-real"));
    assert!(holds(b""));
    let mut split = b"agent_message_chunk".to_vec();
    split.resize(READ_BYTES - 5, b'.');
    split.extend_from_slice(b"subagent_update");
    assert!(holds(&split));
    let mut late = vec![b'.'; READ_BYTES - 5];
    late.extend_from_slice(b"agent_message_chunk");
    assert!(!holds(&late));
}

/// How many launches one `check` at `now` makes; the launcher saves a `NotRun` record.
fn launches(version: &str, now: DateTime<Utc>, reports: bool) -> u32 {
    let count = Cell::new(0);
    let launch = || {
        count.set(count.get() + 1);
        save_record(&record(ProbeVerdict::NotRun, version, now))
    };
    let installed = || Ok(version.to_owned());
    check(Provider::Agy, now, installed, || Ok(reports), launch).unwrap();
    count.get()
}

#[test]
fn one_launch_per_version_and_a_retry_after_six_hours() {
    let (_home, _redirect) = user_home();
    let start = Utc::now();
    assert_eq!(launches(VERSION, start, true), 1);
    let early = start + TimeDelta::hours(6) - TimeDelta::minutes(1);
    assert_eq!(launches(VERSION, early, true), 0);
    let retry = start + TimeDelta::hours(6);
    assert_eq!(launches(VERSION, retry, true), 1);
    for verdict in [ProbeVerdict::Pass, ProbeVerdict::Fail] {
        save_record(&record(verdict, VERSION, start)).unwrap();
        assert_eq!(launches(VERSION, start + TimeDelta::days(9), true), 0);
    }
    assert_eq!(launches("2.0.0", retry, true), 1);
    assert_eq!(launches("3.0.0", retry, false), 0);
    let saved = load_record(Provider::Agy).unwrap().unwrap();
    assert_eq!(saved.verdict, ProbeVerdict::Fail);
    assert_eq!(saved.program_version, "3.0.0");
    assert_eq!(
        saved.reasons,
        ["this agy version has no subagent reporting"]
    );
}

#[test]
fn a_probe_that_left_no_record_is_recorded_as_not_run() {
    let (_home, _redirect) = user_home();
    let now = Utc::now();
    let installed = || Ok(VERSION.to_owned());
    check(Provider::Agy, now, installed, || Ok(true), || Ok(())).unwrap();
    let saved = load_record(Provider::Agy).unwrap().unwrap();
    assert_eq!(saved.verdict, ProbeVerdict::NotRun);
    assert_eq!(
        saved.reasons,
        ["the probe could not run; see native-probes/agy-probe.log"]
    );

    let probes = probes_dir().unwrap();
    let _held = lock(&probes, Provider::Agy).unwrap().unwrap();
    assert_eq!(launches("2.0.0", now, true), 0, "another probe runs");
}

#[test]
fn a_probe_that_cannot_start_is_recorded_as_not_run() {
    let (_home, _redirect) = user_home();
    let now = Utc::now();
    let installed = || Ok(VERSION.to_owned());
    let launch = || Err(anyhow::anyhow!("cannot start /home/jdoe/bin/loom"));
    check(Provider::Agy, now, installed, || Ok(true), launch).unwrap_err();
    let saved = load_record(Provider::Agy).unwrap().unwrap();
    assert_eq!(saved.verdict, ProbeVerdict::NotRun);
    assert_eq!(
        saved.reasons,
        ["the probe could not start: cannot start <path>"]
    );
    let early = now + TimeDelta::hours(6) - TimeDelta::minutes(1);
    assert_eq!(launches(VERSION, early, true), 0);

    let pass = record(ProbeVerdict::Pass, "2.0.0", now);
    let installed = || Ok("2.0.0".to_owned());
    let launch = || {
        save_record(&pass)?;
        Err(anyhow::anyhow!("cannot wait for the probe"))
    };
    check(Provider::Agy, now, installed, || Ok(true), launch).unwrap_err();
    assert_eq!(load_record(Provider::Agy).unwrap(), Some(pass.clone()));
}

#[test]
fn a_launch_error_survives_a_record_that_cannot_be_saved() {
    let (_home, _redirect) = user_home();
    let asked = Cell::new(0);
    // Answers the first check and fails when the record is about to be saved.
    let installed = || {
        asked.set(asked.get() + 1);
        match asked.get() {
            1 => Ok(VERSION.to_owned()),
            _ => Err("version unreadable".to_owned()),
        }
    };
    let launch = || Err(anyhow::anyhow!("cannot spawn"));
    let error = check(Provider::Agy, Utc::now(), installed, || Ok(true), launch).unwrap_err();
    let text = format!("{error:#}");
    for part in ["cannot spawn", "version unreadable"] {
        assert!(text.contains(part), "{text}");
    }
}

#[test]
fn an_address_in_an_object_key_is_replaced() {
    let scrubbed = scrub(&[json!({"params": {"a@example.org": 1, "b@example.org": 2}})]);
    let params = scrubbed[0]["params"].as_object().unwrap();
    let keys: Vec<&String> = params.keys().collect();
    assert_eq!(keys, ["<email>", "<email>#2"]);
}

#[test]
fn a_provider_whose_key_is_off_is_not_probed() {
    let (home, _redirect) = user_home();
    let config = "[native]\ncodex_subagents = false\n";
    fs::write(home.path().join("config.toml"), config).unwrap();
    let error = run_probe(Provider::Codex).unwrap_err().to_string();
    assert!(
        error.starts_with("native.codex_subagents is false"),
        "{error}"
    );
    assert!(!home.path().join("native-probes").exists());
}

#[test]
fn a_provider_whose_key_cannot_be_read_is_not_probed() {
    let (home, _redirect) = user_home();
    let config = "[native]\ncodex_subagents = \"off\"\n";
    fs::write(home.path().join("config.toml"), config).unwrap();
    let error = run_probe(Provider::Codex).unwrap_err().to_string();
    assert!(
        error.starts_with("native.codex_subagents cannot be read"),
        "{error}"
    );
    assert!(!home.path().join("native-probes").exists());
}

#[test]
fn only_a_released_run_is_swept() {
    let (_home, _redirect) = user_home();
    let probes = probes_dir().unwrap();
    let plant = |digit, events| {
        let id = invocation(digit);
        let root = probes.join(format!("run-agy-{id}"));
        let work = root.join("work");
        let dir = seed(&work, (PROBE_STAGE, "probe-agy"), &id, true, events);
        (root, dir)
    };
    let done = || terminal(Outcome::Succeeded, "done");
    let (gone, _) = plant('a', vec![done(), released()]);
    let (kept, _) = plant('b', vec![done(), unproven()]);
    sweep(&probes, Provider::Codex).unwrap();
    assert!(gone.exists(), "swept another provider's run");
    sweep(&probes, Provider::Agy).unwrap();
    assert!(!gone.exists());
    assert!(kept.exists());

    let (running, dir) = plant('c', vec![started()]);
    let pid = std::process::id();
    let start = crate::process::process_start_time(pid).unwrap();
    let claim = json!({"pid": pid, "start": start.to_string()});
    fs::write(dir.join("supervisor.json"), claim.to_string()).unwrap();
    let error = sweep(&probes, Provider::Agy).unwrap_err().to_string();
    let expected = format!("an earlier probe of agy has not ended (supervisor pid {pid})");
    assert_eq!(error, expected);
    assert!(running.exists() && kept.exists());
}

#[test]
fn a_run_is_created_private_with_subagents_on() {
    let (_home, _redirect) = user_home();
    let run = Run::create(&probes_dir().unwrap(), Provider::Agy).unwrap();
    let state = index::unit_state(&run.work(), PROBE_STAGE, &run.unit())
        .unwrap()
        .unwrap();
    assert!(state.manifest.subagents);
    assert_eq!(state.manifest.workspace_root, run.root.join("scratch"));
    assert!(run.root.join("scratch/README.txt").is_file());
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(&run.root).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0);
}

/// The agy record after an audit of unit `w1`, whose log names `sessions`.
fn audited(subagents: bool, sessions: &[&str], sibling: bool) -> ProbeRecord {
    let (home, _redirect) = user_home();
    save_record(&record(ProbeVerdict::Pass, VERSION, Utc::now())).unwrap();
    let work = home.path().join("work");
    let events = || {
        vec![
            started(),
            child("c1", true),
            child("c1", false),
            terminal(Outcome::Succeeded, "done"),
            released(),
        ]
    };
    let dir = seed(&work, ("s1", "w1"), &invocation('a'), subagents, events());
    fs::write(dir.join("provider.log"), frames(sessions)).unwrap();
    if sibling {
        let dir = seed(&work, ("s1", "w2"), &invocation('b'), true, events());
        fs::write(dir.join("provider.log"), frames(&["s-parent", "s-other"])).unwrap();
    }
    audit_unit(&work, "s1", "w1");
    load_record(Provider::Agy).unwrap().unwrap()
}

#[test]
fn an_agy_unit_with_a_hidden_session_voids_the_record() {
    let voided = audited(true, &["s-parent", "c1", "s-hidden"], false);
    assert_eq!(voided.verdict, ProbeVerdict::Fail);
    let reason = &voided.reasons[0];
    assert!(
        reason.starts_with("unit w1 of stage s1: 1 record(s)"),
        "{reason}"
    );

    let hidden = ["s-parent", "c1", "s-hidden"];
    assert_eq!(audited(false, &hidden, false).verdict, ProbeVerdict::Pass);
    let family = ["s-parent", "c1"];
    assert_eq!(audited(true, &family, false).verdict, ProbeVerdict::Pass);
    assert_eq!(audited(true, &family, true).verdict, ProbeVerdict::Pass);
    assert_eq!(audited(true, &["c1"], false).verdict, ProbeVerdict::Pass);
}

const INVOCATION_ID: &str = "inv-0123456789abcdef0123456789abcdef";

#[test]
fn reasons_of_a_record_are_scrubbed() {
    let raw = format!(
        "spawn /home/jdoe/bin/agy for {INVOCATION_ID}: account jdoe@example.org, request {UUID_A}"
    );
    let (state, events) = ended(vec![started(), terminal(Outcome::Failed, &raw), released()]);
    let facts = facts_of(&state, &events, None, Vec::new(), Some(Vec::new()));
    let run = record_of(&state, &facts, VERSION);
    let mut replaced = record(ProbeVerdict::Pass, VERSION, Utc::now());
    expect_version(&mut replaced, Err(raw));
    for reason in run.reasons.iter().chain(&replaced.reasons) {
        for original in ["/home", INVOCATION_ID, "@example.org", UUID_A] {
            assert!(!reason.contains(original), "leaked {original}: {reason}");
        }
        assert!(reason.contains("<email>"), "{reason}");
    }
}

#[test]
fn a_probe_that_finished_before_the_lock_is_not_repeated() {
    let (_home, _redirect) = user_home();
    let now = Utc::now();
    let installed = || Ok(VERSION.to_owned());
    // Another probe ends between the first read of the record and the lock test.
    let reports = || {
        save_record(&record(ProbeVerdict::Pass, VERSION, now))?;
        Ok(true)
    };
    let launches = Cell::new(0);
    let launch = || {
        launches.set(launches.get() + 1);
        Ok(())
    };
    check(Provider::Agy, now, installed, reports, launch).unwrap();
    assert_eq!(launches.get(), 0);
}

#[test]
fn a_run_without_an_answer_keeps_a_verdict_of_the_installed_version() {
    let (_home, _redirect) = user_home();
    let now = Utc::now();
    let asked = Cell::new(0);
    // The program is updated while the run of the earlier version is out.
    let installed = || {
        asked.set(asked.get() + 1);
        Ok(if asked.get() == 1 { "1.0.0" } else { "2.0.0" }.to_owned())
    };
    let pass = record(ProbeVerdict::Pass, "2.0.0", now);
    let launch = || save_record(&pass);
    check(Provider::Agy, now, installed, || Ok(true), launch).unwrap();
    assert_eq!(load_record(Provider::Agy).unwrap(), Some(pass));
}

#[test]
fn a_capped_log_without_a_foreign_session_cannot_tell() {
    let (state, _) = ended(vec![started(), child("c1", true), released()]);
    let capped = |sessions: &[&str]| format!("{}{CAPPED_MARKER}\n", frames(sessions));
    let judge = |log: String| unattributed(Some(&log), &state, Utc::now());
    assert_eq!(judge(capped(&["s-parent", "c1"])), None);
    assert_eq!(
        judge(capped(&["s-parent", "s-hidden"])),
        Some(vec!["s-hidden".to_owned()])
    );
    assert_eq!(judge(frames(&["s-parent", "c1"])), Some(Vec::new()));
}

#[test]
fn a_record_probed_after_the_unit_started_is_not_voided() {
    let (home, _redirect) = user_home();
    let work = home.path().join("work");
    let events = vec![started(), child("c1", true), released()];
    let dir = seed(&work, ("s1", "w1"), &invocation('a'), true, events);
    fs::write(dir.join("provider.log"), frames(&["s-parent", "s-hidden"])).unwrap();
    let newer = Utc::now() + TimeDelta::seconds(5);
    let pass = record(ProbeVerdict::Pass, "2.0.0", newer);
    save_record(&pass).unwrap();
    audit_unit(&work, "s1", "w1");
    assert_eq!(load_record(Provider::Agy).unwrap(), Some(pass));
}

#[test]
fn session_ids_are_read_only_from_the_protocols_own_places() {
    // constructed from the Agent Client Protocol documentation, 2026-12-20; not observed
    let log = [
        json!({"method": "session/update", "params": {"sessionId": "s-parent",
            "update": {"sessionUpdate": "tool_call", "rawInput": {"sessionId": "s-argument"},
                "content": [{"sessionId": "s-content"}]}}}),
        json!({"method": "session/update", "params": {"sessionId": "s-parent",
            "update": {"sessionUpdate": "subagent_update", "sessionId": "s-update"}}}),
        json!({"id": 2, "result": {"sessionId": "s-result", "meta": {"sessionId": "s-meta"}}}),
    ];
    let log: String = log.iter().map(|frame| format!("{frame}\n")).collect();
    assert_eq!(
        foreign_sessions(&log, "s-parent", &[]),
        Some(vec!["s-result".to_owned(), "s-update".to_owned()])
    );
}

#[test]
fn scrub_replaces_whole_paths_with_spaces_and_quotes() {
    // constructed from the Codex app-server documentation, 2026-12-20; not observed
    let scrubbed = scrub(&[json!({"params": {
        "cwd": "/home/x/My Documents/secret.txt",
        "file": "/home/x/bob's files/secret.txt",
        "root": "/private-mount",
        "home": "~/My Documents",
        "text": "run cat \"/home/x/My Dir/secret\" and ls '/opt/a b/secret'",
        "spaced": "open /home/x/My Documents/secret.txt now",
        "quoted": "in /home/x/it's/secret there",
    }})]);
    let params = &scrubbed[0]["params"];
    for key in ["cwd", "file", "root", "home"] {
        assert_eq!(params[key], "<path>", "{key}");
    }
    let text = params.to_string();
    for original in ["secret", "Documents", "private-mount"] {
        assert!(!text.contains(original), "leaked {original}: {text}");
    }
}

#[test]
fn scrub_replaces_every_collected_id_everywhere() {
    // constructed from the Codex app-server documentation, 2026-12-20; not observed
    let scrubbed = scrub(&[
        json!({"params": {"delta": "started thr_alpha_1 and ses-beta-22, see msg-gamma"}}),
        json!({"params": {"item": {
            "thread_ids": ["thr_alpha_1"], "sessionID": "ses-beta-22",
            "agentsStates": {"msg-gamma": {"status": "running"}},
        }}}),
        json!({"params": {"note": format!("{INVOCATION_ID} by jdoe@example.org")}}),
    ]);
    let text = format!("{scrubbed:?}");
    for original in [
        "thr_alpha_1",
        "ses-beta-22",
        "msg-gamma",
        INVOCATION_ID,
        "example.org",
    ] {
        assert!(!text.contains(original), "leaked {original}: {text}");
    }
    let item = &scrubbed[1]["params"]["item"];
    let delta = scrubbed[0]["params"]["delta"].as_str().unwrap();
    for id in [&item["thread_ids"][0], &item["sessionID"]] {
        assert!(delta.contains(id.as_str().unwrap()), "{delta} {id}");
    }
}

#[test]
fn the_wait_for_the_supervisor_covers_every_clock_it_runs() {
    use crate::native_worker::ids::INTERRUPT_GRACE_SECS;
    use crate::native_worker::machine::{HANDOFF_TURN_SECS, STARTUP_DEADLINE_SECS};
    let (_home, _redirect) = user_home();
    let run = Run::create(&probes_dir().unwrap(), Provider::Agy).unwrap();
    let state = index::unit_state(&run.work(), PROBE_STAGE, &run.unit())
        .unwrap()
        .unwrap();
    // Startup, the deadline, the interrupt's grace, the hand-off turn and its grace.
    let clocks = STARTUP_DEADLINE_SECS
        + state.manifest.deadline_secs
        + HANDOFF_TURN_SECS
        + 2 * INTERRUPT_GRACE_SECS;
    assert!(run::SUPERVISE_WAIT_SECS > clocks);
}
