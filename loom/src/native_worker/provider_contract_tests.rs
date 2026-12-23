//! Contracts of the provider a native worker record carries: Codex records keep
//! their bytes, admission licenses and validates the agy lane,
//! a unit id runs on one provider at a time, message and cancel check the
//! selector's provider, and the Codex thread feed skips agy units.
//!
//! Admission layout: `<tmp>/repo` is the repository root, `<tmp>/repo/.loom/work`
//! the `work_dir`, and `<tmp>/repo/.worktrees/<stage>` the stage worktree.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;

use super::admission::{
    accept_cancel, accept_message, admit_unit, AdmissionOutcome, CancelRequestIn, MessageRequest,
    UnitStart,
};
use super::index::{jobs_in, load_stage, stage_threads, NativeJob};
use super::model::{Delivery, NativeEvent, NativeManifest, Provider, NATIVE_DEADLINE_SECS};
use super::store::{create_invocation, invocation_dir, stage_dir, EventLog};
use crate::models::stage::{Implementer, Implementers, Stage};
use crate::relay::WorkerControlPayload;
use crate::user_config::{redirect_user_config, UserConfigRedirect};
use crate::utils::sha256_hex;

const STAGE: &str = "provider-contract";
const OWNER: &str = "session-lead";
const BRIEF: &[u8] = b"Implement the parser.\n";
const ZERO_INVOCATION: &str = "inv-00000000000000000000000000000000";

struct Fixture {
    _tmp: tempfile::TempDir,
    _config: UserConfigRedirect,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn fixture(implementers: Vec<Implementer>) -> Fixture {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let repo = tmp
        .path()
        .canonicalize()
        .expect("canonical temp dir")
        .join("repo");
    let work = repo.join(".loom").join("work");
    let worktree = repo.join(".worktrees").join(STAGE);
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree");
    let stage = Stage {
        id: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        implementers: Implementers::new(implementers),
        ..Stage::default()
    };
    Fixture {
        _config: redirect_user_config(tmp.path().join("config.toml")),
        _tmp: tmp,
        work,
        worktree,
        stage,
    }
}

impl Fixture {
    /// A start of `unit` with `contents`, shown under `<worktree>/<name>`.
    fn start(
        &self,
        provider: Provider,
        unit: &str,
        (model, effort): (&str, &str),
        (name, contents): (&str, &[u8]),
    ) -> UnitStart {
        UnitStart {
            unit_id: unit.to_string(),
            provider,
            model: model.to_string(),
            effort: effort.to_string(),
            brief: contents.to_vec(),
            shown_brief_path: self.worktree.join(name),
            owner_session_id: OWNER.to_string(),
        }
    }

    fn agy(&self, unit: &str, model: &str, effort: &str) -> UnitStart {
        self.start(Provider::Agy, unit, (model, effort), ("brief.md", BRIEF))
    }

    fn codex(&self, unit: &str) -> UnitStart {
        self.start(
            Provider::Codex,
            unit,
            ("gpt-6.1-terra", "xhigh"),
            ("brief.md", BRIEF),
        )
    }

    fn admit(&self, start: &UnitStart) -> Result<AdmissionOutcome, String> {
        admit_unit(&self.work, &self.stage, start)
    }

    /// Names of the stage's invocation directories; none before the first.
    fn invocations(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(stage_dir(&self.work, STAGE)) else {
            return Vec::new();
        };
        entries
            .map(|entry| {
                entry
                    .expect("dir entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    fn dir(&self, invocation_id: &str) -> PathBuf {
        invocation_dir(&self.work, STAGE, invocation_id)
    }
}

#[track_caller]
fn admitted(result: Result<AdmissionOutcome, String>) -> String {
    match result {
        Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
        other => panic!("expected Admitted, got {other:?}"),
    }
}

#[track_caller]
fn refused(result: Result<AdmissionOutcome, String>) -> String {
    match result {
        Err(text) => text,
        Ok(outcome) => panic!("expected a refusal, got {outcome:?}"),
    }
}

/// The `msg-*.json` and `cancel.json` files under `<dir>/control`.
fn control_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir.join("control")) else {
        return Vec::new();
    };
    entries
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| {
            name == "cancel.json" || (name.starts_with("msg-") && name.ends_with(".json"))
        })
        .collect()
}

fn manifest(unit: &str, serial: u8, provider: Provider) -> NativeManifest {
    NativeManifest {
        v: 1,
        stage_id: STAGE.into(),
        unit_id: unit.into(),
        invocation_id: format!("inv-{serial:032x}"),
        owner_session_id: OWNER.into(),
        workspace_root: PathBuf::from("/workspace"),
        brief_path: PathBuf::from("/workspace/brief.md"),
        brief_sha256: sha256_hex(BRIEF),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider,
        subagents: false,
        subagents_off: None,
    }
}

/// The JSON of a Codex manifest written before providers existed.
const LEGACY_MANIFEST: &str = r#"{"v":1,"stage_id":"s","unit_id":"u1","invocation_id":"inv-00000000000000000000000000000001","owner_session_id":"session-lead","workspace_root":"/workspace","brief_path":"/workspace/brief.md","brief_sha256":"00","model":"gpt-6.1-terra","effort":"xhigh","deadline_secs":3600,"created_at":"2026-12-01T00:00:00Z"}"#;

#[test]
fn manifest_without_provider_reads_codex() {
    let legacy: NativeManifest = serde_json::from_str(LEGACY_MANIFEST).expect("legacy manifest");
    assert_eq!(legacy.provider, Provider::Codex);
    let agy_json = LEGACY_MANIFEST.replacen('}', r#","provider":"agy"}"#, 1);
    assert!(agy_json.ends_with(r#""provider":"agy"}"#), "{agy_json}");
    let agy: NativeManifest = serde_json::from_str(&agy_json).expect("agy manifest");
    assert_eq!(agy.provider, Provider::Agy);
    let written = serde_json::to_string(&agy).expect("serialize");
    assert!(written.contains(r#""provider":"agy""#), "{written}");
}

#[test]
fn admission_requires_the_agy_lane() {
    let unlicensed = fixture(vec![Implementer::Codex, Implementer::Claude]);
    let text = refused(unlicensed.admit(&unlicensed.agy("p1", "gemini-helium", "high")));
    assert!(text.contains("does not license the agy lane"), "{text}");
    assert!(
        unlicensed.invocations().is_empty(),
        "{:?}",
        unlicensed.invocations()
    );

    let licensed = fixture(vec![Implementer::Agy]);
    let text = refused(licensed.admit(&licensed.agy("p1", "gpt-6.1-terra", "high")));
    assert!(text.contains("gpt-6.1-terra"), "{text}");
    let text = refused(licensed.admit(&licensed.agy("p2", "gemini-4-carbon", "xhigh")));
    assert!(text.contains("xhigh"), "{text}");
    assert!(
        licensed.invocations().is_empty(),
        "{:?}",
        licensed.invocations()
    );
}

#[test]
fn unit_id_keeps_its_provider() {
    let fixture = fixture(vec![Implementer::Codex, Implementer::Agy]);
    admitted(fixture.admit(&fixture.codex("u1")));
    let other = fixture.start(
        Provider::Agy,
        "u1",
        ("gemini-helium", "high"),
        ("other.md", b"Write the docs.\n"),
    );
    let text = refused(fixture.admit(&other));
    assert!(text.contains("still runs on provider codex"), "{text}");
    assert_eq!(
        fixture.invocations().len(),
        1,
        "{:?}",
        fixture.invocations()
    );
}

#[test]
fn stage_threads_skip_agy_units() {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let work = tmp.path().join("work");
    fs::create_dir_all(&work).expect("work dir");
    for (unit, serial, provider, thread) in [
        ("uc", 1, Provider::Codex, "thr-c"),
        ("ua", 2, Provider::Agy, "sess-a"),
    ] {
        let dir =
            create_invocation(&work, &manifest(unit, serial, provider), BRIEF).expect("record");
        let mut log = EventLog::open(&dir).expect("event log");
        log.append(NativeEvent::ThreadStarted {
            thread_id: thread.into(),
        })
        .expect("append");
    }
    let threads = stage_threads(&work, STAGE);
    let ids: Vec<&str> = threads.iter().map(|t| t.thread_id.as_str()).collect();
    assert_eq!(ids, vec!["thr-c"]);
    let jobs: Vec<NativeJob> = jobs_in(&load_stage(&work, STAGE));
    let mut providers: Vec<(String, Provider)> = jobs
        .into_iter()
        .map(|job| (job.unit_id, job.provider))
        .collect();
    providers.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        providers,
        vec![
            ("ua".to_string(), Provider::Agy),
            ("uc".to_string(), Provider::Codex)
        ]
    );
}

fn message(unit: &str, invocation: &str, provider: Provider) -> MessageRequest {
    MessageRequest {
        unit_id: unit.into(),
        invocation_id: invocation.into(),
        message_id: "m-1".into(),
        delivery: Delivery::Steer,
        text: "Also add tests.".into(),
        provider,
    }
}

fn cancel(unit: &str, invocation: Option<&str>, provider: Provider) -> CancelRequestIn {
    CancelRequestIn {
        unit_id: unit.into(),
        invocation_id: invocation.map(str::to_owned),
        reason: "operator stop".into(),
        provider,
    }
}

#[track_caller]
fn mismatch(result: Result<String, String>, right: &str) {
    let text = result.expect_err("a provider mismatch must be refused");
    assert!(
        text.contains("does not match the unit's provider"),
        "{text}"
    );
    assert!(text.contains(&format!("use --worker {right}")), "{text}");
}

#[test]
fn message_and_cancel_refuse_the_wrong_provider() {
    let fixture = fixture(vec![Implementer::Codex, Implementer::Agy]);
    let agy = admitted(fixture.admit(&fixture.agy("ua", "gemini-helium", "high")));
    let codex = admitted(fixture.admit(&fixture.codex("uc")));
    let cases = [
        ("ua", &agy, Provider::Codex, "agy:ua"),
        ("uc", &codex, Provider::Agy, "codex:uc"),
    ];
    for (unit, invocation, wrong, right) in cases {
        mismatch(
            accept_message(&fixture.work, STAGE, &message(unit, invocation, wrong)),
            right,
        );
        for id in [Some(&invocation[..]), None] {
            mismatch(
                accept_cancel(&fixture.work, STAGE, &cancel(unit, id, wrong), "lead"),
                right,
            );
        }
    }
    for invocation in [&agy, &codex] {
        let files = control_files(&fixture.dir(invocation));
        assert!(
            files.is_empty(),
            "{invocation}: refused calls wrote {files:?}"
        );
    }
    for (unit, invocation, provider) in
        [("ua", &agy, Provider::Agy), ("uc", &codex, Provider::Codex)]
    {
        accept_message(&fixture.work, STAGE, &message(unit, invocation, provider))
            .expect("message");
        accept_cancel(
            &fixture.work,
            STAGE,
            &cancel(unit, Some(invocation), provider),
            "lead",
        )
        .expect("cancel");
        let mut files = control_files(&fixture.dir(invocation));
        files.sort();
        assert_eq!(
            files,
            vec!["cancel.json".to_string(), "msg-m-1.json".to_string()]
        );
    }
    assert_payloads_need_the_provider();
}

/// A Message or Cancel payload without `provider` fails to decode; with it, decodes.
fn assert_payloads_need_the_provider() {
    let message = serde_json::json!({
        "op": "message", "unit_id": "ua", "invocation_id": ZERO_INVOCATION,
        "message_id": "m-1", "delivery": "steer", "text": "hi",
    });
    let cancel = serde_json::json!({
        "op": "cancel", "unit_id": "ua", "invocation_id": ZERO_INVOCATION, "reason": "stop",
    });
    for wire in [message, cancel] {
        let missing = serde_json::from_value::<WorkerControlPayload>(wire.clone());
        assert!(missing.is_err(), "decoded without provider: {wire}");
        let mut complete = wire.clone();
        complete["provider"] = serde_json::json!("agy");
        serde_json::from_value::<WorkerControlPayload>(complete).expect("decodes with provider");
    }
}

#[test]
fn codex_record_bytes_have_no_provider_key() {
    let codex = serde_json::to_string(&manifest("uc", 1, Provider::Codex)).expect("manifest");
    assert!(!codex.contains("\"provider\":"), "{codex}");
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let work = tmp.path().join("work");
    fs::create_dir_all(&work).expect("work dir");
    let records = [
        (manifest("uc", 1, Provider::Codex), Provider::Codex),
        (manifest("ua", 2, Provider::Agy), Provider::Agy),
    ];
    for (manifest, provider) in records {
        let dir = create_invocation(&work, &manifest, BRIEF).expect("record");
        let read = |file: &str| fs::read_to_string(dir.join(file)).expect("record file");
        let written = read("manifest.json");
        match provider {
            Provider::Codex => {
                for text in [written, read("events.jsonl")] {
                    assert!(!text.contains("\"provider\":"), "{text}");
                }
            }
            Provider::Agy => {
                let compact = written.replace([' ', '\n'], "");
                assert!(compact.contains(r#""provider":"agy""#), "{written}");
            }
        }
    }
}
