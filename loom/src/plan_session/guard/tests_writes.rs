//! The hosted write grant through the public guard decision.

use crate::fs::docs_root::DocsRoot;
use std::path::Path;

use anyhow::Result;

use super::tests::{payload, Fixture};
use super::{decide, load_policy, Decision, GuardPolicy};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::scope::writes::{self, WriteGrant, READ_ONLY_DOCUMENT, ROLE_TOO_LOW};
use crate::plan_session::scope::{self, KickoffSize, SessionScope};

fn write_decision(policy: &GuardPolicy, path: &Path) -> Decision {
    decide(policy, &payload("Write", path))
}

fn denied(policy: &GuardPolicy, path: &Path, expected: &str) -> bool {
    matches!(write_decision(policy, path), Decision::Deny(reason) if reason.contains(expected))
}

fn editor_of_alpha() -> WriteGrant {
    WriteGrant {
        features: vec!["alpha".into()],
        standalone: false,
    }
}

#[test]
fn grant_limits_an_open_session_to_the_starters_features() -> Result<()> {
    let f = Fixture::new(SessionKind::Authoring)?;
    writes::write(&f.session, &editor_of_alpha())?;
    let policy = load_policy(f.session.path())?;

    let alpha = f.root.join("doc/product/alpha/section_01.md");
    assert_eq!(write_decision(&policy, &alpha), Decision::Defer);
    let beta = f.root.join("doc/product/beta/section_01.md");
    assert!(denied(&policy, &beta, ROLE_TOO_LOW));
    let beta_plan = f.root.join("doc/plans/beta/PLAN-x.md");
    assert!(denied(&policy, &beta_plan, ROLE_TOO_LOW));
    assert!(denied(
        &policy,
        &f.root.join("doc/plans/PLAN-x.md"),
        ROLE_TOO_LOW
    ));
    let project_wide = f.root.join("doc/architecture.md");
    assert!(denied(&policy, &project_wide, READ_ONLY_DOCUMENT));
    Ok(())
}

#[test]
fn rewritten_grant_applies_at_the_next_write() -> Result<()> {
    let f = Fixture::new(SessionKind::Authoring)?;
    writes::write(&f.session, &editor_of_alpha())?;
    let policy = load_policy(f.session.path())?;
    let alpha = f.root.join("doc/product/alpha/section_01.md");
    assert_eq!(write_decision(&policy, &alpha), Decision::Defer);

    writes::write(&f.session, &WriteGrant::default())?;
    assert!(denied(&policy, &alpha, ROLE_TOO_LOW));
    Ok(())
}

#[test]
fn grant_narrows_a_team_scope_too() -> Result<()> {
    let f = Fixture::new(SessionKind::Authoring)?;
    let documents = vec![
        "doc/product/alpha/section_01.md".into(),
        "doc/product/beta/section_01.md".into(),
    ];
    scope::write(
        &f.session,
        &SessionScope::team(documents, Vec::new(), &DocsRoot::default())?,
    )?;
    writes::write(&f.session, &editor_of_alpha())?;
    let policy = load_policy(f.session.path())?;

    let alpha = f.root.join("doc/product/alpha/section_01.md");
    assert_eq!(write_decision(&policy, &alpha), Decision::Defer);
    let beta = f.root.join("doc/product/beta/section_01.md");
    assert!(denied(&policy, &beta, ROLE_TOO_LOW));
    Ok(())
}

#[test]
fn confirmed_kickoff_target_stays_writable_for_its_starter() -> Result<()> {
    let f = Fixture::new(SessionKind::Authoring)?;
    scope::write(
        &f.session,
        &SessionScope::kickoff(&f.root, KickoffSize::Feature)?,
    )?;
    scope::arm_kickoff(&f.session, &f.root, KickoffSize::Feature, "gamma")?;
    writes::write(&f.session, &WriteGrant::default())?;
    let policy = load_policy(f.session.path())?;

    let target = f.root.join("doc/product/gamma/index.md");
    assert_eq!(write_decision(&policy, &target), Decision::Defer);
    Ok(())
}

#[test]
fn unreadable_grant_refuses_the_write() -> Result<()> {
    let f = Fixture::new(SessionKind::Authoring)?;
    std::fs::write(
        f.session.path().join(writes::WRITES_FILE),
        "{\"features\": 1}",
    )?;
    let policy = load_policy(f.session.path())?;

    let alpha = f.root.join("doc/product/alpha/section_01.md");
    assert!(denied(
        &policy,
        &alpha,
        "cannot read the session's write grant"
    ));
    Ok(())
}
