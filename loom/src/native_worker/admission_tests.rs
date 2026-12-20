//! Admission tests: every check of `admit_start`, the contract cases restated,
//! and `accept_message` / `accept_cancel`. Layout as in the contract file:
//! `<tmp>/repo/.loom/work` is the work dir, `<tmp>/repo/.worktrees/<stage>`
//! the stage worktree.

use crate::native_worker::model::Provider;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::models::stage::{Implementer, Implementers};
use crate::native_worker::model::{
    Delivery, NativeEvent, Outcome, MAX_PREDECESSORS, MAX_QUEUED_PER_STAGE,
};
use crate::native_worker::store::{read_cancel, read_messages, EventLog};
use crate::utils::sha256_hex;

const STAGE: &str = "admission-unit";
const BRIEF: &[u8] = b"Implement the parser.\n";
const MAX_BRIEF_BYTES_PLUS_ONE: usize = crate::native_worker::model::MAX_BRIEF_BYTES as usize + 1;

struct Fx {
    _tmp: tempfile::TempDir,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn fx() -> Fx {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let repo = tmp.path().canonicalize().expect("canonical").join("repo");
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
        work,
        worktree,
        stage,
    }
}

fn request(unit: &str, path: &Path, contents: &[u8], model: &str) -> StartRequest {
    StartRequest {
        provider: Provider::Codex,
        unit_id: unit.to_string(),
        brief_path: path.to_path_buf(),
        brief_sha256: sha256_hex(contents),
        model: model.to_string(),
        effort: "xhigh".to_string(),
        after: Vec::new(),
    }
}

impl Fx {
    fn brief(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.worktree.join(name);
        fs::write(&path, contents).expect("brief");
        path
    }

    fn start(&self, unit: &str, model: &str) -> StartRequest {
        request(unit, &self.brief("brief.md", BRIEF), BRIEF, model)
    }

    fn admit(&self, request: &StartRequest) -> Result<AdmissionOutcome, String> {
        admit_start(&self.work, &self.stage, "session-lead", request)
    }

    fn admitted(&self, unit: &str) -> String {
        match self.admit(&self.start(unit, "gpt-6.1-terra")) {
            Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
            other => panic!("{unit}: {other:?}"),
        }
    }

    fn refused(&self, request: &StartRequest) -> String {
        let text = self.admit(request).expect_err("expected a refusal");
        assert_eq!(self.count(), 0, "a refused start left a record: {text}");
        text
    }

    fn count(&self) -> usize {
        fs::read_dir(store::stage_dir(&self.work, STAGE)).map_or(0, |dir| dir.count())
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
fn repeated_start_returns_same_invocation_and_changed_request_is_refused() {
    let fx = fx();
    let first = fx.admitted("unit-a");
    let again = fx.admit(&fx.start("unit-a", "gpt-6.1-terra"));
    let expected = AdmissionOutcome::AlreadyAdmitted {
        invocation_id: first.clone(),
    };
    assert_eq!(again, Ok(expected));
    let text = fx
        .admit(&fx.start("unit-a", "gpt-6.2-sol"))
        .expect_err("changed request");
    assert!(text.contains(&first), "{text}");
    assert_eq!(fx.count(), 1);
}

#[test]
fn seventh_worker_is_refused_until_one_ends() {
    let fx = fx();
    let ids: Vec<String> = (1..=6).map(|n| fx.admitted(&format!("unit-{n}"))).collect();
    let seventh = fx.start("unit-7", "gpt-6.1-terra");
    let text = fx.admit(&seventh).expect_err("seventh");
    assert!(text.contains("already has 6 running"), "{text}");
    assert_eq!(fx.count(), 6);
    fx.end(&ids[0], released());
    assert!(matches!(
        fx.admit(&seventh),
        Ok(AdmissionOutcome::Admitted { .. })
    ));
}

#[test]
fn check_order_first_failure_wins() {
    let fx = fx();
    let missing = fx.worktree.join("absent.md");
    let text = fx.refused(&request("unit-a", &missing, BRIEF, "bogus-model"));
    assert!(
        text.starts_with("model 'bogus-model' is not one of"),
        "{text}"
    );
    let text = fx.refused(&request("unit-a", &missing, BRIEF, "gpt-6.1-terra"));
    assert_eq!(text, "the brief file does not exist");
}

#[test]
fn invalid_unit_id_is_refused() {
    let fx = fx();
    let path = fx.brief("brief.md", BRIEF);
    let text = fx.refused(&request("../x", &path, BRIEF, "gpt-6.1-terra"));
    assert!(text.starts_with("unit id '../x' is invalid"), "{text}");
}

#[test]
fn stage_without_codex_is_refused() {
    let mut fx = fx();
    fx.stage.implementers = Implementers::new(vec![Implementer::Claude]);
    let text = fx.refused(&fx.start("unit-a", "gpt-6.1-terra"));
    assert_eq!(
        text,
        format!("stage '{STAGE}' does not license the codex lane")
    );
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
    let text = fx.refused(&request("unit-a", &path, BRIEF, "gpt-6.1-terra"));
    assert!(text.starts_with("the brief must be inside"), "{text}");
    let dotted = fx.worktree.join("..").join("escape.md");
    fs::write(&dotted, BRIEF).expect("dotted brief");
    fx.refused(&request("unit-a", &dotted, BRIEF, "gpt-6.1-terra"));
    let relative = Path::new("brief.md");
    fx.refused(&request("unit-a", relative, BRIEF, "gpt-6.1-terra"));
}

#[test]
fn brief_symlink_is_refused() {
    let fx = fx();
    let outside = tempfile::TempDir::new().expect("outside");
    let target = outside.path().join("host.md");
    fs::write(&target, BRIEF).expect("host file");
    let link = fx.worktree.join("brief.md");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    fx.refused(&request("unit-a", &link, BRIEF, "gpt-6.1-terra"));
}

#[test]
fn symlinked_parent_directory_is_refused() {
    let fx = fx();
    let outside = tempfile::TempDir::new().expect("outside");
    fs::write(outside.path().join("b.md"), BRIEF).expect("host file");
    std::os::unix::fs::symlink(outside.path(), fx.worktree.join("link")).expect("symlink");
    let path = fx.worktree.join("link").join("b.md");
    fx.refused(&request("unit-a", &path, BRIEF, "gpt-6.1-terra"));
}

#[test]
fn hard_linked_brief_is_refused() {
    let fx = fx();
    let original = fx.brief("original.md", BRIEF);
    let link = fx.worktree.join("brief.md");
    fs::hard_link(&original, &link).expect("hard link");
    fx.refused(&request("unit-a", &link, BRIEF, "gpt-6.1-terra"));
}

#[test]
fn oversized_brief_is_refused() {
    let fx = fx();
    let big = vec![b'a'; MAX_BRIEF_BYTES_PLUS_ONE];
    let path = fx.brief("big.md", &big);
    let text = fx.refused(&request("unit-a", &path, &big, "gpt-6.1-terra"));
    assert!(text.starts_with("the brief cannot be read"), "{text}");
}

#[test]
fn non_utf8_brief_is_refused() {
    let fx = fx();
    let bytes = [0xff, 0xfe, b'\n'];
    let path = fx.brief("bin.md", &bytes);
    let text = fx.refused(&request("unit-a", &path, &bytes, "gpt-6.1-terra"));
    assert_eq!(text, "the brief is not valid UTF-8");
}

#[test]
fn wrong_sha_is_refused() {
    let fx = fx();
    let path = fx.brief("brief.md", BRIEF);
    let text = fx.refused(&request("unit-a", &path, b"other", "gpt-6.1-terra"));
    assert_eq!(text, "brief_sha256 does not match the brief file");
}

#[test]
fn admitted_manifest_names_the_canonical_worktree() {
    let fx = fx();
    let id = fx.admitted("unit-a");
    let dir = store::invocation_dir(&fx.work, STAGE, &id);
    let manifest = store::read_manifest(&dir).expect("manifest");
    assert_eq!(manifest.workspace_root, fx.worktree.canonicalize().unwrap());
    assert_eq!(manifest.deadline_secs, NATIVE_DEADLINE_SECS);
    assert_eq!(fs::read(dir.join("brief.md")).expect("brief copy"), BRIEF);
}

#[test]
fn unverified_stage_blocks_start() {
    let fx = fx();
    let id = fx.admitted("unit-a");
    let detail = "a namespace member remains".to_string();
    fx.end(&id, NativeEvent::OwnershipUnverified { detail });
    let text = fx
        .admit(&fx.start("unit-b", "gpt-6.1-terra"))
        .expect_err("unverified stage");
    assert!(text.contains("could not be proven stopped"), "{text}");
    assert!(text.contains(&id), "{text}");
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

fn chained(fx: &Fx, unit: &str, after: &[&str]) -> StartRequest {
    let mut request = fx.start(unit, "gpt-6.1-terra");
    request.after = after
        .iter()
        .map(|unit| match unit.contains(':') {
            true => unit.to_string(),
            false => format!("codex:{unit}"),
        })
        .collect();
    request
}

fn admitted_queued(fx: &Fx, unit: &str, after: &[&str]) -> String {
    match fx.admit(&chained(fx, unit, after)) {
        Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
        other => panic!("{unit}: {other:?}"),
    }
}

fn phase_of(fx: &Fx, unit: &str) -> Phase {
    index::unit_state(&fx.work, STAGE, unit)
        .expect("state")
        .expect("record")
        .phase
}

#[test]
fn start_after_unknown_unit_is_refused() {
    let fx = fx();
    let text = fx.refused(&chained(&fx, "unit-b", &["ghost"]));
    let expected = format!("--after codex:ghost names a unit never admitted in stage '{STAGE}'");
    assert_eq!(text, expected);
}

#[test]
fn a_predecessor_id_with_a_path_component_is_refused() {
    let fx = fx();
    let text = fx.refused(&chained(&fx, "unit-b", &["../unit-a"]));
    assert!(
        text.starts_with("--after id '../unit-a' is not a unit id"),
        "{text}"
    );
    assert!(
        !store::stage_dir(&fx.work, STAGE).exists(),
        "a directory was created"
    );
}

#[test]
fn start_after_other_session_unit_is_refused() {
    let fx = fx();
    let other = admit_start(
        &fx.work,
        &fx.stage,
        "session-other",
        &fx.start("unit-a", "gpt-6.1-terra"),
    );
    assert!(matches!(other, Ok(AdmissionOutcome::Admitted { .. })));
    let text = fx
        .admit(&chained(&fx, "unit-b", &["unit-a"]))
        .expect_err("other owner");
    assert_eq!(text, "--after codex:unit-a was admitted by another session");
}

#[test]
fn start_after_failed_unit_is_refused() {
    let fx = fx();
    let a = fx.admitted("unit-a");
    let dir = store::invocation_dir(&fx.work, STAGE, &a);
    let mut log = EventLog::open(&dir).expect("log");
    let (outcome, reason) = (Outcome::Failed, "broke".to_string());
    log.append(NativeEvent::Terminal { outcome, reason })
        .expect("terminal");
    log.append(released()).expect("release");
    let text = fx
        .admit(&chained(&fx, "unit-b", &["unit-a"]))
        .expect_err("failed");
    let expected = format!(
        "--after codex:unit-a ({a}) already ended failed; a unit queued after it could never start"
    );
    assert_eq!(text, expected);
}

#[test]
fn start_after_itself_or_twice_is_refused() {
    let fx = fx();
    fx.admitted("unit-a");
    let text = fx
        .admit(&chained(&fx, "unit-b", &["unit-b"]))
        .expect_err("self");
    assert_eq!(text, "--after codex:unit-b names the unit being started");
    let text = fx
        .admit(&chained(&fx, "unit-b", &["unit-a", "unit-a"]))
        .expect_err("twice");
    assert_eq!(text, "--after codex:unit-a is given twice");
}

#[test]
fn more_than_eight_predecessors_are_refused() {
    let fx = fx();
    let names: Vec<String> = (0..=MAX_PREDECESSORS).map(|n| format!("p-{n}")).collect();
    let after: Vec<&str> = names.iter().map(String::as_str).collect();
    let text = fx.refused(&chained(&fx, "unit-b", &after));
    assert_eq!(text, "at most 8 --after predecessors may be named");
}

#[test]
fn start_after_succeeded_unit_is_queued() {
    let fx = fx();
    let a = fx.admitted("unit-a");
    fx.end(&a, released());
    admitted_queued(&fx, "unit-b", &["unit-a"]);
    assert_eq!(phase_of(&fx, "unit-b"), Phase::Queued);
}

#[test]
fn queued_units_do_not_count_against_the_cap() {
    let fx = fx();
    for n in 1..=6 {
        fx.admitted(&format!("unit-{n}"));
    }
    admitted_queued(&fx, "unit-7", &["unit-1"]);
    assert_eq!(phase_of(&fx, "unit-7"), Phase::Queued);
    let text = fx
        .admit(&fx.start("unit-8", "gpt-6.1-terra"))
        .expect_err("eighth");
    assert!(text.contains("already has 6 running"), "{text}");
}

#[test]
fn thirty_third_queued_unit_is_refused() {
    let fx = fx();
    fx.admitted("unit-a");
    for n in 0..MAX_QUEUED_PER_STAGE {
        admitted_queued(&fx, &format!("q-{n}"), &["unit-a"]);
    }
    let text = fx
        .admit(&chained(&fx, "q-last", &["unit-a"]))
        .expect_err("full");
    let expected = format!(
        "stage '{STAGE}' already has 32 queued native workers; wait for one to start or cancel one"
    );
    assert_eq!(text, expected);
}

#[test]
fn identical_chained_start_is_already_admitted() {
    let fx = fx();
    fx.admitted("unit-a");
    fx.admitted("unit-c");
    let b = admitted_queued(&fx, "unit-b", &["unit-a", "unit-c"]);
    let again = fx.admit(&chained(&fx, "unit-b", &["unit-c", "unit-a"]));
    assert_eq!(
        again,
        Ok(AdmissionOutcome::AlreadyAdmitted {
            invocation_id: b.clone()
        })
    );
    let text = fx
        .admit(&chained(&fx, "unit-b", &["unit-a"]))
        .expect_err("different after");
    assert!(
        text.contains(&b) && text.contains("different request"),
        "{text}"
    );
}

#[test]
fn message_to_queued_unit_is_refused() {
    let fx = fx();
    fx.admitted("unit-a");
    let b = admitted_queued(&fx, "unit-b", &["unit-a"]);
    let text =
        accept_message(&fx.work, STAGE, &message("unit-b", &b, "hello")).expect_err("queued");
    let expected =
        format!("codex:unit-b ({b}) is queued after codex:unit-a; message it once it starts");
    assert_eq!(text, expected);
}

#[test]
fn cancel_of_queued_unit_writes_cancel_file() {
    let fx = fx();
    fx.admitted("unit-a");
    let b = admitted_queued(&fx, "unit-b", &["unit-a"]);
    let request = CancelRequestIn {
        provider: Provider::Codex,
        unit_id: "unit-b".to_string(),
        invocation_id: Some(b.clone()),
        reason: "not needed".to_string(),
    };
    accept_cancel(&fx.work, STAGE, &request, "session-lead").expect("cancel");
    let dir = store::invocation_dir(&fx.work, STAGE, &b);
    assert!(read_cancel(&dir).expect("read").is_some());
}

fn agy_fx() -> Fx {
    let mut fx = fx();
    fx.stage.implementers = Implementers::new(vec![Implementer::Agy, Implementer::Codex]);
    fx
}

fn agy_start(fx: &Fx, unit: &str, model: &str, effort: &str) -> StartRequest {
    let mut request = fx.start(unit, model);
    request.provider = Provider::Agy;
    request.effort = effort.to_string();
    request
}

fn admitted_agy(fx: &Fx, unit: &str) -> String {
    match fx.admit(&agy_start(fx, unit, "gemini-helium", "high")) {
        Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
        other => panic!("{unit}: {other:?}"),
    }
}

fn nothing_written(fx: &Fx, invocation_id: &str) {
    let dir = store::invocation_dir(&fx.work, STAGE, invocation_id);
    assert!(read_messages(&dir).expect("messages").is_empty());
    assert!(read_cancel(&dir).expect("cancel").is_none());
}

#[test]
fn each_provider_needs_its_own_lane() {
    let fx = fx();
    let text = fx.refused(&agy_start(&fx, "unit-a", "gemini-helium", "high"));
    assert_eq!(
        text,
        format!("stage '{STAGE}' does not license the agy lane")
    );
    let agy_only = {
        let mut fx = agy_fx();
        fx.stage.implementers = Implementers::new(vec![Implementer::Agy]);
        fx
    };
    let text = agy_only.refused(&agy_only.start("unit-a", "gpt-6.1-terra"));
    assert_eq!(
        text,
        format!("stage '{STAGE}' does not license the codex lane")
    );
}

#[test]
fn models_and_efforts_are_judged_by_the_provider() {
    let fx = agy_fx();
    let text = fx.refused(&agy_start(&fx, "unit-a", "gpt-6.1-terra", "high"));
    assert_eq!(
        text,
        "model 'gpt-6.1-terra' is not one of gemini-helium, gemini-4-neon, gemini-4-carbon"
    );
    let text = fx.refused(&agy_start(&fx, "unit-a", "gemini-4-carbon", "xhigh"));
    assert_eq!(text, "effort 'xhigh' is not one of low, medium, high");
    let mut codex = fx.start("unit-a", "gemini-helium");
    codex.effort = "high".to_string();
    let text = fx.refused(&codex);
    assert!(
        text.starts_with("model 'gemini-helium' is not one of"),
        "{text}"
    );
}

#[test]
fn agy_start_keeps_a_non_default_pair() {
    let fx = agy_fx();
    for (unit, model, effort) in [
        ("unit-a", "gemini-4-carbon", "low"),
        ("unit-b", "gemini-4-neon", "medium"),
    ] {
        let outcome = fx.admit(&agy_start(&fx, unit, model, effort));
        assert!(matches!(outcome, Ok(AdmissionOutcome::Admitted { .. })));
        let state = index::unit_state(&fx.work, STAGE, unit)
            .expect("state")
            .expect("record");
        let manifest = state.manifest;
        assert_eq!(
            (
                manifest.provider,
                manifest.model.as_str(),
                manifest.effort.as_str()
            ),
            (Provider::Agy, model, effort)
        );
    }
}

#[test]
fn a_unit_id_belongs_to_one_provider_running_or_ended() {
    let fx = agy_fx();
    let a = fx.admitted("unit-a");
    let text = fx
        .admit(&agy_start(&fx, "unit-a", "gemini-helium", "high"))
        .expect_err("other provider");
    assert_eq!(
        text,
        format!("unit 'unit-a' already belongs to provider codex in stage '{STAGE}'; a unit id belongs to one provider")
    );
    fx.end(&a, released());
    let text = fx
        .admit(&agy_start(&fx, "unit-a", "gemini-helium", "high"))
        .expect_err("ended record still binds the id");
    assert!(text.contains("already belongs to provider codex"), "{text}");
    assert_eq!(fx.count(), 1);
}

#[test]
fn an_identical_agy_request_returns_the_existing_invocation() {
    let fx = agy_fx();
    let id = admitted_agy(&fx, "unit-a");
    let again = fx.admit(&agy_start(&fx, "unit-a", "gemini-helium", "high"));
    assert_eq!(
        again,
        Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id: id })
    );
}

#[test]
fn capacity_counts_both_providers() {
    let fx = agy_fx();
    for n in 1..=5 {
        fx.admitted(&format!("codex-{n}"));
    }
    admitted_agy(&fx, "agy-1");
    for request in [
        fx.start("codex-7", "gpt-6.1-terra"),
        agy_start(&fx, "agy-7", "gemini-helium", "high"),
    ] {
        let text = fx.admit(&request).expect_err("seventh");
        assert!(
            text.contains("already has 6 running native workers"),
            "{text}"
        );
    }
}

#[test]
fn a_chained_agy_start_after_codex_names_the_predecessor_provider() {
    let fx = agy_fx();
    fx.admitted("unit-a");
    let mut request = agy_start(&fx, "unit-b", "gemini-helium", "high");
    request.after = vec!["codex:unit-a".to_string()];
    let Ok(AdmissionOutcome::Admitted { invocation_id: b }) = fx.admit(&request) else {
        panic!("not admitted");
    };
    let state = index::unit_state(&fx.work, STAGE, "unit-b")
        .expect("state")
        .expect("record");
    assert_eq!(state.phase, Phase::Queued);
    assert_eq!(state.after.len(), 1);
    assert_eq!(state.after[0].provider, Provider::Codex);
    let mut message = message("unit-b", &b, "hello");
    message.provider = Provider::Agy;
    let text = accept_message(&fx.work, STAGE, &message).expect_err("queued");
    assert_eq!(
        text,
        format!("agy:unit-b ({b}) is queued after codex:unit-a; message it once it starts")
    );
}

#[test]
fn an_after_selector_is_judged_by_the_daemon_alone() {
    let fx = agy_fx();
    fx.admitted("unit-a");
    let mut request = agy_start(&fx, "unit-b", "gemini-helium", "high");
    request.after = vec!["agy:unit-a".to_string()];
    let text = fx.admit(&request).expect_err("wrong provider");
    assert_eq!(
        text,
        "--after agy:unit-a does not match the unit's provider; use codex:unit-a"
    );
    request.after = vec!["unit-a".to_string()];
    let text = fx.admit(&request).expect_err("no prefix");
    assert_eq!(
        text,
        "--after must be codex:<unit-id> or agy:<unit-id>, got 'unit-a'"
    );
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
fn wrong_provider_message_to_a_queued_unit_names_the_provider() {
    let fx = agy_fx();
    fx.admitted("unit-a");
    let b = admitted_queued(&fx, "unit-b", &["unit-a"]);
    let mut request = message("unit-b", &b, "hello");
    request.provider = Provider::Agy;
    let text = accept_message(&fx.work, STAGE, &request).expect_err("mismatch wins");
    assert!(text.contains("use --worker codex:unit-b"), "{text}");
    assert!(!text.contains("is queued after"), "{text}");
}
