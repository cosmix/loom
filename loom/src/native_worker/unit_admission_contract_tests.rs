//! Contracts of stage native-lane for `admit_unit`: the brief is copied from
//! outside the worktree into the record, a unit ended and released on one
//! provider may run on another, a unit still held by its provider is refused,
//! ids, models and the stage licence are checked before a record exists, an
//! unverified unit blocks the next one, and one stage admits seven
//! units at once.
//!
//! Layout every admission test uses: `<tmp>/repo` is the repository root,
//! `<tmp>/repo/.loom/work` the `work_dir`, and `<tmp>/repo/.worktrees/<stage>`
//! the stage worktree. The shown brief path sits under `<worktree>/doc` and is
//! never written, so admission must not create it. Records live under
//! `<work_dir>/native-workers/<stage>/<invocation>/`.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use super::admission::{admit_unit, AdmissionOutcome, UnitStart};
use super::index::unit_state;
use super::model::{NativeEvent, Outcome, Ownership, Phase, Provider};
use super::store::{invocation_dir, read_manifest, stage_dir, EventLog};
use crate::models::stage::{Implementer, Implementers, Stage, StageStatus};
use crate::user_config::{redirect_user_config, UserConfigRedirect};
use crate::utils::sha256_hex;

const STAGE: &str = "native-unit-contract";
const OWNER: &str = "session-lead";
const BRIEF: &[u8] = b"Implement the unit queue.\n";
const SHOWN_BRIEF: &str = "unit-brief.md";
const CODEX_MODEL: &str = "gpt-6.1-terra";
const AGY_MODEL: &str = "gemini-helium";
const EFFORT: &str = "high";

struct Fixture {
    _config: UserConfigRedirect,
    _tmp: tempfile::TempDir,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn fixture(implementers: Vec<Implementer>) -> Fixture {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let root = tmp.path().canonicalize().expect("canonical temp dir");
    let repo = root.join("repo");
    let work = repo.join(".loom").join("work");
    let worktree = repo.join(".worktrees").join(STAGE);
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree");
    let config = redirect_user_config(root.join("config.toml"));
    let stage = Stage {
        id: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        status: StageStatus::Executing,
        implementers: Implementers::new(implementers),
        ..Stage::default()
    };
    Fixture {
        _config: config,
        _tmp: tmp,
        work,
        worktree,
        stage,
    }
}

fn admitted(result: Result<AdmissionOutcome, String>, what: &str) -> String {
    match result {
        Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
        Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id }) => {
            panic!("{what}: AlreadyAdmitted {invocation_id}, expected Admitted")
        }
        Err(text) => panic!("{what}: refused: {text}"),
    }
}

fn refused(result: Result<AdmissionOutcome, String>, what: &str) -> String {
    match result {
        Ok(AdmissionOutcome::Admitted { invocation_id })
        | Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id }) => {
            panic!("{what}: accepted as {invocation_id}, expected a refusal")
        }
        Err(text) => text,
    }
}

fn refused_without_record(fx: &Fixture, unit: &UnitStart, what: &str) {
    refused(fx.admit(unit), what);
    assert!(
        fx.invocations().is_empty(),
        "{what}: a refused start must create no record, found {:?}",
        fx.invocations()
    );
}

impl Fixture {
    fn shown_path(&self) -> PathBuf {
        self.worktree.join("doc").join(SHOWN_BRIEF)
    }

    fn unit(&self, id: &str, provider: Provider, model: &str, effort: &str) -> UnitStart {
        UnitStart {
            unit_id: id.to_string(),
            provider,
            model: model.to_string(),
            effort: effort.to_string(),
            brief: BRIEF.to_vec(),
            shown_brief_path: self.shown_path(),
            owner_session_id: OWNER.to_string(),
        }
    }

    fn codex(&self, id: &str) -> UnitStart {
        self.unit(id, Provider::Codex, CODEX_MODEL, EFFORT)
    }

    fn agy(&self, id: &str) -> UnitStart {
        self.unit(id, Provider::Agy, AGY_MODEL, EFFORT)
    }

    fn admit(&self, unit: &UnitStart) -> Result<AdmissionOutcome, String> {
        admit_unit(&self.work, &self.stage, unit)
    }

    /// Names of the invocation directories of the stage, sorted; none when the
    /// stage directory was never created.
    fn invocations(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(stage_dir(&self.work, STAGE)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| {
                entry
                    .expect("dir entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    fn append(&self, invocation_id: &str, events: Vec<NativeEvent>) {
        let dir = invocation_dir(&self.work, STAGE, invocation_id);
        let mut log = EventLog::open(&dir).expect("event log");
        for event in events {
            log.append(event).expect("append event");
        }
    }
}

#[test]
fn admit_unit_takes_a_brief_from_outside_the_worktree() {
    let fx = fixture(vec![Implementer::Codex, Implementer::Claude]);
    let shown = fx.shown_path();
    assert!(
        !shown.exists(),
        "the shown brief path must not exist before admission: {}",
        shown.display()
    );
    let id = admitted(fx.admit(&fx.codex("u1")), "admit u1 on codex");
    let dir = invocation_dir(&fx.work, STAGE, &id);
    let copy = fs::read(dir.join("brief.md")).expect("record brief.md");
    assert_eq!(copy, BRIEF, "brief.md must hold the brief bytes exactly");
    let manifest = read_manifest(&dir).expect("record manifest");
    assert_eq!(
        manifest.brief_path, shown,
        "manifest brief_path must be the shown path"
    );
    assert_eq!(
        manifest.brief_sha256,
        sha256_hex(BRIEF),
        "manifest brief_sha256 must hash the brief bytes"
    );
    assert_eq!(
        manifest.owner_session_id, OWNER,
        "manifest owner_session_id must be the owner of the start"
    );
    assert!(
        !shown.exists(),
        "admission must not write the shown brief path: {}",
        shown.display()
    );
}

#[test]
fn a_unit_failed_and_released_on_codex_is_admitted_on_agy() {
    let fx = fixture(vec![
        Implementer::Codex,
        Implementer::Agy,
        Implementer::Claude,
    ]);
    let first = admitted(fx.admit(&fx.codex("u1")), "admit u1 on codex");
    fx.append(
        &first,
        vec![
            NativeEvent::Terminal {
                outcome: Outcome::Failed,
                reason: "worker exited with an error".into(),
            },
            NativeEvent::OwnershipReleased {
                by: "supervisor".into(),
            },
        ],
    );
    let second = admitted(
        fx.admit(&fx.agy("u1")),
        "admit u1 on agy after codex failed and released it",
    );
    assert_ne!(
        second, first,
        "the agy start must create a new record, not reuse the codex one"
    );
    assert_eq!(
        fx.invocations().len(),
        2,
        "two records expected for u1, found {:?}",
        fx.invocations()
    );
    let manifest =
        read_manifest(&invocation_dir(&fx.work, STAGE, &second)).expect("agy record manifest");
    assert_eq!(
        manifest.provider,
        Provider::Agy,
        "the new record must name the agy provider"
    );
}

#[test]
fn a_unit_held_on_another_provider_is_refused() {
    let fx = fixture(vec![
        Implementer::Codex,
        Implementer::Agy,
        Implementer::Claude,
    ]);
    let first = admitted(fx.admit(&fx.codex("u1")), "admit u1 on codex");
    fx.append(
        &first,
        vec![NativeEvent::Terminal {
            outcome: Outcome::Failed,
            reason: "worker exited with an error".into(),
        }],
    );
    let state = unit_state(&fx.work, STAGE, "u1")
        .expect("unit state read")
        .expect("u1 must have a state");
    assert_eq!(
        state.phase,
        Phase::Terminal,
        "u1 must read as terminal after a failed record"
    );
    assert_eq!(
        state.ownership,
        Ownership::Held,
        "u1 must read as held by codex until it is released"
    );
    refused(
        fx.admit(&fx.agy("u1")),
        "admit u1 on agy while codex holds it",
    );
    assert_eq!(
        fx.invocations(),
        vec![first.clone()],
        "a refused agy start must leave only the codex record"
    );
    fx.append(
        &first,
        vec![NativeEvent::OwnershipReleased {
            by: "supervisor".into(),
        }],
    );
    admitted(
        fx.admit(&fx.agy("u1")),
        "positive control: u1 on agy once codex released it",
    );
}

#[test]
fn admit_unit_refuses_ids_models_licence_and_unverified() {
    let fx = fixture(vec![Implementer::Codex, Implementer::Agy]);
    let bad_id = fx.codex("a/b");
    refused_without_record(&fx, &bad_id, "unit id a/b");
    let bad_model = fx.unit("b", Provider::Agy, CODEX_MODEL, EFFORT);
    refused_without_record(&fx, &bad_model, "codex model on agy");

    let claude_only = fixture(vec![Implementer::Claude]);
    let unlicensed = claude_only.codex("c");
    refused_without_record(
        &claude_only,
        &unlicensed,
        "codex unit on a Claude-only stage",
    );

    let unverified = fixture(vec![Implementer::Codex]);
    let first = admitted(unverified.admit(&unverified.codex("u1")), "admit u1");
    unverified.append(
        &first,
        vec![
            NativeEvent::Terminal {
                outcome: Outcome::Failed,
                reason: "worker exited with an error".into(),
            },
            NativeEvent::OwnershipUnverified {
                detail: "owner process could not be checked".into(),
            },
        ],
    );
    refused(
        unverified.admit(&unverified.codex("u2")),
        "u2 while u1 is unverified",
    );
    assert_eq!(
        unverified.invocations(),
        vec![first],
        "a refused u2 must leave only the u1 record"
    );

    admitted(fx.admit(&fx.codex("a")), "positive control: codex unit a");
    admitted(fx.admit(&fx.agy("b")), "positive control: agy unit b");
}

#[test]
fn seven_units_of_one_stage_are_admitted() {
    let fx = fixture(vec![Implementer::Codex, Implementer::Claude]);
    let mut ids = BTreeSet::new();
    for n in 1..=7 {
        let unit = fx.codex(&format!("u{n}"));
        ids.insert(admitted(fx.admit(&unit), &format!("admit u{n} on codex")));
    }
    assert_eq!(
        ids.len(),
        7,
        "seven admitted units must have seven distinct records"
    );
    assert_eq!(
        fx.invocations().len(),
        7,
        "the stage directory must hold seven records, found {:?}",
        fx.invocations()
    );
}
