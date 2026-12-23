//! Contracts of stage native-subagents; written by its contract writer.

use std::fs::{self, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use chrono::Utc;
use fs2::FileExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use crate::native_worker::model::{
    NativeEvent, NativeManifest, Outcome, Provider, NATIVE_DEADLINE_SECS,
};
use crate::native_worker::store::{create_invocation, EventLog};
use crate::native_worker::subagent_gate::{ProbeRecord, ProbeVerdict};
use crate::native_worker::subagent_probe::{audit_unit, run_probe, scrub_capture};
use crate::user_config::{redirect_user_config, UserConfigRedirect};

const UUID_A: &str = "0f8a1c2e-1111-4a2b-9c3d-aaaaaaaaaaaa";
const UUID_B: &str = "7b9d3e4f-2222-4c5d-8e6f-bbbbbbbbbbbb";
const PLAIN_ID: &str = "thread-abc123";
const STAGE: &str = "stg-audit9";
const AUDITED: &str = "u-hidden7";

// constructed from the codex app-server and agy ACP protocol documentation, 2026-12-20; not observed
fn provider_log() -> String {
    let lines = [
        json!({"method": "session/update", "params": {
            "threadId": UUID_A,
            "cwd": "/home/user/src/project",
            "update": {"title": null, "tokens": 1234, "done": true},
        }}),
        json!({"method": "session/update", "params": {
            "sessionId": UUID_B,
            "update": {
                "text": format!("thread {UUID_A} wrote /home/user/src/project/out.rs for {UUID_B}"),
            },
        }}),
        json!({"method": "item/completed", "params": {
            "threadId": UUID_B,
            "sessionId": UUID_A,
            "thread_id": PLAIN_ID,
            "rollout": "~/.codex/sessions/rollout-log.jsonl",
        }}),
    ];
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn text_at<'a>(line: &'a Value, pointer: &str) -> &'a str {
    line.pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("no string at {pointer} in {line}"))
}

fn assert_no_leak(scrubbed: &str) {
    let originals = [
        UUID_A,
        UUID_B,
        PLAIN_ID,
        "/home/user",
        "src/project",
        "~/.codex",
        "rollout-log",
    ];
    for original in originals {
        assert!(
            !scrubbed.contains(original),
            "leaked {original}: {scrubbed}"
        );
    }
}

fn assert_stable_ids(lines: &[Value]) {
    let a = text_at(&lines[0], "/params/threadId");
    let b = text_at(&lines[1], "/params/sessionId");
    assert_ne!(a, b, "two ids share a placeholder");
    assert_eq!(text_at(&lines[2], "/params/sessionId"), a);
    assert_eq!(text_at(&lines[2], "/params/threadId"), b);
    let plain = text_at(&lines[2], "/params/thread_id");
    assert_ne!(plain, a);
    assert_ne!(plain, b);
    let free = text_at(&lines[1], "/params/update/text");
    assert!(free.contains(a) && free.contains(b), "{free}");
}

fn assert_forms_kept(lines: &[Value]) {
    let first = &lines[0];
    assert_eq!(first.pointer("/params/update/title"), Some(&Value::Null));
    assert_eq!(first.pointer("/params/update/tokens"), Some(&json!(1234)));
    assert_eq!(first.pointer("/params/update/done"), Some(&json!(true)));
    assert_eq!(lines[1].pointer("/params/update/title"), None);
}

#[test]
fn scrub_drops_paths_keeps_forms() {
    let log = provider_log();
    let scrubbed = scrub_capture(&log);
    assert_no_leak(&scrubbed);
    let lines: Vec<Value> = scrubbed
        .lines()
        .map(|line| serde_json::from_str(line).expect("each scrubbed line is JSON"))
        .collect();
    assert_eq!(lines.len(), log.lines().count());
    assert_stable_ids(&lines);
    assert_forms_kept(&lines);
}

fn assert_key_off_refused(home: &Path) {
    fs::write(
        home.join("config.toml"),
        "[native]\ncodex_subagents = false\n",
    )
    .unwrap();
    let error = run_probe(Provider::Codex).expect_err("probed with the key off");
    let text = format!("{error:#}");
    assert!(text.contains("native.codex_subagents"), "{text}");
    assert!(!home.join("native-probes").exists());
}

fn assert_running_probe_refused(home: &Path) {
    fs::write(
        home.join("config.toml"),
        "[native]\ncodex_subagents = true\n",
    )
    .unwrap();
    let probes = home.join("native-probes");
    let run = probes.join("run-codex-inv-00112233445566778899aabbccddeeff");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&run)
        .unwrap();
    fs::write(run.join("evidence.txt"), "kept").unwrap();
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(probes.join("codex.lock"))
        .unwrap();
    lock.try_lock_exclusive().unwrap();
    let error = run_probe(Provider::Codex).expect_err("probed beside another probe");
    let text = format!("{error:#}");
    assert!(text.contains("already running"), "{text}");
    assert_eq!(
        fs::read_to_string(run.join("evidence.txt")).unwrap(),
        "kept"
    );
}

#[test]
fn a_probe_needs_its_key_and_its_lock() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    assert_key_off_refused(home.path());
    assert_running_probe_refused(home.path());
}

fn record_file(home: &Path) -> PathBuf {
    home.join("native-probes").join("agy.json")
}

fn write_passing_record(home: &Path) -> ProbeRecord {
    let record = ProbeRecord {
        v: 1,
        provider: Provider::Agy,
        program_version: "agy 1.0.0".into(),
        loom_version: env!("CARGO_PKG_VERSION").into(),
        probed_at: Utc::now(),
        verdict: ProbeVerdict::Pass,
        reasons: Vec::new(),
        children: Vec::new(),
        capture: None,
    };
    fs::DirBuilder::new()
        .mode(0o700)
        .create(home.join("native-probes"))
        .unwrap();
    let path = record_file(home);
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    record
}

fn read_record(home: &Path) -> ProbeRecord {
    serde_json::from_slice(&fs::read(record_file(home)).unwrap()).unwrap()
}

/// A temp directory holding the redirected user directory (with a passing agy
/// record) and an empty work root.
fn passing_agy() -> (TempDir, UserConfigRedirect, ProbeRecord) {
    let home = TempDir::new().unwrap();
    let redirect = redirect_user_config(home.path().join("config.toml"));
    let record = write_passing_record(home.path());
    fs::create_dir(home.path().join("work")).unwrap();
    (home, redirect, record)
}

fn manifest(work: &Path, unit: &str, invocation: &str, subagents: bool) -> NativeManifest {
    NativeManifest {
        v: 1,
        stage_id: STAGE.into(),
        unit_id: unit.into(),
        invocation_id: invocation.into(),
        owner_session_id: "session-1".into(),
        workspace_root: work.to_path_buf(),
        brief_path: work.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: Provider::Agy,
        subagents,
        subagents_off: None,
    }
}

fn ended_journal(unit: &str) -> Vec<NativeEvent> {
    let child = |live| NativeEvent::Child {
        id: format!("{unit}-child"),
        title: Some("list the files".into()),
        parent: None,
        live,
    };
    vec![
        NativeEvent::ThreadStarted {
            thread_id: format!("{unit}-parent"),
        },
        child(true),
        child(false),
        NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "done".into(),
        },
        NativeEvent::OwnershipReleased {
            by: "supervisor".into(),
        },
    ]
}

// constructed from the Agent Client Protocol `session/update` notification, 2026-12-20; not observed
fn frame(session: &str) -> String {
    let frame = json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": session,
        "update": {"sessionUpdate": "agent_message_chunk",
                   "content": {"type": "text", "text": "ok"}},
    }});
    format!("{frame}\n")
}

/// Seeds an ended agy unit whose log holds its family and the `strangers`.
fn seed_unit(work: &Path, unit: &str, digit: char, subagents: bool, strangers: &[&str]) {
    let invocation = format!("inv-{}", digit.to_string().repeat(32));
    let manifest = manifest(work, unit, &invocation, subagents);
    let dir = create_invocation(work, &manifest, b"brief").unwrap();
    let mut events = EventLog::open(&dir).unwrap();
    for event in ended_journal(unit) {
        events.append(event).unwrap();
    }
    let mut log = frame(&format!("{unit}-parent"));
    log.push_str(&frame(&format!("{unit}-child")));
    for session in strangers {
        log.push_str(&frame(session));
    }
    fs::write(dir.join("provider.log"), log).unwrap();
}

fn assert_hidden_session_voids() {
    let (home, _redirect, _) = passing_agy();
    let work = home.path().join("work");
    seed_unit(&work, AUDITED, 'a', true, &["sess-stranger"]);
    audit_unit(&work, STAGE, AUDITED);
    let record = read_record(home.path());
    assert_eq!(record.verdict, ProbeVerdict::Fail);
    let reasons = record.reasons.join("\n");
    assert!(reasons.contains(AUDITED), "{reasons}");
    assert!(reasons.contains(STAGE), "{reasons}");
}

fn assert_record_kept(case: &str, subagents: bool, strangers: &[&str], sibling: bool) {
    let (home, _redirect, before) = passing_agy();
    let work = home.path().join("work");
    seed_unit(&work, AUDITED, 'a', subagents, strangers);
    if sibling {
        seed_unit(&work, "u-beside3", 'b', true, &["sess-other"]);
    }
    audit_unit(&work, STAGE, AUDITED);
    assert_eq!(read_record(home.path()), before, "{case}");
}

#[test]
fn an_unattributed_record_of_a_real_unit_voids_the_record() {
    assert_hidden_session_voids();
    assert_record_kept("subagents off", false, &["sess-stranger"], false);
    assert_record_kept("family only", true, &[], false);
    assert_record_kept("sibling unit", true, &[], true);
}
