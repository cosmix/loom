//! Frozen contracts of the launch arms: a merge session reads its attempt
//! counter, an adjudication session the slot it carries, and a daemonless
//! resolver launch reserves its attempt the way the daemon does.

use std::path::{Path, PathBuf};

use super::model_and_effort;
use crate::models::dispute::AdjudicationSlot;
use crate::models::session::{Session, SessionType};
use crate::models::stage::Stage;
use crate::orchestrator::core::{merge_resolver_attempts, reserve_merge_resolver_attempt};
use tempfile::TempDir;

fn pair(model: &str, effort: &str) -> (String, String) {
    (model.to_string(), effort.to_string())
}

/// A fresh `.loom/work/` with no `config.toml`, as `tests_launch.rs` builds it.
fn work_dir_without_config() -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    (temp, work_dir)
}

fn standard_stage() -> Stage {
    Stage {
        id: "s1".to_string(),
        name: "S1".to_string(),
        ..Stage::default()
    }
}

fn counter_file(work_dir: &Path) -> PathBuf {
    work_dir.join("merge-resolver-attempts").join("s1.count")
}

fn write_counter(work_dir: &Path, count: &str) {
    let file = counter_file(work_dir);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, count).unwrap();
}

fn merge_launch(work_dir: &Path) -> (String, String) {
    let session = Session::new_merge("loom/s1".to_string(), "main".to_string());
    model_and_effort(SessionType::Merge, &standard_stage(), &session, work_dir)
}

fn adjudication_launch(work_dir: &Path, session: &Session) -> (String, String) {
    model_and_effort(
        SessionType::Adjudication,
        &standard_stage(),
        session,
        work_dir,
    )
}

#[test]
fn launch_arms_use_their_slots() {
    let (_temp, work_dir) = work_dir_without_config();
    write_counter(&work_dir, "1");
    assert_eq!(merge_launch(&work_dir), pair("sonnet", "medium"));
    write_counter(&work_dir, "2");
    assert_eq!(
        merge_launch(&work_dir),
        pair("opus", "high"),
        "a second merge attempt escalates"
    );

    let edit =
        Session::new_adjudication("s1").with_adjudication_slot(AdjudicationSlot::AssertionEdit);
    assert_eq!(
        adjudication_launch(&work_dir, &edit),
        pair("sonnet", "medium")
    );
    let general = Session::new_adjudication("s1").with_adjudication_slot(AdjudicationSlot::General);
    assert_eq!(
        adjudication_launch(&work_dir, &general),
        pair("opus", "high")
    );
    let unslotted = Session::new_adjudication("s1");
    assert_eq!(
        adjudication_launch(&work_dir, &unslotted),
        pair("opus", "high"),
        "a session with no slot judges on the general slot"
    );

    let mut carried = edit.clone();
    carried.launch_model = Some("sonnet".to_string());
    let json = serde_json::to_string(&carried).unwrap();
    let back: Session = serde_json::from_str(&json).unwrap();
    assert_eq!(
        back.adjudication_slot,
        Some(AdjudicationSlot::AssertionEdit)
    );
    assert_eq!(back.launch_model.as_deref(), Some("sonnet"));
}

#[test]
fn direct_launch_counts_its_attempt() {
    let (_temp, work_dir) = work_dir_without_config();

    reserve_merge_resolver_attempt(&work_dir, "s1")
        .unwrap()
        .keep();
    assert_eq!(merge_resolver_attempts(&work_dir, "s1"), 1);
    assert_eq!(merge_launch(&work_dir), pair("sonnet", "medium"));

    reserve_merge_resolver_attempt(&work_dir, "s1")
        .unwrap()
        .keep();
    assert_eq!(merge_resolver_attempts(&work_dir, "s1"), 2);
    assert_eq!(merge_launch(&work_dir), pair("opus", "high"));

    let failed_launch = reserve_merge_resolver_attempt(&work_dir, "s1").unwrap();
    drop(failed_launch);
    assert_eq!(
        merge_resolver_attempts(&work_dir, "s1"),
        2,
        "a launch that fails gives its attempt back"
    );

    write_counter(&work_dir, "6");
    assert!(
        reserve_merge_resolver_attempt(&work_dir, "s1").is_err(),
        "a reservation at the cap must be refused"
    );
    assert_eq!(
        std::fs::read_to_string(counter_file(&work_dir))
            .unwrap()
            .trim(),
        "6"
    );
}
