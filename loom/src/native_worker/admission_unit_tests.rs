//! Tests of admit_unit (stage native-lane).

use std::fs;

use chrono::Duration;

use super::*;
use crate::models::stage::{Implementer, Implementers};
use crate::native_worker::model::{NativeEvent, Outcome};
use crate::native_worker::store::EventLog;
use crate::native_worker::subagent_gate::launch_decision;
use crate::user_config::{redirect_user_config, UserConfigRedirect};

const STAGE: &str = "admission-unit";
const BRIEF: &[u8] = b"Implement the parser.\n";
const TERRA: &str = "gpt-6.1-terra";
const SOL: &str = "gpt-6.2-sol";

struct Fx {
    _config: UserConfigRedirect,
    _tmp: tempfile::TempDir,
    root: PathBuf,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

/// `<tmp>/repo/.loom/work` is the work dir, `<tmp>/repo/.worktrees/<stage>` the
/// stage worktree; the user config is redirected under `<tmp>`.
fn fx(implementers: &[Implementer]) -> Fx {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let root = tmp.path().canonicalize().expect("canonical");
    let repo = root.join("repo");
    let work = repo.join(".loom").join("work");
    let worktree = repo.join(".worktrees").join(STAGE);
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree");
    Fx {
        _config: redirect_user_config(root.join("config.toml")),
        _tmp: tmp,
        root,
        work,
        worktree,
        stage: Stage {
            id: STAGE.to_string(),
            worktree: Some(STAGE.to_string()),
            implementers: Implementers::new(implementers.to_vec()),
            ..Stage::default()
        },
    }
}

fn both() -> Fx {
    fx(&[Implementer::Codex, Implementer::Agy])
}

impl Fx {
    fn unit(
        &self,
        id: &str,
        provider: Provider,
        model: &str,
        effort: &str,
        brief: &[u8],
    ) -> UnitStart {
        UnitStart {
            unit_id: id.to_string(),
            provider,
            model: model.to_string(),
            effort: effort.to_string(),
            brief: brief.to_vec(),
            shown_brief_path: self.root.join("attempts").join(format!("{id}.md")),
            owner_session_id: "session-lead".to_string(),
        }
    }

    fn codex(&self, id: &str, model: &str) -> UnitStart {
        self.unit(id, Provider::Codex, model, "high", BRIEF)
    }

    fn agy(&self, id: &str) -> UnitStart {
        self.unit(id, Provider::Agy, "gemini-helium", "high", BRIEF)
    }

    fn admit(&self, unit: &UnitStart) -> Result<AdmissionOutcome, String> {
        admit_unit(&self.work, &self.stage, unit)
    }

    fn admitted(&self, unit: &UnitStart) -> String {
        match self.admit(unit) {
            Ok(AdmissionOutcome::Admitted { invocation_id }) => invocation_id,
            other => panic!("{}: {other:?}", unit.unit_id),
        }
    }

    /// The refusal of `unit`, which must leave the records as they were.
    fn refused(&self, unit: &UnitStart) -> String {
        let before = self.count();
        let text = self.admit(unit).expect_err("expected a refusal");
        assert_eq!(self.count(), before, "a refusal wrote a record: {text}");
        text
    }

    fn count(&self) -> usize {
        fs::read_dir(store::stage_dir(&self.work, STAGE)).map_or(0, |dir| dir.count())
    }

    fn dir(&self, invocation_id: &str) -> PathBuf {
        store::invocation_dir(&self.work, STAGE, invocation_id)
    }

    fn manifest(&self, invocation_id: &str) -> NativeManifest {
        store::read_manifest(&self.dir(invocation_id)).expect("manifest")
    }

    fn append(&self, invocation_id: &str, events: Vec<NativeEvent>) {
        let mut log = EventLog::open(&self.dir(invocation_id)).expect("log");
        for event in events {
            log.append(event).expect("append");
        }
    }

    fn end(&self, invocation_id: &str, release: NativeEvent) {
        self.append(invocation_id, vec![failed(), release]);
    }

    /// Ended, its processes not yet released.
    fn end_held(&self, invocation_id: &str) {
        self.append(invocation_id, vec![failed()]);
    }
}

fn failed() -> NativeEvent {
    NativeEvent::Terminal {
        outcome: Outcome::Failed,
        reason: "the build failed".to_string(),
    }
}

fn released() -> NativeEvent {
    NativeEvent::OwnershipReleased {
        by: "supervisor".to_string(),
    }
}

#[test]
fn a_brief_from_outside_the_worktree_is_admitted() {
    let fx = both();
    let bytes = "Second attempt: r\u{e9}sum\u{e9} of the first.\n".as_bytes();
    let unit = fx.unit("unit-a", Provider::Codex, TERRA, "high", bytes);
    assert!(!unit.shown_brief_path.exists());
    let id = fx.admitted(&unit);
    let copy = fs::read(fx.dir(&id).join("brief.md")).expect("brief copy");
    assert_eq!(copy, bytes);
}

#[test]
fn a_unit_admitted_while_the_gate_answers_off_records_the_reason() {
    let fx = both();
    let manifest = fx.manifest(&fx.admitted(&fx.codex("unit-a", TERRA)));
    let launch = launch_decision(Provider::Codex);
    assert!(!launch.on);
    assert_eq!(manifest.subagents, launch.on);
    assert_eq!(manifest.subagents_off, launch.off_reason);
}

#[test]
fn the_manifest_records_the_unit() {
    let fx = both();
    let unit = fx.unit("unit-a", Provider::Agy, "gemini-4-neon", "medium", BRIEF);
    let id = fx.admitted(&unit);
    let manifest = fx.manifest(&id);
    assert_eq!(manifest.stage_id, STAGE);
    assert_eq!(manifest.unit_id, "unit-a");
    assert_eq!(manifest.invocation_id, id);
    assert_eq!(manifest.workspace_root, fx.worktree.canonicalize().unwrap());
    assert_eq!(manifest.brief_path, unit.shown_brief_path);
    assert_eq!(manifest.brief_sha256, sha256_hex(BRIEF));
    assert_eq!(manifest.owner_session_id, "session-lead");
    assert_eq!(manifest.model, "gemini-4-neon");
    assert_eq!(manifest.effort, "medium");
    assert_eq!(manifest.provider, Provider::Agy);
    assert_eq!(manifest.deadline_secs, NATIVE_DEADLINE_SECS);
}

#[test]
fn an_identical_unit_is_already_admitted_and_a_changed_one_refused() {
    let fx = both();
    let unit = fx.codex("unit-a", TERRA);
    let id = fx.admitted(&unit);
    let again = AdmissionOutcome::AlreadyAdmitted {
        invocation_id: id.clone(),
    };
    assert_eq!(fx.admit(&unit), Ok(again));
    let other_brief = fx.unit("unit-a", Provider::Codex, TERRA, "high", b"Other.\n");
    for changed in [fx.codex("unit-a", SOL), other_brief] {
        assert_eq!(
            fx.refused(&changed),
            format!("unit unit-a is already running as {id} with a different request")
        );
    }
    assert_eq!(fx.count(), 1);
}

#[test]
fn a_running_unit_older_by_the_clock_than_an_ended_one_keeps_its_invocation() {
    let fx = both();
    let unit = fx.codex("unit-a", TERRA);
    let mut ended = fx.manifest(&fx.admitted(&fx.codex("unit-b", TERRA)));
    ended.unit_id = "unit-a".to_string();
    ended.invocation_id = mint_invocation_id().expect("invocation id");
    ended.created_at = Utc::now() + Duration::hours(1);
    store::create_invocation(&fx.work, &ended, BRIEF).expect("ended record");
    fx.end(&ended.invocation_id, released());
    let invocation_id = fx.admitted(&unit);
    assert_eq!(
        fx.admit(&unit),
        Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id })
    );
}

#[test]
fn a_unit_failed_and_released_on_codex_is_admitted_on_agy() {
    let fx = both();
    let first = fx.admitted(&fx.codex("unit-a", TERRA));
    fx.end(&first, released());
    let second = fx.admitted(&fx.agy("unit-a"));
    assert_ne!(first, second);
    assert_eq!(fx.count(), 2);
}

#[test]
fn a_unit_still_running_on_another_provider_is_refused() {
    let fx = both();
    let id = fx.admitted(&fx.codex("unit-a", TERRA));
    assert_eq!(
        fx.refused(&fx.agy("unit-a")),
        format!("unit 'unit-a' still runs on provider codex in stage '{STAGE}' as {id}; it may start on another provider once that invocation ended and released its processes")
    );
}

#[test]
fn a_unit_ended_but_held_on_another_provider_is_refused() {
    let fx = both();
    let id = fx.admitted(&fx.codex("unit-a", TERRA));
    fx.end_held(&id);
    let text = fx.refused(&fx.agy("unit-a"));
    assert!(text.contains("still runs on provider codex"), "{text}");
}

#[test]
fn a_unit_ended_and_released_climbs_on_its_own_provider() {
    let fx = both();
    let first = fx.admitted(&fx.codex("unit-a", TERRA));
    fx.end(&first, released());
    assert_ne!(fx.admitted(&fx.codex("unit-a", SOL)), first);
}

#[test]
fn a_held_unit_on_its_own_provider_is_refused_until_released() {
    let fx = both();
    let id = fx.admitted(&fx.codex("unit-a", TERRA));
    fx.end_held(&id);
    let next = fx.codex("unit-a", SOL);
    let text = fx.refused(&next);
    assert!(text.contains("still holds its processes"), "{text}");
    assert!(text.contains(&id), "{text}");
    fx.append(&id, vec![released()]);
    fx.admitted(&next);
}

#[test]
fn invalid_ids_are_refused() {
    let mut fx = both();
    let text = fx.refused(&fx.codex("a/b", TERRA));
    assert!(text.starts_with("unit id 'a/b' is invalid"), "{text}");
    fx.stage.id = "a/b".to_string();
    let text = fx.refused(&fx.codex("unit-a", TERRA));
    assert!(text.starts_with("stage id 'a/b' is invalid"), "{text}");
    assert!(!fx.work.join("native-workers").exists());
}

#[test]
fn models_and_efforts_are_judged_by_the_provider() {
    let fx = both();
    let agy = |model, effort| fx.unit("unit-a", Provider::Agy, model, effort, BRIEF);
    assert_eq!(
        fx.refused(&agy(TERRA, "high")),
        "model 'gpt-6.1-terra' is not one of gemini-helium, gemini-4-neon, gemini-4-carbon"
    );
    assert_eq!(
        fx.refused(&agy("gemini-4-carbon", "xhigh")),
        "effort 'xhigh' is not one of low, medium, high"
    );
    let text = fx.refused(&fx.codex("unit-a", "gemini-helium"));
    assert!(
        text.starts_with("model 'gemini-helium' is not one of"),
        "{text}"
    );
}

#[test]
fn an_unlicensed_lane_is_refused() {
    let codex_only = fx(&[Implementer::Codex, Implementer::Claude]);
    assert_eq!(
        codex_only.refused(&codex_only.agy("unit-a")),
        format!("stage '{STAGE}' does not license the agy lane")
    );
    let agy_only = fx(&[Implementer::Agy]);
    assert_eq!(
        agy_only.refused(&agy_only.codex("unit-a", TERRA)),
        format!("stage '{STAGE}' does not license the codex lane")
    );
}

#[test]
fn an_unverified_stage_is_refused() {
    let fx = both();
    let id = fx.admitted(&fx.codex("unit-a", TERRA));
    let detail = "a namespace member remains".to_string();
    fx.end(&id, NativeEvent::OwnershipUnverified { detail });
    let text = fx.refused(&fx.codex("unit-b", TERRA));
    assert!(text.contains("could not be proven stopped"), "{text}");
    assert!(text.contains(&id), "{text}");
}

#[test]
fn an_oversized_non_utf8_or_relative_brief_is_refused() {
    let fx = both();
    let codex = |brief: &[u8]| fx.unit("unit-a", Provider::Codex, TERRA, "high", brief);
    let limit = usize::try_from(MAX_BRIEF_BYTES).expect("limit");
    assert_eq!(
        fx.refused(&codex(&vec![b'a'; limit + 1])),
        format!("the brief is longer than {MAX_BRIEF_BYTES} bytes")
    );
    assert_eq!(
        fx.refused(&codex(&[0xff, 0xfe, b'\n'])),
        "the brief is not valid UTF-8"
    );
    let mut relative = codex(BRIEF);
    relative.shown_brief_path = PathBuf::from("attempts/unit-a.md");
    assert_eq!(
        fx.refused(&relative),
        "the shown brief path 'attempts/unit-a.md' is not absolute"
    );
    assert!(!fx.work.join("native-workers").exists());
    fx.admitted(&codex(&vec![b'a'; limit]));
}

#[cfg(unix)]
#[test]
fn a_shown_brief_path_that_is_not_utf8_is_refused_before_any_write() {
    use std::os::unix::ffi::OsStrExt;

    let fx = both();
    let mut unit = fx.codex("unit-a", TERRA);
    unit.shown_brief_path = fx.root.join(std::ffi::OsStr::from_bytes(b"b\xff.md"));
    let text = fx.refused(&unit);
    assert!(text.ends_with("is not valid UTF-8"), "{text}");
    assert!(!fx.work.join("native-workers").exists());
}

#[test]
fn seven_units_of_one_stage_are_admitted() {
    let fx = both();
    for n in 1..=7 {
        fx.admitted(&fx.codex(&format!("unit-{n}"), TERRA));
    }
    assert_eq!(fx.count(), 7);
}
