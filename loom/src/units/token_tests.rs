use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::tempdir;

use super::*;

const STAGE: &str = "orders";

fn token(unit_id: &str, attempt: u32) -> ClaimToken {
    ClaimToken {
        unit_id: unit_id.to_owned(),
        attempt,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: prompt_head(STAGE, unit_id, attempt, "docs/b.md"),
        scope: None,
        admitted_at: Utc::now(),
    }
}

fn rename_to_claimed(work_dir: &Path, unit_id: &str) {
    let name = format!("{unit_id}.json");
    let dir = claimed_dir(work_dir, STAGE).unwrap();
    fs::create_dir(&dir).unwrap();
    fs::rename(
        admitted_dir(work_dir, STAGE).unwrap().join(&name),
        dir.join(&name),
    )
    .unwrap();
}

#[test]
fn the_prompt_head_is_byte_exact() {
    assert_eq!(
        prompt_head("orders", "w2-store", 2, "docs/b.md"),
        "Unit w2-store, attempt 2, stage orders. Your brief: docs/b.md. Read it in full before anything else."
    );
}

#[test]
fn a_written_token_is_listed_as_admitted() {
    let work = tempdir().unwrap();
    let first = token("w1-types", 1);
    let second = token("w2-store", 1);

    write(work.path(), STAGE, &second).unwrap();
    write(work.path(), STAGE, &first).unwrap();

    assert_eq!(admitted(work.path(), STAGE).unwrap(), vec![first, second]);
}

#[test]
fn a_claimed_token_is_listed_as_claimed() {
    let work = tempdir().unwrap();
    let entry = token("w2-store", 1);
    write(work.path(), STAGE, &entry).unwrap();
    rename_to_claimed(work.path(), &entry.unit_id);

    assert!(admitted(work.path(), STAGE).unwrap().is_empty());
    assert_eq!(claimed(work.path(), STAGE).unwrap(), vec![entry]);
}

#[test]
fn writing_a_token_drops_the_claimed_one() {
    let work = tempdir().unwrap();
    let first = token("w2-store", 1);
    let second = token("w2-store", 2);
    write(work.path(), STAGE, &first).unwrap();
    rename_to_claimed(work.path(), &first.unit_id);

    write(work.path(), STAGE, &second).unwrap();

    assert!(claimed(work.path(), STAGE).unwrap().is_empty());
    assert_eq!(admitted(work.path(), STAGE).unwrap(), vec![second]);
}

#[test]
fn a_unit_id_that_is_no_id_never_enters_a_path() {
    let work = tempdir().unwrap();
    fs::write(work.path().join("existing"), "unchanged").unwrap();

    for bad in ["../x", "A"] {
        let error = write(work.path(), STAGE, &token(bad, 1)).unwrap_err();
        assert!(error.to_string().contains(bad), "{error}");
        let entries = fs::read_dir(work.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        assert_eq!(entries, ["existing"]);
        assert_eq!(
            fs::read_to_string(work.path().join("existing")).unwrap(),
            "unchanged"
        );
    }
}

#[test]
fn a_symlinked_admitted_directory_is_refused() {
    let work = tempdir().unwrap();
    let target = tempdir().unwrap();
    let linked = admitted_dir(work.path(), STAGE).unwrap();
    fs::create_dir_all(linked.parent().unwrap()).unwrap();
    symlink(target.path(), &linked).unwrap();

    assert!(admitted(work.path(), STAGE).is_err());
}

#[test]
fn a_file_that_is_no_token_name_is_skipped() {
    let work = tempdir().unwrap();
    let entry = token("w2-store", 1);
    write(work.path(), STAGE, &entry).unwrap();
    let dir = admitted_dir(work.path(), STAGE).unwrap();
    fs::write(dir.join("notes.txt"), "not JSON").unwrap();
    fs::write(dir.join("Bad.json"), "not JSON").unwrap();

    assert_eq!(admitted(work.path(), STAGE).unwrap(), vec![entry]);
}

#[test]
fn a_malformed_token_is_reported_by_name() {
    let work = tempdir().unwrap();
    let dir = admitted_dir(work.path(), STAGE).unwrap();
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("w2-store.json"), "not JSON").unwrap();

    let error = admitted(work.path(), STAGE).unwrap_err();
    assert!(error.to_string().contains("w2-store.json"), "{error}");
}

#[test]
fn an_oversized_token_is_refused_and_nothing_is_written() {
    let work = tempdir().unwrap();
    let first = token("w2-store", 1);
    write(work.path(), STAGE, &first).unwrap();
    rename_to_claimed(work.path(), &first.unit_id);
    let mut oversized = token("w2-store", 2);
    oversized.prompt_head = "x".repeat(MAX_TOKEN_BYTES);

    let error = write(work.path(), STAGE, &oversized).unwrap_err();

    assert!(error.to_string().contains("w2-store"), "{error}");
    assert!(admitted(work.path(), STAGE).unwrap().is_empty());
    assert_eq!(claimed(work.path(), STAGE).unwrap(), vec![first]);
}

#[test]
fn a_token_naming_another_unit_than_its_file_is_refused() {
    let work = tempdir().unwrap();
    write(work.path(), STAGE, &token("w2-store", 1)).unwrap();
    let dir = admitted_dir(work.path(), STAGE).unwrap();
    fs::rename(dir.join("w2-store.json"), dir.join("w1-types.json")).unwrap();

    let error = admitted(work.path(), STAGE).unwrap_err();
    assert!(error.to_string().contains("w1-types.json"), "{error}");
}
