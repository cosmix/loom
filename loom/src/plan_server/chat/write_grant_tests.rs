use std::path::Path;

use super::grant_for;
use crate::fs::docs_root::DocsRoot;
use crate::plan_server::chat::tests::{browser, named_tab, Fixture};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::membership::{
    notify_change, MembershipChange, MembershipChangeKind, RoleSubject,
};
use crate::plan_server::tests::support::{post_as, serve_hosted_with, skip, status};
use crate::plan_session::scope::writes::{self, WriteGrant};

#[test]
fn test_grant_follows_feature_roles_and_planner_level() {
    if skip("test_grant_follows_feature_roles_and_planner_level") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[("ed", FeatureRole::Editor)]);
    let body = r#"{"feature":"beta","who":"ed","role":"viewer"}"#;
    let lowered = post_as(&server, "ada", "/api/roles/set", "application/json", body);
    assert_eq!(status(&lowered), 200, "{lowered}");
    let ed = grant_for(&server.ctx, &PersonId("ed".into()));
    let ada = grant_for(&server.ctx, &PersonId("ada".into()));
    server.stop().unwrap();

    let alpha = Path::new("doc/product/alpha/section_01.md");
    let beta = Path::new("doc/product/beta/section_01.md");
    let project_wide = Path::new("doc/architecture.md");
    assert!(ed.allows(alpha, &DocsRoot::default()).is_ok());
    assert!(ed.allows(beta, &DocsRoot::default()).is_err());
    assert!(ed.allows(project_wide, &DocsRoot::default()).is_err());
    assert!(!ed.standalone);
    assert!(ada.allows(alpha, &DocsRoot::default()).is_ok());
    assert!(ada.allows(beta, &DocsRoot::default()).is_ok());
    assert!(ada.allows(project_wide, &DocsRoot::default()).is_err());
    assert!(ada.standalone);
}

fn set_bo_role(f: &Fixture, role: FeatureRole, name: &str) {
    let records = &f.ctx.hosted().unwrap().records;
    records
        .write(|tx| {
            tx.execute(
                "INSERT INTO role_grants VALUES ('alpha', 'bo', ?1, 'ada', 'today')
                 ON CONFLICT (feature, person_id) DO UPDATE SET role = excluded.role",
                [name],
            )
        })
        .unwrap();
    let change = MembershipChange {
        feature: "alpha".into(),
        subject: RoleSubject::Person(PersonId("bo".into())),
        kind: MembershipChangeKind::RoleChanged,
        role,
        actor: Some(PersonId("ada".into())),
    };
    notify_change(&f.ctx, &change);
}

#[test]
fn test_running_chat_grant_is_rewritten_after_each_role_change() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let bo = named_tab(&f, "bo");
    let s = f.start(&bo);
    let grant = || writes::load(&s.dir).unwrap();
    assert_eq!(grant(), Some(WriteGrant::default()));

    set_bo_role(&f, FeatureRole::Editor, "editor");
    let editor = WriteGrant {
        features: vec!["alpha".into()],
        standalone: false,
    };
    assert_eq!(grant(), Some(editor));

    set_bo_role(&f, FeatureRole::Viewer, "viewer");
    assert_eq!(grant(), Some(WriteGrant::default()));
}

#[test]
fn test_solo_chat_gets_no_write_grant() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::new(false);
    let tab = f.connect(&browser());
    let s = f.start(&tab);
    assert_eq!(writes::load(&s.dir).unwrap(), None);
}
