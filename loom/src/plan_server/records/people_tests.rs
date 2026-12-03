use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta, Utc};

use super::{people::*, schema, Records};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::tests::support::{project, serve_hosted, skip};

fn instant() -> DateTime<Utc> {
    "2026-03-01T10:00:00.123456789Z".parse().unwrap()
}

fn person(id: &str, name: &str, email: Option<&str>) -> Person {
    Person {
        id: PersonId(id.into()),
        display_name: name.into(),
        email: email.map(str::to_owned),
        avatar: None,
        groups: Vec::new(),
    }
}

#[test]
fn test_upsert_person_detects_email_changes_and_preserves_first_seen() {
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(dir.path(), &schema::all_parts()).unwrap();
    let mut profile = person("a", "Ada", None);
    let first = instant();
    let later = first + TimeDelta::seconds(1);
    assert!(upsert_person(&records, &profile, first).unwrap());

    profile.display_name = "Ada Lovelace".into();
    profile.avatar = Some("https://example.com/ada.png".into());
    profile.groups = vec!["editors".into(), "Reviewers \"A\"".into()];
    assert!(!upsert_person(&records, &profile, later).unwrap());
    assert_eq!(get(&records, &profile.id).unwrap(), Some(profile.clone()));
    assert_eq!(last_seen(&records, &profile.id).unwrap(), Some(later));

    profile.email = Some("Ada@example.com".into());
    assert!(upsert_person(&records, &profile, later).unwrap());
    assert!(!upsert_person(&records, &profile, later).unwrap());
    profile.email = Some("ada@example.com".into());
    assert!(upsert_person(&records, &profile, later).unwrap());
    profile.email = None;
    assert!(upsert_person(&records, &profile, later).unwrap());
    assert_eq!(get(&records, &profile.id).unwrap(), Some(profile));

    let stored: String = records
        .read(|conn| conn.query_row("SELECT first_seen FROM people", [], |row| row.get(0)))
        .unwrap();
    assert_eq!(stored.parse::<DateTime<Utc>>().unwrap(), first);
}

#[test]
fn test_get_many_preserves_input_order_and_skips_unknown_ids() {
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(dir.path(), &schema::all_parts()).unwrap();
    let ada = person("a", "Ada", None);
    let bo = person("b", "Bo", None);
    let unknown = PersonId("missing".into());
    upsert_person(&records, &ada, instant()).unwrap();
    upsert_person(&records, &bo, instant()).unwrap();

    assert_eq!(get(&records, &unknown).unwrap(), None);
    assert_eq!(last_seen(&records, &unknown).unwrap(), None);
    let ids = [bo.id.clone(), unknown, ada.id.clone(), bo.id.clone()];
    assert_eq!(get_many(&records, &ids).unwrap(), [bo.clone(), ada, bo]);
    assert!(get_many(&records, &[]).unwrap().is_empty());
}

#[test]
fn test_suggest_matches_literal_prefixes_in_display_name_and_email() {
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(dir.path(), &schema::all_parts()).unwrap();
    let zara = person("1", "Zara", Some("support@example.com"));
    let support = person("2", "Support %_ Team", None);
    let suffix = person("3", "Customer Support", None);
    let non_ascii = person("4", "Élodie", None);
    for profile in [&zara, &support, &suffix, &non_ascii] {
        upsert_person(&records, profile, instant()).unwrap();
    }

    assert_eq!(
        suggest(&records, "sUpPoRt", 2).unwrap(),
        [support.clone(), zara]
    );
    assert_eq!(
        suggest(&records, "support", 1).unwrap(),
        std::slice::from_ref(&support)
    );
    assert_eq!(suggest(&records, "support %_", 10).unwrap(), [support]);
    assert!(suggest(&records, "support %a", 10).unwrap().is_empty());
    assert_eq!(suggest(&records, "él", 10).unwrap(), [non_ascii]);
    assert_eq!(suggest(&records, "", 10).unwrap().len(), 4);
    assert!(suggest(&records, "", 0).unwrap().is_empty());
}

#[test]
fn test_new_person_hooks_append_and_continue_after_panic() {
    if skip("test_new_person_hooks_append_and_continue_after_panic") {
        return;
    }
    let project = project();
    let runtime = tempfile::tempdir().unwrap();
    let _config = crate::user_config::redirect_user_config(runtime.path().join("config.toml"));
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.runtime_dir = Some(runtime.path().to_path_buf());
    let server = serve_hosted(config);
    let ctx = &server.ctx;
    let records = Records::of(ctx).unwrap();
    let profile = person("a", "Ada", None);
    assert!(upsert_person(&records, &profile, instant()).unwrap());

    let calls = Arc::new(Mutex::new(Vec::new()));
    for label in ["first", "panic", "last"] {
        let calls = Arc::clone(&calls);
        on_new_person(
            ctx,
            Box::new(move |ctx, person| {
                let records = Records::of(ctx).unwrap();
                let stored = get(&records, &person.id).unwrap();
                calls.lock().unwrap().push((label, stored));
                if label == "panic" {
                    panic!("test hook panicked");
                }
            }),
        );
    }
    new_person_seen(ctx, &profile);
    let drains = ctx.shutdown().begin(|_| {});
    server
        .stop_when_drained(drains)
        .expect("stop hosted planner");
    let expected = ["first", "panic", "last"].map(|label| (label, Some(profile.clone())));
    assert_eq!(*calls.lock().unwrap(), expected);
}
