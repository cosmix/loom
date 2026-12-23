use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use chrono::TimeDelta;
use tempfile::{tempdir, TempDir};

use super::*;

const STAGE: &str = "orders-api";

fn token(unit_id: &str) -> ClaimToken {
    ClaimToken {
        unit_id: unit_id.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: prompt_head(STAGE, unit_id, 1, "doc/b.md"),
        scope: None,
        admitted_at: Utc::now(),
    }
}

fn review_token() -> ClaimToken {
    ClaimToken {
        kind: UnitKind::Review,
        agent_type: "loom-code-reviewer".to_owned(),
        model: None,
        effort: None,
        ..token("r1")
    }
}

fn work_with(unit_ids: &[&str]) -> TempDir {
    let work = tempdir().unwrap();
    for unit_id in unit_ids {
        write(work.path(), STAGE, &token(unit_id)).unwrap();
    }
    work
}

fn admitted_file(work_dir: &Path, unit_id: &str) -> PathBuf {
    let dir = admitted_dir(work_dir, STAGE).unwrap();
    dir.join(format!("{unit_id}.json"))
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_claim_moves_the_token_and_returns_it() {
    let work = tempdir().unwrap();
    let written = token("u1");
    write(work.path(), STAGE, &written).unwrap();

    let claim = claim(work.path(), STAGE, "u1").unwrap();

    assert_eq!(claim.as_ref(), Some(&written));
    assert!(admitted(work.path(), STAGE).unwrap().is_empty());
    assert_eq!(claimed(work.path(), STAGE).unwrap(), vec![written]);
}

#[test]
fn two_concurrent_claims_take_one_token() {
    let work = work_with(&["u1"]);
    let barrier = Barrier::new(8);

    let claims: Vec<Option<ClaimToken>> = thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    claim(work.path(), STAGE, "u1").unwrap()
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });

    assert_eq!(claims.iter().flatten().count(), 1);
}

#[test]
fn a_claim_of_an_absent_unit_is_none() {
    let work = work_with(&["u1"]);

    assert_eq!(claim(work.path(), STAGE, "u2").unwrap(), None);

    assert_eq!(admitted(work.path(), STAGE).unwrap().len(), 1);
    assert!(claimed(work.path(), STAGE).unwrap().is_empty());
}

#[test]
fn a_claim_in_a_stage_without_tokens_is_none() {
    let work = tempdir().unwrap();
    assert_eq!(claim(work.path(), STAGE, "u1").unwrap(), None);
}

#[test]
fn an_invalid_unit_id_never_reaches_a_path() {
    let work = work_with(&["u1"]);

    assert!(claim(work.path(), STAGE, "../x").is_err());
    assert!(claim(work.path(), STAGE, "A").is_err());
    assert!(give_back(work.path(), STAGE, "x/y").is_err());
    assert!(claimed_at(work.path(), STAGE, "../x").is_err());

    assert_eq!(names_in(work.path()), ["units"]);
}

#[test]
fn a_symlinked_admitted_token_is_not_claimed() {
    let work = work_with(&["u1"]);
    let link = admitted_file(work.path(), "u1");
    let target = work.path().join("elsewhere.json");
    fs::rename(&link, &target).unwrap();
    let before = fs::read(&target).unwrap();
    let modified = fs::metadata(&target).unwrap().modified().unwrap();
    symlink(&target, &link).unwrap();

    assert!(claim(work.path(), STAGE, "u1").is_err());

    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(fs::metadata(&target).unwrap().modified().unwrap(), modified);
    assert!(claimed(work.path(), STAGE).unwrap().is_empty());
}

#[test]
fn a_symlinked_units_directory_is_refused() {
    let elsewhere = work_with(&["u1"]);
    let work = tempdir().unwrap();
    symlink(elsewhere.path().join("units"), work.path().join("units")).unwrap();

    assert!(claim(work.path(), STAGE, "u1").is_err());
    assert_eq!(admitted(elsewhere.path(), STAGE).unwrap().len(), 1);
}

/// A stage worktree reaches the state directory through a symlink.
#[test]
fn a_symlinked_work_directory_is_accepted() {
    let real = work_with(&["u1"]);
    let worktree = tempdir().unwrap();
    let work = worktree.path().join("work");
    symlink(real.path(), &work).unwrap();

    assert!(claim(&work, STAGE, "u1").unwrap().is_some());
    assert!(claimed_at(&work, STAGE, "u1").unwrap().is_some());
    assert!(give_back(&work, STAGE, "u1").unwrap());
}

#[test]
fn a_token_that_cannot_be_read_goes_back() {
    let work = work_with(&["u1"]);
    let file = admitted_file(work.path(), "u1");
    fs::write(&file, "not JSON").unwrap();

    assert!(claim(work.path(), STAGE, "u1").is_err());

    assert_eq!(fs::read_to_string(&file).unwrap(), "not JSON");
    assert!(claimed(work.path(), STAGE).unwrap().is_empty());
}

#[test]
fn give_back_returns_a_claimed_token() {
    let work = work_with(&["u1"]);
    let token = claim(work.path(), STAGE, "u1").unwrap().unwrap();

    assert!(give_back(work.path(), STAGE, "u1").unwrap());

    assert_eq!(admitted(work.path(), STAGE).unwrap(), vec![token]);
    assert!(claimed(work.path(), STAGE).unwrap().is_empty());
    assert!(!give_back(work.path(), STAGE, "u1").unwrap());
}

#[test]
fn claimed_at_is_the_claim_time() {
    let work = work_with(&["u1"]);
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    let file = File::options()
        .write(true)
        .open(admitted_file(work.path(), "u1"))
        .unwrap();
    file.set_modified(hour_ago).unwrap();

    claim(work.path(), STAGE, "u1").unwrap().unwrap();

    let at = claimed_at(work.path(), STAGE, "u1").unwrap().unwrap();
    assert!((Utc::now() - at).abs() < TimeDelta::seconds(5), "{at}");
}

#[test]
fn claimed_at_is_none_without_a_claim() {
    let work = work_with(&["u1"]);
    assert_eq!(claimed_at(work.path(), STAGE, "u1").unwrap(), None);
}

#[test]
fn the_spawn_line_names_every_value() {
    assert_eq!(
        spawn_line(&token("w2-store"), None),
        "- w2-store: subagent_type \"loom-software-developer\", model \"haiku\", effort \"high\", description \"w2-store: <a few words>\", prompt first line \"Unit w2-store, attempt 1, stage orders-api. Your brief: doc/b.md. Read it in full before anything else.\""
    );
}

#[test]
fn a_reviewer_pair_changes_only_a_review_line() {
    let pair = ("opus".to_owned(), "medium".to_owned());
    let token = token("w2-store");
    assert_eq!(spawn_line(&token, Some(&pair)), spawn_line(&token, None));
}

#[test]
fn a_review_line_carries_the_reviewer_pair() {
    let pair = ("opus".to_owned(), "medium".to_owned());
    assert_eq!(
        spawn_line(&review_token(), Some(&pair)),
        "- r1: subagent_type \"loom-code-reviewer\", model \"opus\", effort \"medium\", description \"r1: <a few words>\", prompt first line \"Unit r1, attempt 1, stage orders-api. Your brief: doc/b.md. Read it in full before anything else.\""
    );
    assert_eq!(
        spawn_line(&review_token(), None),
        "- r1: subagent_type \"loom-code-reviewer\", model and effort: run `loom stage review status` for the reviewer pair, description \"r1: <a few words>\", prompt first line \"Unit r1, attempt 1, stage orders-api. Your brief: doc/b.md. Read it in full before anything else.\""
    );
}

#[test]
fn admitted_lines_are_sorted_by_unit_id() {
    let work = work_with(&["w2-b", "w1-a", "w3-c"]);

    let lines = admitted_lines(work.path(), STAGE, None).unwrap();

    let expected = ["w1-a", "w2-b", "w3-c"].map(|id| spawn_line(&token(id), None));
    assert_eq!(lines, expected);
}
