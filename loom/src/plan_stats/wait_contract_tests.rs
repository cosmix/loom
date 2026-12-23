//! Contract of stage admission: the wait and shift totals the daemon noted reach
//! the archived record of their own run, and the figure beside a setting reads
//! them there. The field is read from the stored file.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;

use super::tests_fixture::{finished, work_dir, PLAN_ID, PLAN_TABLE};
use super::waits::contract_tests::seed_plan;
use super::waits::{figure_line, project_of_workspace};
use super::{finish_plan, Published};
use crate::models::stage::Implementer;
use crate::units::waits::{note_shift, note_stage_wait, note_worker_wait, ShiftReason, WaitReason};
use crate::user_config::{redirect_user_config, UserConfigRedirect};

/// The `plan_id` of `PLAN_TABLE`, which the daemon writes its totals under. The run's
/// statistics id is `PLAN_ID`.
const DAEMON_PLAN: &str = "demo";

/// One initialized run with a loom home of its own.
struct Run {
    home: TempDir,
    _root: TempDir,
    _redirect: UserConfigRedirect,
    work: PathBuf,
}

impl Run {
    fn new() -> Run {
        let home = TempDir::new().expect("loom home");
        let root = TempDir::new().expect("project root");
        let redirect = redirect_user_config(home.path().join("config.toml"));
        let work = work_dir(root.path(), PLAN_TABLE, &[finished("a", 0, 60, 60)]);
        Run {
            home,
            _root: root,
            _redirect: redirect,
            work,
        }
    }

    fn project(&self) -> String {
        project_of_workspace(&self.work).expect("project name")
    }

    fn figure(&self, key: &str) -> Option<String> {
        figure_line(key, self.home.path(), Some(&self.project()))
    }

    /// Finish the run and return its archive file.
    fn finish(&self) -> PathBuf {
        match finish_plan(&self.work).expect("finish the plan") {
            Published::Written(path) => path,
            Published::AlreadyPublished(path) => panic!("{} already existed", path.display()),
        }
    }
}

fn archived_waits(archive: &Path) -> Value {
    let bytes = std::fs::read(archive).expect("read the archived record");
    let record: Value = serde_json::from_slice(&bytes).expect("the record is JSON");
    assert_eq!(record["plan_id"], PLAN_ID);
    record["waits"].clone()
}

/// The totals of a run in which nothing waited and nothing shifted.
fn zeros() -> Value {
    let total = json!({"secs": 0, "count": 0});
    let provider = json!({
        "behind_limit": total,
        "behind_ceiling": total,
        "shifted_leading": 0,
        "shifted_no_room": 0,
        "shifted_unavailable": 0,
    });
    json!({"stages": total, "claude": provider, "codex": provider, "agy": provider})
}

fn note_waits(work: &Path, plan_id: &str) {
    for _ in 0..2 {
        note_worker_wait(
            work,
            plan_id,
            Implementer::Codex,
            WaitReason::WorkingLimit,
            20,
        )
        .expect("note a worker wait");
    }
    note_stage_wait(work, plan_id, 7).expect("note a stage wait");
    note_shift(
        work,
        plan_id,
        Implementer::Claude,
        ShiftReason::LeadingSignal,
    )
    .expect("note a shift");
}

fn a_run_that_waited() {
    let run = Run::new();
    // A record without the field: this project has a plan, and no record that carries waits.
    seed_plan(run.home.path(), &run.project(), 1, 0, 1);
    assert_eq!(run.figure("ceilings.codex_workers"), None);
    assert_eq!(run.figure("ceilings.no_such_key"), None);

    note_waits(&run.work, DAEMON_PLAN);
    let archive = run.finish();
    let mut expected = zeros();
    expected["codex"]["behind_limit"] = json!({"secs": 40, "count": 2});
    expected["stages"] = json!({"secs": 7, "count": 1});
    expected["claude"]["shifted_leading"] = json!(1);
    assert_eq!(archived_waits(&archive), expected);
    let line = "ready codex workers waited 40 s behind a limit after a throttle (waits: 2) \
                and 0 s behind the ceiling (waits: 0), runs: 1";
    assert_eq!(run.figure("ceilings.codex_workers").as_deref(), Some(line));

    // A retried finish keeps the archive, whatever the daemon noted since.
    let first = std::fs::read(&archive).expect("read the archive");
    note_waits(&run.work, DAEMON_PLAN);
    let retried = finish_plan(&run.work).expect("finish again");
    assert_eq!(retried, Published::AlreadyPublished(archive.clone()));
    assert_eq!(std::fs::read(&archive).expect("read it again"), first);
}

/// A finished run whose record must hold zeros, and whose figure says that nothing waited.
fn assert_quiet(run: &Run) {
    assert_eq!(archived_waits(&run.finish()), zeros());
    assert_eq!(
        run.figure("ceilings.codex_workers").as_deref(),
        Some("ready codex workers did not wait (runs: 1)")
    );
}

#[test]
fn wait_totals_reach_the_archive_and_the_figure() {
    a_run_that_waited();

    let quiet = Run::new();
    assert!(!quiet.work.join("units/waits.json").exists());
    assert_quiet(&quiet);

    let foreign = Run::new();
    note_waits(&foreign.work, "another-plan");
    assert_quiet(&foreign);
}
