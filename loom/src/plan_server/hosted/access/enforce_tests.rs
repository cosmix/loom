use super::{denied_response, AccessDenied, Action, FeatureRole, Target, NOT_FOUND_MESSAGE};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{people, schema, Records};
use crate::plan_server::request::ApiResponse;
use crate::planning::watch::OwnWrites;
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;

struct Fixture {
    ctx: PlanContext,
    _config: crate::user_config::UserConfigRedirect,
    _dir: TempDir,
}

fn fixture(open: bool) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let redirect = crate::user_config::redirect_user_config(dir.path().join("config.toml"));
    let root = dir.path().to_owned();
    let vision = root.join("doc/product/alpha");
    std::fs::create_dir_all(&vision).unwrap();
    std::fs::write(vision.join("index.md"), "# Alpha\n").unwrap();
    let mut config = HostedConfig::for_tests(root.clone());
    config.superowners = vec!["ada".into()];
    if open {
        config.provider = None;
    }
    let ctx = PlanContext::new(
        root,
        ReadOnly::from_problems(vec![]),
        BindInfo::hosted(config.listen, &config),
        OwnWrites::default(),
    )
    .unwrap();
    let records = Records::open(dir.path(), &schema::all_parts()).unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(records),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    Fixture {
        ctx,
        _dir: dir,
        _config: redirect,
    }
}

fn person(id: &str, groups: &[&str]) -> Person {
    Person {
        id: PersonId(id.into()),
        display_name: id.into(),
        email: None,
        avatar: None,
        groups: groups.iter().map(|g| g.to_string()).collect(),
    }
}

#[test]
fn test_missing_feature_matches_unknown_id_in_both_hosted_modes() {
    for open in [true, false] {
        let f = fixture(open);
        let access = f.ctx.access();
        let ada = person("ada", &[]);
        let visible = access.visible(&ada);
        assert!(visible.doc(Path::new("doc/product/alpha/index.md")));
        assert!(!visible.doc(Path::new("doc/product/gone/index.md")));
        assert_eq!(access.role_of_id(&ada.id, "gone"), None);
        for id in [None, Some("gone")] {
            let why = access
                .require_for_id(&ada, id, Action::ReadDocuments, false)
                .unwrap_err();
            assert_eq!(
                denied_response(&why),
                ApiResponse::error(404, "not_found", NOT_FOUND_MESSAGE)
            );
        }
    }
}

#[test]
fn test_grants_use_request_or_stored_groups_and_refresh_next_request() {
    let f = fixture(false);
    let records = Records::of(&f.ctx).unwrap();
    let bo = person("bo", &["team"]);
    people::upsert_person(&records, &bo, chrono::Utc::now()).unwrap();
    records
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO group_grants VALUES ('alpha', 'team', 'editor', 'ada', 'today');
         INSERT INTO role_grants VALUES ('alpha', 'bo', 'commenter', 'ada', 'today');
         INSERT INTO role_grants VALUES ('alpha', 'unseen', 'owner', 'ada', 'today');",
            )
        })
        .unwrap();
    let access = f.ctx.access();
    assert_eq!(access.role_of(&bo, "alpha"), Some(FeatureRole::Editor));
    assert_eq!(
        access.role_of(&person("bo", &[]), "alpha"),
        Some(FeatureRole::Commenter)
    );
    assert_eq!(
        access.role_of_id(&bo.id, "alpha"),
        Some(FeatureRole::Editor)
    );
    assert_eq!(
        access.role_of_id(&PersonId("unseen".into()), "alpha"),
        Some(FeatureRole::Owner)
    );
    assert_eq!(
        access.role_of_id(&PersonId("other".into()), "alpha"),
        Some(FeatureRole::Viewer)
    );
    records
        .write(|tx| tx.execute_batch("DELETE FROM group_grants"))
        .unwrap();
    assert_eq!(
        f.ctx.access().role_of_id(&bo.id, "alpha"),
        Some(FeatureRole::Commenter)
    );
}

#[test]
fn test_planner_levels_control_standalone_edits() {
    let f = fixture(false);
    let bo = person("bo", &[]);
    let target = Target::Standalone;
    assert_eq!(
        f.ctx
            .access()
            .require(&bo, &target, Action::EditDocuments, false),
        Err(AccessDenied::RoleTooLow {
            needed: FeatureRole::Editor
        })
    );
    let records = Records::of(&f.ctx).unwrap();
    records
        .write(|tx| tx.execute_batch("INSERT INTO levels VALUES ('bo', 'owner', 'ada', 'today')"))
        .unwrap();
    let access = f.ctx.access();
    assert!(access
        .require(&bo, &target, Action::EditDocuments, false)
        .is_ok());
    assert!(access
        .require(&bo, &target, Action::GrantRoles, false)
        .is_err());
    let ada = person("ada", &[]);
    assert_eq!(access.role_of(&ada, "alpha"), Some(FeatureRole::Owner));
    assert_eq!(access.role_of(&bo, "alpha"), Some(FeatureRole::Viewer));
    assert_eq!(
        access.require(&ada, &Target::ProjectWide, Action::EditDocuments, false),
        Err(AccessDenied::ReadOnlyDocument)
    );
}

#[test]
fn test_open_planner_owns_existing_features_and_standalone_plans() {
    let f = fixture(true);
    let access = f.ctx.access();
    let visitor = person("visitor", &[]);
    assert_eq!(access.role_of(&visitor, "alpha"), Some(FeatureRole::Owner));
    assert!(access
        .require(&visitor, &Target::Standalone, Action::GrantRoles, false)
        .is_ok());
    assert_eq!(
        access.require(&visitor, &Target::ProjectWide, Action::EditDocuments, false),
        Err(AccessDenied::ReadOnlyDocument)
    );
}

#[test]
fn test_member_push_reaches_each_signed_in_tab_only_for_existing_features() {
    use crate::plan_server::hosted::push;
    use crate::plan_server::ids::BrowserId;
    use crate::plan_server::wire::message::PlanMessage;
    use std::sync::mpsc::TryRecvError;

    let f = fixture(false);
    let browser = BrowserId::mint().unwrap();
    let anonymous = f.ctx.hub().register(&f.ctx.conn_ctx(browser.clone()));
    let mut tabs = Vec::new();
    for id in ["bo", "bo", "carol"] {
        let mut tab = f.ctx.conn_ctx(browser.clone());
        tab.person = Some(Arc::new(person(id, &[])));
        tabs.push(f.ctx.hub().register(&tab));
    }
    let msg = PlanMessage::MembersChanged {
        feature: "alpha".into(),
    };
    push::to_members(&f.ctx, "gone", &msg);
    for tab in &tabs {
        assert_eq!(tab.try_recv(), Err(TryRecvError::Empty));
    }
    push::to_members(&f.ctx, "alpha", &msg);
    assert_eq!(anonymous.try_recv(), Err(TryRecvError::Empty));
    for tab in tabs {
        assert_eq!(tab.try_recv().unwrap().as_str(), msg.to_frame());
    }
}

#[test]
fn test_signed_in_standalone_permissions_by_level() {
    let f = fixture(false);
    Records::of(&f.ctx)
        .unwrap()
        .write(|tx| tx.execute_batch("INSERT INTO levels VALUES ('bo', 'owner', 'ada', 'today')"))
        .unwrap();
    let access = f.ctx.access();
    for (id, has_level) in [("ada", true), ("bo", true), ("cy", false)] {
        let person = person(id, &[]);
        for (action, needed) in [
            (Action::MarkSettled, FeatureRole::Owner),
            (Action::RequestReview, FeatureRole::Owner),
            (Action::EditDocuments, FeatureRole::Editor),
        ] {
            let expected = if has_level {
                Ok(())
            } else {
                Err(AccessDenied::RoleTooLow { needed })
            };
            assert_eq!(
                access.require(&person, &Target::Standalone, action, false),
                expected,
                "{id} {action:?}"
            );
        }
        assert_eq!(
            access.require(&person, &Target::Standalone, Action::GrantRoles, false),
            Err(AccessDenied::RoleTooLow {
                needed: FeatureRole::Owner
            })
        );
    }
}
