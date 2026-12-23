//! Tests of the shared admission checks through admit_unit, of read_worktree_brief, and of
//! accept_message and accept_cancel. Layout as in the contract file: `<tmp>/repo/.loom/work` is
//! the work dir, `<tmp>/repo/.worktrees/<stage>` the stage worktree.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::models::stage::{Implementer, Implementers};
use crate::native_worker::model::{Delivery, NativeEvent, Outcome};
use crate::native_worker::store::{self, read_cancel, read_messages, EventLog};
use crate::user_config::{redirect_user_config, UserConfigRedirect};
use crate::utils::sha256_hex;

const STAGE: &str = "admission-unit";
const BRIEF: &[u8] = b"Implement the parser.\n";
const MAX_BRIEF_BYTES_PLUS_ONE: usize = crate::native_worker::model::MAX_BRIEF_BYTES as usize + 1;

struct Fx {
    _tmp: tempfile::TempDir,
    _config: UserConfigRedirect,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn fx() -> Fx {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let root = tmp.path().canonicalize().expect("canonical");
    let repo = root.join("repo");
    let work = repo.join(".loom").join("work");
    let worktree = repo.join(".worktrees").join(STAGE);
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree");
    let stage = Stage {
        id: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        implementers: Implementers::new(vec![Implementer::Codex, Implementer::Claude]),
        ..Stage::default()
    };
    Fx {
        _tmp: tmp,
        _config: redirect_user_config(root.join("config.toml")),
        work,
        worktree,
        stage,
    }
}

impl Fx {
    fn brief(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.worktree.join(name);
        fs::write(&path, contents).expect("brief");
        path
    }

    fn read(&self, path: &Path, contents: &[u8]) -> Result<(PathBuf, Vec<u8>), String> {
        read_worktree_brief(&self.work, &self.stage, path, &sha256_hex(contents))
    }

    fn read_refused(&self, path: &Path, contents: &[u8]) -> String {
        self.read(path, contents).expect_err("expected a refusal")
    }

    fn create(&self, unit: &str, provider: Provider, model: &str, effort: &str) -> String {
        let start = UnitStart {
            unit_id: unit.to_string(),
            provider,
            model: model.to_string(),
            effort: effort.to_string(),
            brief: BRIEF.to_vec(),
            shown_brief_path: self.worktree.join("brief.md"),
            owner_session_id: "session-lead".to_string(),
        };
        match admit_unit(&self.work, &self.stage, &start) {
            Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
            other => panic!("{unit}: {other:?}"),
        }
    }

    fn admitted(&self, unit: &str) -> String {
        self.create(unit, Provider::Codex, "gpt-6.1-terra", "xhigh")
    }

    fn end(&self, invocation_id: &str, release: NativeEvent) {
        let dir = store::invocation_dir(&self.work, STAGE, invocation_id);
        let mut log = EventLog::open(&dir).expect("log");
        let outcome = Outcome::Succeeded;
        let reason = "done".to_string();
        log.append(NativeEvent::Terminal { outcome, reason })
            .expect("terminal");
        log.append(release).expect("ownership");
    }
}

fn released() -> NativeEvent {
    NativeEvent::OwnershipReleased {
        by: "supervisor".to_string(),
    }
}

#[test]
fn a_contained_brief_is_read_with_the_canonical_worktree() {
    let fx = fx();
    let path = fx.brief("brief.md", BRIEF);
    let root = fx.worktree.canonicalize().expect("canonical worktree");
    assert_eq!(fx.read(&path, BRIEF), Ok((root, BRIEF.to_vec())));
}

#[test]
fn brief_outside_worktree_or_relative_is_refused() {
    let fx = fx();
    let outside = tempfile::TempDir::new().expect("outside");
    let path = outside
        .path()
        .canonicalize()
        .expect("canonical")
        .join("b.md");
    fs::write(&path, BRIEF).expect("outside brief");
    let text = fx.read_refused(&path, BRIEF);
    assert!(text.starts_with("the brief must be inside"), "{text}");
    let dotted = fx.worktree.join("..").join("escape.md");
    fs::write(&dotted, BRIEF).expect("dotted brief");
    fx.read_refused(&dotted, BRIEF);
    fx.read_refused(Path::new("brief.md"), BRIEF);
}

#[test]
fn brief_symlink_is_refused() {
    let fx = fx();
    let outside = tempfile::TempDir::new().expect("outside");
    let target = outside.path().join("host.md");
    fs::write(&target, BRIEF).expect("host file");
    let link = fx.worktree.join("brief.md");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    fx.read_refused(&link, BRIEF);
}

#[test]
fn symlinked_parent_directory_is_refused() {
    let fx = fx();
    let outside = tempfile::TempDir::new().expect("outside");
    fs::write(outside.path().join("b.md"), BRIEF).expect("host file");
    std::os::unix::fs::symlink(outside.path(), fx.worktree.join("link")).expect("symlink");
    let path = fx.worktree.join("link").join("b.md");
    fx.read_refused(&path, BRIEF);
}

#[test]
fn hard_linked_brief_is_refused() {
    let fx = fx();
    let original = fx.brief("original.md", BRIEF);
    let link = fx.worktree.join("brief.md");
    fs::hard_link(&original, &link).expect("hard link");
    fx.read_refused(&link, BRIEF);
}

#[test]
fn oversized_brief_is_refused() {
    let fx = fx();
    let big = vec![b'a'; MAX_BRIEF_BYTES_PLUS_ONE];
    let path = fx.brief("big.md", &big);
    let text = fx.read_refused(&path, &big);
    assert!(text.starts_with("the brief cannot be read"), "{text}");
}

#[test]
fn non_utf8_brief_is_refused() {
    let fx = fx();
    let bytes = [0xff, 0xfe, b'\n'];
    let path = fx.brief("bin.md", &bytes);
    let text = fx.read_refused(&path, &bytes);
    assert_eq!(text, "the brief is not valid UTF-8");
}

#[test]
fn wrong_sha_is_refused() {
    let fx = fx();
    let path = fx.brief("brief.md", BRIEF);
    let text = fx.read_refused(&path, b"other");
    assert_eq!(text, "brief_sha256 does not match the brief file");
}

fn message(unit: &str, invocation_id: &str, text: &str) -> MessageRequest {
    MessageRequest {
        provider: Provider::Codex,
        unit_id: unit.to_string(),
        invocation_id: invocation_id.to_string(),
        message_id: "m1".to_string(),
        delivery: Delivery::Steer,
        text: text.to_string(),
    }
}

#[test]
fn message_is_stored_once() {
    let fx = fx();
    let id = fx.admitted("unit-a");
    let note = format!("message m1 accepted for {id}");
    let first = accept_message(&fx.work, STAGE, &message("unit-a", &id, "hello"));
    assert_eq!(first, Ok(note.clone()));
    let again = accept_message(&fx.work, STAGE, &message("unit-a", &id, "hello"));
    assert_eq!(again, Ok(note));
    let changed = accept_message(&fx.work, STAGE, &message("unit-a", &id, "other"));
    let text = changed.expect_err("conflicting text");
    assert_eq!(text, "message id 'm1' was already used for different text");
    let dir = store::invocation_dir(&fx.work, STAGE, &id);
    assert_eq!(read_messages(&dir).expect("messages").len(), 1);
}

#[test]
fn message_to_a_terminal_invocation_is_refused() {
    let fx = fx();
    let id = fx.admitted("unit-a");
    fx.end(&id, released());
    let text = accept_message(&fx.work, STAGE, &message("unit-a", &id, "hello"))
        .expect_err("terminal invocation");
    assert_eq!(
        text,
        format!("{id} is not the running invocation of unit-a")
    );
    let empty = accept_message(&fx.work, STAGE, &message("unit-a", &id, ""));
    assert_eq!(empty, Err("the message text is empty".to_string()));
}

fn cancel(invocation_id: Option<&str>) -> CancelRequestIn {
    CancelRequestIn {
        provider: Provider::Codex,
        unit_id: "unit-a".to_string(),
        invocation_id: invocation_id.map(str::to_string),
        reason: "  wrong brief  ".to_string(),
    }
}

#[test]
fn cancel_without_invocation_targets_the_newest() {
    let fx = fx();
    let old = fx.admitted("unit-a");
    fx.end(&old, released());
    let newest = fx.admitted("unit-a");
    let note = accept_cancel(&fx.work, STAGE, &cancel(None), "operator");
    assert_eq!(note, Ok(format!("cancel requested for {newest}")));
    let dir = store::invocation_dir(&fx.work, STAGE, &newest);
    let stored = read_cancel(&dir).expect("cancel").expect("cancel.json");
    assert_eq!(
        (stored.reason.as_str(), stored.by.as_str()),
        ("wrong brief", "operator")
    );
    let again = accept_cancel(&fx.work, STAGE, &cancel(Some(&newest)), "lead");
    assert!(again.is_ok(), "{again:?}");
    let old_dir = store::invocation_dir(&fx.work, STAGE, &old);
    assert!(read_cancel(&old_dir).expect("old cancel").is_none());
    fx.end(&newest, released());
    let none = accept_cancel(&fx.work, STAGE, &cancel(None), "operator");
    assert_eq!(
        none,
        Err("unit unit-a has no running native worker".to_string())
    );
}

#[test]
fn cancel_with_wrong_invocation_names_it() {
    let fx = fx();
    fx.admitted("unit-a");
    let wrong = crate::native_worker::ids::mint_invocation_id().expect("id");
    let text = accept_cancel(&fx.work, STAGE, &cancel(Some(&wrong)), "lead")
        .expect_err("wrong invocation");
    assert_eq!(
        text,
        format!("{wrong} is not the running invocation of unit-a")
    );
    let mut blank = cancel(None);
    blank.reason = "   ".to_string();
    let text = accept_cancel(&fx.work, STAGE, &blank, "lead").expect_err("blank reason");
    assert_eq!(text, "the cancel reason is empty");
}

#[test]
fn admission_accepts_every_loom_stage_id_shape() {
    for stage_id in ["s".repeat(70), "x_1".to_string()] {
        let mut fx = fx();
        fx.stage.id = stage_id.clone();
        fx.admitted("unit-a");
        assert_eq!(
            index::stage_units(&fx.work, &stage_id).len(),
            1,
            "{stage_id}"
        );
    }
}

fn agy_fx() -> Fx {
    let mut fx = fx();
    fx.stage.implementers = Implementers::new(vec![Implementer::Agy, Implementer::Codex]);
    fx
}

fn admitted_agy(fx: &Fx, unit: &str) -> String {
    fx.create(unit, Provider::Agy, "gemini-helium", "high")
}

fn nothing_written(fx: &Fx, invocation_id: &str) {
    let dir = store::invocation_dir(&fx.work, STAGE, invocation_id);
    assert!(read_messages(&dir).expect("messages").is_empty());
    assert!(read_cancel(&dir).expect("cancel").is_none());
}

#[test]
fn message_with_the_wrong_provider_is_refused_and_writes_nothing() {
    let fx = agy_fx();
    let agy = admitted_agy(&fx, "unit-a");
    let codex = fx.admitted("unit-c");
    for (unit, id, wrong, right) in [
        ("unit-a", &agy, Provider::Codex, "agy:unit-a"),
        ("unit-c", &codex, Provider::Agy, "codex:unit-c"),
    ] {
        let mut request = message(unit, id, "hello");
        request.provider = wrong;
        let text = accept_message(&fx.work, STAGE, &request).expect_err("mismatch");
        assert!(text.contains(&format!("use --worker {right}")), "{text}");
        nothing_written(&fx, id);
        request.provider = if wrong == Provider::Codex {
            Provider::Agy
        } else {
            Provider::Codex
        };
        accept_message(&fx.work, STAGE, &request).expect("right provider");
        let dir = store::invocation_dir(&fx.work, STAGE, id);
        assert_eq!(read_messages(&dir).expect("messages").len(), 1);
    }
}

#[test]
fn cancel_with_the_wrong_provider_is_refused_and_writes_nothing() {
    let fx = agy_fx();
    let agy = admitted_agy(&fx, "unit-a");
    let codex = fx.admitted("unit-c");
    for (unit, id, wrong, right) in [
        ("unit-a", &agy, Provider::Codex, "agy:unit-a"),
        ("unit-c", &codex, Provider::Agy, "codex:unit-c"),
    ] {
        for invocation in [Some(id.as_str()), None] {
            let mut request = cancel(invocation);
            request.unit_id = unit.to_string();
            request.provider = wrong;
            let text = accept_cancel(&fx.work, STAGE, &request, "lead").expect_err("mismatch");
            assert!(text.contains(&format!("use --worker {right}")), "{text}");
            nothing_written(&fx, id);
        }
    }
}

#[test]
fn message_and_cancel_reach_the_running_record_behind_a_newer_ended_one() {
    let fx = agy_fx();
    let first = fx.admitted("unit-b");
    let mut ended =
        store::read_manifest(&store::invocation_dir(&fx.work, STAGE, &first)).expect("manifest");
    ended.unit_id = "unit-a".to_string();
    ended.invocation_id = crate::native_worker::ids::mint_invocation_id().expect("id");
    ended.created_at = chrono::Utc::now() + chrono::Duration::seconds(60);
    store::create_invocation(&fx.work, &ended, BRIEF).expect("ended record");
    fx.end(&ended.invocation_id, released());
    let agy = admitted_agy(&fx, "unit-a");

    let mut sent = message("unit-a", &agy, "hello");
    sent.provider = Provider::Agy;
    accept_message(&fx.work, STAGE, &sent).expect("message");
    for invocation in [Some(agy.as_str()), None] {
        let mut request = cancel(invocation);
        request.provider = Provider::Agy;
        let note = accept_cancel(&fx.work, STAGE, &request, "lead");
        assert_eq!(note, Ok(format!("cancel requested for {agy}")));
    }
    nothing_written(&fx, &ended.invocation_id);
}

#[test]
fn a_corrupt_sibling_record_stops_neither_message_nor_cancel() {
    let fx = fx();
    let live = fx.admitted("unit-a");
    let sibling = fx.admitted("unit-b");
    let dir = store::invocation_dir(&fx.work, STAGE, &sibling);
    fs::write(dir.join("manifest.json"), b"{").expect("damage");

    accept_message(&fx.work, STAGE, &message("unit-a", &live, "hello")).expect("message");
    let note = accept_cancel(&fx.work, STAGE, &cancel(None), "lead");
    assert_eq!(note, Ok(format!("cancel requested for {live}")));
}
