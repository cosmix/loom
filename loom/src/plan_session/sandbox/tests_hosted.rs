//! A hosted authoring session (one with a write grant): Bash cannot write any document, and no
//! doc-writer command is auto-allowed, so the guard-checked file tools are the only writers.

use crate::fs::docs_root::DocsRoot;
use crate::fs::locking::plan_lock_dir;
use std::fs;

use anyhow::Result;
use clap::CommandFactory;
use serde_json::{json, Value};

use super::tests_kinds::Fixture;
use super::{assert_planning_settings, build_settings};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::scope::writes::{self, WriteGrant};
use crate::plan_session::scope::{self, SessionScope};
use crate::planning::paths::LockedSet;

const SUMMARY_WRITERS: [&str; 3] = [
    "Bash(loom plan summary seal*)",
    "Bash(loom plan summary brief*)",
    "Bash(loom plan summary release*)",
];

/// The summary writers and one ask per knowledge subcommand but `context`, read from clap.
fn writers() -> Vec<String> {
    let cli = crate::cli::Cli::command();
    let knowledge = cli.find_subcommand("knowledge").unwrap();
    let mut writers = super::permissions::knowledge_asks(knowledge);
    writers.extend(SUMMARY_WRITERS.map(String::from));
    writers
}

fn grant(f: &Fixture) -> Result<()> {
    let grant = WriteGrant {
        features: vec!["alpha".to_owned()],
        standalone: false,
    };
    writes::write(&f.session, &grant)
}

fn strings(settings: &Value, pointer: &str) -> Vec<String> {
    let list = settings.pointer(pointer).and_then(Value::as_array).unwrap();
    list.iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

/// `doc/` is write-denied whole, and nothing beneath it is listed (a nested deny would abort
/// bubblewrap).
fn assert_doc_denied(f: &Fixture, settings: &Value) {
    let doc = f.root.join("doc");
    let deny = strings(settings, "/sandbox/filesystem/denyWrite");
    assert!(deny.contains(&doc.to_str().unwrap().to_owned()), "{deny:?}");
    let nested = deny
        .iter()
        .filter(|entry| entry.starts_with(&format!("{}/", doc.display())));
    assert_eq!(nested.count(), 0, "{deny:?}");
}

#[test]
fn hosted_authoring_denies_doc_to_bash_in_every_scope() -> Result<()> {
    let f = Fixture::new();
    grant(&f)?;
    let team = SessionScope::team(
        vec!["doc/product/alpha/section_1.md".into()],
        Vec::new(),
        &DocsRoot::default(),
    )?;
    for scope in [SessionScope::Open, team] {
        scope::write(&f.session, &scope)?;

        let settings = f.build(&SessionKind::Authoring, &[])?;

        assert_doc_denied(&f, &settings);
        assert_planning_settings(&settings, true)?;
    }
    Ok(())
}

#[test]
fn hosted_authoring_offers_no_doc_writer_command() -> Result<()> {
    let f = Fixture::new();
    grant(&f)?;
    let team = SessionScope::team(
        vec!["doc/product/alpha/section_1.md".into()],
        Vec::new(),
        &DocsRoot::default(),
    )?;
    for scope in [SessionScope::Open, team] {
        scope::write(&f.session, &scope)?;

        let settings = f.build(&SessionKind::Authoring, &[])?;

        let (allow, ask) = (
            strings(&settings, "/permissions/allow"),
            strings(&settings, "/permissions/ask"),
        );
        assert!(!allow.contains(&"Bash(loom plan summary *)".to_owned()));
        for writer in writers() {
            assert!(!allow.contains(&writer), "{writer} allowed");
            assert!(ask.contains(&writer), "{writer} not asked");
        }
        assert!(!allow.contains(&"Bash(loom knowledge *)".to_owned()));
        assert!(!ask.contains(&"Bash(loom knowledge *)".to_owned()));
        assert!(allow.contains(&"Bash(loom knowledge context *)".to_owned()));
        assert!(allow.contains(&"Bash(loom plan summary status*)".to_owned()));
        for rule in allow.iter().chain(&ask) {
            assert!(!rule.contains("plan findings"), "{rule}");
        }
        let writable = strings(&settings, "/sandbox/filesystem/allowWrite");
        let locks = plan_lock_dir()?.to_str().unwrap().to_owned();
        assert!(!writable.contains(&locks), "{writable:?}");
    }
    Ok(())
}

#[test]
fn hosted_authoring_denies_doc_before_it_exists() -> Result<()> {
    let f = Fixture::new();
    fs::remove_dir_all(f.root.join("doc"))?;
    grant(&f)?;

    let settings = f.build(&SessionKind::Authoring, &[])?;

    assert_doc_denied(&f, &settings);
    assert!(f.root.join("doc").is_dir(), "created before it is denied");
    Ok(())
}

#[test]
fn hosted_authoring_refuses_a_disabled_os_sandbox() -> Result<()> {
    let f = Fixture::new();
    grant(&f)?;
    let kind = SessionKind::Authoring;

    let error = build_settings(&f.inputs(&kind, false), &LockedSet::scan(&f.root)?, &[])
        .expect_err("a hosted session without the OS sandbox")
        .to_string();

    assert!(error.contains("plan.sandbox"), "{error}");
    Ok(())
}

#[test]
fn solo_authoring_leaves_doc_writable_and_keeps_its_writers() -> Result<()> {
    let f = Fixture::new();

    let settings = f.build(&SessionKind::Authoring, &[])?;

    let deny = strings(&settings, "/sandbox/filesystem/denyWrite");
    assert!(!deny.contains(&f.root.join("doc").to_str().unwrap().to_owned()));
    let allow = strings(&settings, "/permissions/allow");
    assert!(allow.contains(&"Bash(loom knowledge *)".to_owned()));
    assert!(allow.contains(&"Bash(loom plan summary *)".to_owned()));
    assert!(allow.contains(&"Bash(loom plan findings set *)".to_owned()));
    assert!(allow.contains(&"Bash(loom plan findings add *)".to_owned()));
    let writable = strings(&settings, "/sandbox/filesystem/allowWrite");
    assert!(writable.contains(&plan_lock_dir()?.to_str().unwrap().to_owned()));
    Ok(())
}

#[test]
fn a_grant_beside_a_summary_session_changes_nothing() -> Result<()> {
    let f = Fixture::new();
    let solo = f.build(&SessionKind::Summary, &[])?;
    grant(&f)?;

    assert_eq!(f.build(&SessionKind::Summary, &[])?, solo);
    let allow = solo["permissions"]["allow"].as_array().unwrap();
    assert!(allow.contains(&json!("Bash(loom plan summary *)")));
    Ok(())
}
