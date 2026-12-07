use std::collections::HashSet;
use std::sync::{Arc, Barrier};

use chrono::{DateTime, Utc};

use super::{nicknames::*, people, schema, Records};
use crate::plan_server::hosted::identity::{Person, PersonId};

fn instant() -> DateTime<Utc> {
    "2026-03-01T10:00:00.123456789Z".parse().unwrap()
}

fn store() -> (tempfile::TempDir, Records) {
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(dir.path(), &schema::all_parts()).unwrap();
    (dir, records)
}

fn visitor(n: u8, name: &str) -> Person {
    Person {
        id: PersonId(format!("nick:{n:064}")),
        display_name: name.into(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    }
}

fn save(records: &Records, n: u8, name: &str) -> String {
    let (stored, _) = save_nickname(records, &visitor(n, name), instant()).unwrap();
    stored.display_name
}

fn taken(names: &[&str]) -> HashSet<String> {
    names
        .iter()
        .map(|name| name.trim().to_lowercase())
        .collect()
}

#[test]
fn test_free_name_numbers_a_taken_name_from_two() {
    assert_eq!(free_name("Dana", &taken(&[])), "Dana");
    assert_eq!(free_name("Dana", &taken(&["Bo"])), "Dana");
    assert_eq!(free_name("Dana", &taken(&["dana"])), "Dana 2");
    assert_eq!(free_name("DANA", &taken(&["Dana", "Dana 2"])), "DANA 3");
    assert_eq!(
        free_name("Dana", &taken(&["Dana", "Dana 3"])),
        "Dana 2",
        "the lowest free number"
    );
}

#[test]
fn test_free_name_counts_on_from_a_numbered_form() {
    let held = taken(&["Dana", "Dana 2"]);
    assert_eq!(free_name("Dana 2", &held), "Dana 3");
    assert_eq!(
        free_name("Dana 7", &held),
        "Dana 7",
        "a free number is kept"
    );
    assert_eq!(free_name("Route 66", &taken(&["Route 66"])), "Route 66 2");
    assert_eq!(free_name("2", &taken(&["2"])), "2 2");
}

#[test]
fn test_free_name_shortens_the_base_never_the_number() {
    let long = "A".repeat(32);
    let numbered = free_name(&long, &taken(&[&long]));
    assert_eq!(numbered, format!("{} 2", "A".repeat(30)));
    let wide = "界".repeat(32);
    let numbered = free_name(&wide, &taken(&[&wide]));
    assert_eq!(numbered.chars().count(), 32);
    assert!(numbered.ends_with(" 2"), "{numbered}");
    // The cut lands on a space: the base loses it rather than doubling it.
    let spaced = format!("{} b", "a".repeat(29));
    assert_eq!(
        free_name(&spaced, &taken(&[&spaced])),
        format!("{} 2", "a".repeat(29))
    );
}

#[test]
fn test_saving_a_held_name_stores_and_returns_it_numbered() {
    let (_dir, records) = store();
    assert_eq!(save(&records, 1, "Dana"), "Dana");
    assert_eq!(
        save(&records, 2, "dana"),
        "dana 2",
        "case does not tell names apart"
    );
    assert_eq!(save(&records, 3, "Dana"), "Dana 3");
    assert_eq!(save(&records, 4, "Dana 2"), "Dana 4");
    let stored = people::get(&records, &visitor(2, "").id).unwrap().unwrap();
    assert_eq!(stored.display_name, "dana 2");
}

#[test]
fn test_a_resave_keeps_ones_own_name_and_a_rename_frees_it() {
    let (_dir, records) = store();
    save(&records, 1, "Dana");
    assert_eq!(save(&records, 2, "Dana"), "Dana 2");
    assert_eq!(save(&records, 2, "Dana 2"), "Dana 2", "own name on re-save");
    assert_eq!(save(&records, 1, "Dana"), "Dana", "own name on re-save");
    assert_eq!(save(&records, 1, "Ada"), "Ada");
    assert_eq!(
        save(&records, 3, "Dana"),
        "Dana",
        "a rename frees the old name"
    );
    assert_eq!(save(&records, 2, "Dana"), "Dana 2", "own number kept");
}

#[test]
fn test_only_open_visitors_hold_nicknames() {
    let (_dir, records) = store();
    let provider = Person {
        id: PersonId("ada@example.com".into()),
        ..visitor(0, "Dana")
    };
    people::upsert_person(&records, &provider, instant()).unwrap();
    assert_eq!(save(&records, 1, "Dana"), "Dana");
}

#[test]
fn test_name_for_previews_what_a_save_stores() {
    let (_dir, records) = store();
    save(&records, 1, "Dana");
    let me = visitor(2, "").id;
    assert_eq!(name_for(&records, &me, "DANA").unwrap(), "DANA 2");
    assert_eq!(
        name_for(&records, &visitor(1, "").id, "Dana").unwrap(),
        "Dana"
    );
    assert_eq!(name_for(&records, &me, "Bo").unwrap(), "Bo");
}

#[test]
fn test_simultaneous_saves_of_one_name_get_different_names() {
    let (_dir, records) = store();
    let records = Arc::new(records);
    let start = Arc::new(Barrier::new(8));
    let saves: Vec<_> = (1..=8u8)
        .map(|n| {
            let (records, start) = (Arc::clone(&records), Arc::clone(&start));
            std::thread::spawn(move || {
                start.wait();
                save(&records, n, "Dana")
            })
        })
        .collect();
    let mut names: Vec<String> = saves.into_iter().map(|t| t.join().unwrap()).collect();
    names.sort();
    let mut wanted = vec!["Dana".to_owned()];
    wanted.extend((2..=8).map(|n| format!("Dana {n}")));
    wanted.sort();
    assert_eq!(names, wanted);
}
