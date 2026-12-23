//! `loom subagents start|message|cancel|status` through the real binary: argument parsing,
//! `cli::dispatch`, the relay context built from the process environment, and the ticket a
//! stage session leaves in its scratch directory. Temporary state only; no provider login.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use chrono::Utc;
use loom::native_worker::ids::NATIVE_DEADLINE_SECS;
use loom::native_worker::model::{NativeManifest, Provider};
use loom::native_worker::store::{create_invocation, invocation_dir};
use loom::relay::{RelayLine, RequestKind, Ticket, WorkerControlPayload};
use loom::utils::sha256_hex;
use serial_test::serial;
use tempfile::TempDir;

use super::helpers;
use super::relay_scratch::{create_scratch_dir, tempdir_outside_tmp};

const STAGE_ID: &str = "dispatch-e2e-stage";
const INV: &str = "inv-0123456789abcdef0123456789abcdef";
const MSG: &str = "msg-0123456789abcdef0123456789abcdef";

struct Fixture {
    _dirs: Vec<TempDir>,
    repo_root: PathBuf,
    worktree: PathBuf,
    home: PathBuf,
    xdg: PathBuf,
    scratch_dir: PathBuf,
    session_id: String,
}

fn fixture() -> Fixture {
    let repo = helpers::init_test_repo();
    let repo_root = repo.path().to_path_buf();
    fs::create_dir_all(repo_root.join(".loom").join("work")).expect("create work dir");
    let worktree = TempDir::new().expect("create worktree dir");
    let home = tempdir_outside_tmp("home-");
    let xdg = tempdir_outside_tmp("xdg-");
    let session_id = format!(
        "dispatch-e2e-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    );
    let scratch_dir = create_scratch_dir(xdg.path(), home.path(), &session_id);
    let (worktree_path, home_path, xdg_path) = (
        worktree.path().to_path_buf(),
        home.path().to_path_buf(),
        xdg.path().to_path_buf(),
    );
    Fixture {
        _dirs: vec![repo, worktree, home, xdg],
        repo_root,
        worktree: worktree_path,
        home: home_path,
        xdg: xdg_path,
        scratch_dir,
        session_id,
    }
}

impl Fixture {
    fn work_dir(&self) -> PathBuf {
        self.repo_root.join(".loom").join("work")
    }

    fn session_loom(&self) -> Command {
        let mut command = helpers::loom_cmd();
        command
            .current_dir(&self.worktree)
            .env("LOOM_SESSION_ID", &self.session_id)
            .env("LOOM_STAGE_ID", STAGE_ID)
            .env("LOOM_SESSION_TYPE", "stage")
            .env("LOOM_SCRATCH_DIR", &self.scratch_dir)
            .env("LOOM_WORK_DIR", self.work_dir())
            .env("LOOM_WORKTREE_PATH", &self.worktree)
            .env("XDG_RUNTIME_DIR", &self.xdg)
            .env("HOME", &self.home);
        command
    }

    fn operator_loom(&self) -> Command {
        let mut command = helpers::loom_cmd();
        command.current_dir(&self.repo_root).env("HOME", &self.home);
        command
    }

    fn tickets(&self) -> Vec<PathBuf> {
        fs::read_dir(&self.scratch_dir)
            .expect("read scratch")
            .map(|entry| entry.expect("entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "req"))
            .collect()
    }

    /// The one ticket the last command left: its raw payload JSON.
    fn payload_json(&self, output: &Output) -> serde_json::Value {
        assert!(
            output.status.success(),
            "command failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        let last = stdout.lines().next_back().expect("stdout carries a line");
        let line = RelayLine::parse(last).expect("last stdout line is a relay line");
        assert_eq!(line.kind, RequestKind::WorkerControl);
        let tickets = self.tickets();
        assert_eq!(tickets.len(), 1, "{tickets:?}");
        let ticket = Ticket::decode(&fs::read(&tickets[0]).expect("read ticket")).expect("ticket");
        ticket.payload
    }

    fn payload(&self, output: &Output) -> WorkerControlPayload {
        serde_json::from_value(self.payload_json(output)).expect("worker control payload")
    }
}

fn write_brief(dir: &Path) -> (PathBuf, String) {
    let brief = dir.join("brief.md");
    fs::write(&brief, "build it\n").expect("write brief");
    (brief, sha256_hex(b"build it\n"))
}

fn start(f: &Fixture, brief: &Path, provider: &str, model: &str, effort: &str) -> Output {
    f.session_loom()
        .args([
            "subagents",
            "start",
            "--provider",
            provider,
            "--unit-id",
            "u1",
        ])
        .arg("--brief")
        .arg(brief)
        .args(["--model", model, "--effort", effort])
        .args(["--after", "codex:a", "--after", "agy:b"])
        .output()
        .expect("spawn loom subagents start")
}

#[test]
#[serial]
fn start_with_provider_agy_emits_the_agy_pair() {
    let f = fixture();
    let (brief, sha) = write_brief(&f.worktree);
    let output = start(&f, &brief, "agy", "gemini-4-carbon", "low");
    let WorkerControlPayload::Start {
        unit_id,
        brief_path,
        brief_sha256,
        model,
        effort,
        after,
        provider,
    } = f.payload(&output)
    else {
        panic!("expected a start payload");
    };
    assert_eq!(unit_id, "u1");
    assert_eq!(brief_path, brief);
    assert_eq!(brief_sha256, sha);
    assert_eq!(
        (model.as_str(), effort.as_str()),
        ("gemini-4-carbon", "low")
    );
    assert_eq!(after, ["codex:a", "agy:b"]);
    assert_eq!(provider, Provider::Agy);
}

#[test]
#[serial]
fn start_codex_ticket_is_unchanged() {
    let f = fixture();
    let (brief, _) = write_brief(&f.worktree);
    let mut command = f.session_loom();
    command
        .args([
            "subagents",
            "start",
            "--provider",
            "codex",
            "--unit-id",
            "u1",
        ])
        .arg("--brief")
        .arg(&brief)
        .args(["--model", "gpt-6.1-terra", "--effort", "high"]);
    let output = command.output().expect("spawn loom subagents start");
    let raw = f.payload_json(&output);
    assert!(raw.get("after").is_none(), "{raw}");
    let WorkerControlPayload::Start {
        provider, model, ..
    } = serde_json::from_value(raw).expect("payload")
    else {
        panic!("expected a start payload");
    };
    assert_eq!(provider, Provider::Codex);
    assert_eq!(model, "gpt-6.1-terra");
}

#[test]
#[serial]
fn start_refuses_a_codex_model_under_agy() {
    let f = fixture();
    let (brief, _) = write_brief(&f.worktree);
    let output = start(&f, &brief, "agy", "gpt-6.1-terra", "high");
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown agy model"), "{stderr}");
    assert!(f.tickets().is_empty());
}

#[test]
#[serial]
fn message_and_cancel_tickets_carry_the_selector_provider() {
    for (selector, expected) in [("agy:u1", Provider::Agy), ("codex:u1", Provider::Codex)] {
        let f = fixture();
        let output = f
            .session_loom()
            .args(["subagents", "message", "--worker", selector])
            .args(["--invocation", INV, "--delivery", "steer"])
            .args(["--message-id", MSG, "--text", "hi"])
            .output()
            .expect("spawn loom subagents message");
        let WorkerControlPayload::Message { provider, .. } = f.payload(&output) else {
            panic!("expected a message payload");
        };
        assert_eq!(provider, expected, "message {selector}");

        let f = fixture();
        let output = f
            .session_loom()
            .args(["subagents", "cancel", "--worker", selector])
            .args(["--invocation", INV, "--reason", "stop"])
            .output()
            .expect("spawn loom subagents cancel");
        let WorkerControlPayload::Cancel { provider, .. } = f.payload(&output) else {
            panic!("expected a cancel payload");
        };
        assert_eq!(provider, expected, "cancel {selector}");
    }
}

fn seed_agy_record(f: &Fixture) -> PathBuf {
    let manifest = NativeManifest {
        v: 1,
        stage_id: "s".into(),
        unit_id: "u1".into(),
        invocation_id: INV.into(),
        owner_session_id: "session".into(),
        workspace_root: f.worktree.clone(),
        brief_path: f.worktree.join("brief.md"),
        brief_sha256: sha256_hex(b"build it\n"),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: Provider::Agy,
        subagents: false,
        subagents_off: None,
    };
    create_invocation(&f.work_dir(), &manifest, b"build it\n").expect("create invocation");
    invocation_dir(&f.work_dir(), "s", INV)
}

#[test]
#[serial]
fn operator_cancel_and_status_refuse_the_wrong_prefix() {
    let f = fixture();
    let dir = seed_agy_record(&f);
    let cancel = |worker: &str| {
        f.operator_loom()
            .args(["subagents", "cancel", "--stage", "s", "--worker", worker])
            .args(["--reason", "r"])
            .output()
            .expect("spawn loom subagents cancel")
    };
    let status = |worker: &str| {
        f.operator_loom()
            .args(["subagents", "status", "--stage", "s", "--worker", worker])
            .output()
            .expect("spawn loom subagents status")
    };
    let wrong = cancel("codex:u1");
    assert_eq!(wrong.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("agy:u1"));
    assert!(!dir.join("control").join("cancel.json").exists());
    let wrong = status("codex:u1");
    assert_eq!(wrong.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("agy:u1"));

    let right = cancel("agy:u1");
    assert!(
        right.status.success(),
        "{}",
        String::from_utf8_lossy(&right.stderr)
    );
    assert!(dir.join("control").join("cancel.json").exists());
    let right = status("agy:u1");
    assert!(right.status.success());
    assert!(String::from_utf8_lossy(&right.stdout).contains("worker: agy:u1"));
}
