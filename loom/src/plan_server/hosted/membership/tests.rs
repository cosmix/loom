use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use serde_json::{json, Value};
use tempfile::TempDir;

use super::routes::{change_grant, roles_view, Change, SetRole};
use super::store::claim_pending_grants;
use super::{
    after_install, creation, install, on_change, MembershipChange, MembershipChangeKind,
    RoleSubject,
};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::config::{HostedConfig, ProviderKind};
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{people, schema, Records};
use crate::plan_server::request::ApiResponse;
use crate::plan_server::watch::apply_batch;
use crate::planning::runtime::runtime_paths_under;
use crate::planning::watch::Batch;
use crate::test_git::TestRepo;

struct Fixture {
    records: Records,
    config: HostedConfig,
    _dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let records = Records::open(dir.path(), &schema::all_parts()).unwrap();
        let mut config = HostedConfig::for_tests(dir.path().into());
        config.superowners.push("ada".into());
        Self {
            records,
            config,
            _dir: dir,
        }
    }

    fn person(&self, id: &str, name: &str, email: &str, groups: &[&str]) -> Person {
        let person = Person {
            id: PersonId(id.into()),
            display_name: name.into(),
            email: Some(email.into()),
            avatar: None,
            groups: groups.iter().map(|name| (*name).into()).collect(),
        };
        people::upsert_person(&self.records, &person, Utc::now()).unwrap();
        person
    }

    fn set(&self, actor: &Person, who: &str, role: FeatureRole) -> Result<Change, ApiResponse> {
        let role: SetRole = serde_json::from_value(json!({
            "feature": "alpha", "who": who, "role": role,
        }))
        .unwrap();
        self.records
            .write(|tx| change_grant(tx, &self.config, actor, &role))
            .unwrap()
    }

    fn into_context(self) -> (TempDir, PlanContext) {
        let Self {
            records,
            config,
            _dir: dir,
        } = self;
        let root = dir.path();
        let _user_config = crate::user_config::redirect_user_config(root.join("config.toml"));
        let ctx = PlanContext::unloaded(
            root.to_path_buf(),
            runtime_paths_under(root, root).unwrap(),
            BindInfo::hosted(config.listen, &config),
            Default::default(),
        )
        .unwrap();
        ctx.load_project(ReadOnly::from_problems(vec![])).unwrap();
        let hosted = Hosted {
            gate: IdentityGate::new(&config, None),
            config: Arc::new(config),
            records: Arc::new(records),
            leases: Default::default(),
        };
        assert!(ctx.hosted.set(hosted).is_ok());
        (dir, ctx)
    }
}

fn error_of(result: Result<Change, ApiResponse>) -> Value {
    let response = result.err().expect("change should be refused");
    serde_json::from_slice::<Value>(&response.body).unwrap()["error"].clone()
}

#[test]
fn test_change_role_checks_direct_grants_and_protects_owners() {
    use FeatureRole::{Commenter, Editor, Owner, Viewer};

    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    let bo = f.person("bo", "Bo", "bo@example.com", &["design"]);
    assert!(matches!(f.set(&ada, "bo", Owner), Ok(Change::Grant(_))));
    assert_eq!(error_of(f.set(&ada, "bo", Editor)), "owner_protected");
    assert!(matches!(f.set(&ada, "bo", Owner), Ok(Change::Unchanged)));
    assert!(matches!(
        f.set(&bo, "BO@example.com", Commenter),
        Ok(Change::Grant(_))
    ));
    assert!(matches!(f.set(&ada, "ada", Viewer), Ok(Change::Unchanged)));
    assert_eq!(error_of(f.set(&bo, "ada", Editor)), "forbidden_role");
    assert_eq!(error_of(f.set(&bo, "bo", Editor)), "forbidden_role");
    assert!(matches!(f.set(&bo, "bo", Viewer), Ok(Change::Grant(_))));
    assert_eq!(error_of(f.set(&bo, "bo", Viewer)), "forbidden_role");

    let view = roles_view(&f.records, "alpha", false).unwrap();
    assert!(view.owners.is_empty());
    assert!(view.grants.is_empty());
    assert_eq!(
        view.log.iter().map(|row| row.role).collect::<Vec<_>>(),
        [Viewer, Commenter, Owner]
    );
    assert!(view.groups_known);
}

#[test]
fn test_set_role_matches_case_folded_email_or_exact_id() {
    use FeatureRole::{Editor, Owner, Viewer};

    let mut f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    let bo = f.person("Bo", "Bo", "BÖ@example.com", &[]);
    assert!(matches!(
        f.set(&ada, "bö@EXAMPLE.com", Editor),
        Ok(Change::Grant(_))
    ));
    f.config.provider.as_mut().unwrap().kind = ProviderKind::EntraAppProxy;
    assert!(matches!(
        f.set(&ada, "BÖ@example.com", Owner),
        Ok(Change::Pending)
    ));
    assert!(matches!(f.set(&ada, "bo", Owner), Ok(Change::Pending)));
    let view = roles_view(&f.records, "alpha", true).unwrap();
    assert_eq!(view.grants[0].person.id, bo.id.0);
    assert_eq!(view.grants[0].role, Editor);
    assert!(view.owners.is_empty());
    assert_eq!(view.pending.len(), 2);
    assert!(matches!(
        f.set(&ada, "BÖ@example.com", Viewer),
        Ok(Change::Pending)
    ));
    assert!(matches!(f.set(&ada, "Bo", Owner), Ok(Change::Grant(_))));
}

#[test]
fn test_set_role_rolls_back_grant_if_audit_write_fails() {
    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    f.person("bo", "Bo", "bo@example.com", &[]);
    f.records
        .write(|tx| {
            tx.execute_batch(
                "CREATE TRIGGER reject_log BEFORE INSERT ON role_log BEGIN
            SELECT RAISE(ABORT, 'log unavailable');
         END;",
            )
        })
        .unwrap();
    let role: SetRole = serde_json::from_value(json!({
        "feature": "alpha", "who": "bo", "role": "editor",
    }))
    .unwrap();
    assert!(f
        .records
        .write(|tx| change_grant(tx, &f.config, &ada, &role))
        .is_err());
    let view = roles_view(&f.records, "alpha", true).unwrap();
    assert!(view.grants.is_empty());
    assert!(view.log.is_empty());
}

#[test]
fn test_list_roles_sorts_grants_and_keeps_unknown_people() {
    use FeatureRole::{Commenter, Editor};

    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    f.person("bo", "A editor", "bo@example.com", &[]);
    f.person("cy", "A commenter", "cy@example.com", &[]);
    assert!(f.set(&ada, "cy", Commenter).is_ok());
    assert!(f.set(&ada, "bo", Editor).is_ok());
    assert!(matches!(
        f.set(&ada, "DEE@EXAMPLE.COM", Editor),
        Ok(Change::Pending)
    ));
    f.records.write(|tx| tx.execute(
        "INSERT INTO role_grants VALUES ('alpha', 'missing', 'editor', 'ada', '2026-01-01T00:00:00Z')",
        [],
    )).unwrap();
    let view = roles_view(&f.records, "alpha", true).unwrap();
    let ids: Vec<_> = view
        .grants
        .iter()
        .map(|row| row.person.id.as_str())
        .collect();
    assert_eq!(ids, ["bo", "missing", "cy"]);
    assert_eq!(view.grants[1].person.display_name, "missing");
    assert_eq!(view.pending[0].invitee, "dee@example.com");
    assert!(view.log[0].subject_person.is_none());
    assert_eq!(view.log[1].subject_person.as_ref().unwrap().id, "bo");
    assert!(!view.groups_known);
}

#[test]
fn test_claim_pending_grants_after_email_change() {
    use FeatureRole::{Commenter, Editor, Owner};

    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    assert!(matches!(f.set(&ada, "Bo", Commenter), Ok(Change::Pending)));
    assert!(matches!(
        f.set(&ada, "BÖ@Example.com", Editor),
        Ok(Change::Pending)
    ));
    let bo = f.person("Bo", "Bo", "old@example.com", &[]);
    let claim = || {
        f.records
            .write(|tx| claim_pending_grants(tx, &bo.id, true))
            .unwrap()
    };
    assert_eq!(
        claim().into_iter().collect::<Vec<_>>(),
        [(
            "alpha".to_owned(),
            (Commenter, MembershipChangeKind::Granted)
        )]
    );
    assert!(matches!(f.set(&ada, "Bo", Owner), Ok(Change::Grant(_))));

    let before = roles_view(&f.records, "alpha", false).unwrap();
    assert_eq!(before.pending[0].invitee, "bö@example.com");
    let mut updated = bo.clone();
    updated.email = Some("BÖ@example.com".into());
    assert!(people::upsert_person(&f.records, &updated, Utc::now()).unwrap());
    assert!(claim().is_empty());

    let after = roles_view(&f.records, "alpha", false).unwrap();
    assert!(after.pending.is_empty());
    assert_eq!(after.owners[0].person.id, "Bo");
    assert_eq!(after.log.len(), before.log.len());
    assert_eq!(after.log[1].subject, "Bo");
    assert_eq!(after.log[1].role, Editor);
    assert_eq!(after.log[1].at, before.log[1].at);
    assert!(claim().is_empty());
}

#[test]
fn test_claim_pending_id_and_email_use_highest_role_for_feature() {
    use FeatureRole::{Commenter, Editor};

    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    assert!(matches!(f.set(&ada, "bo", Commenter), Ok(Change::Pending)));
    assert!(matches!(
        f.set(&ada, "bo@example.com", Editor),
        Ok(Change::Pending)
    ));
    let bo = f.person("bo", "Bo", "bo@example.com", &[]);
    let grants = f
        .records
        .write(|tx| claim_pending_grants(tx, &bo.id, true))
        .unwrap();
    assert_eq!(
        grants.into_iter().collect::<Vec<_>>(),
        [("alpha".to_owned(), (Editor, MembershipChangeKind::Granted))]
    );

    let view = roles_view(&f.records, "alpha", false).unwrap();
    assert!(view.pending.is_empty());
    assert_eq!(view.grants.len(), 1);
    assert_eq!(view.grants[0].role, Editor);
    let subjects: Vec<_> = view.log.iter().map(|row| row.subject.as_str()).collect();
    assert_eq!(subjects, ["bo", "bo"]);
}

#[test]
fn test_claim_pending_grants_by_exact_id_when_email_is_disabled() {
    use FeatureRole::{Commenter, Editor};

    let mut f = Fixture::new();
    f.config.provider.as_mut().unwrap().kind = ProviderKind::EntraAppProxy;
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    assert!(matches!(f.set(&ada, "Bo", Commenter), Ok(Change::Pending)));
    assert!(matches!(
        f.set(&ada, "bo@example.com", Editor),
        Ok(Change::Pending)
    ));
    let bo = f.person("Bo", "Bo", "bo@example.com", &[]);
    let grants = f
        .records
        .write(|tx| claim_pending_grants(tx, &bo.id, f.config.email_identifies()))
        .unwrap();
    assert_eq!(
        grants.into_iter().collect::<Vec<_>>(),
        [(
            "alpha".to_owned(),
            (Commenter, MembershipChangeKind::Granted)
        )]
    );
    let view = roles_view(&f.records, "alpha", false).unwrap();
    assert_eq!(view.grants[0].person.id, "Bo");
    assert_eq!(view.grants[0].role, Commenter);
    assert_eq!(view.pending[0].invitee, "bo@example.com");
    assert_eq!(view.pending[0].role, Editor);
}

#[test]
fn test_claim_pending_grants_rolls_back_if_audit_update_fails() {
    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    assert!(matches!(
        f.set(&ada, "bo@example.com", FeatureRole::Editor),
        Ok(Change::Pending)
    ));
    let bo = f.person("bo", "Bo", "bo@example.com", &[]);
    f.records
        .write(|tx| {
            tx.execute_batch(
                "CREATE TRIGGER reject_claim BEFORE UPDATE ON role_log BEGIN
            SELECT RAISE(ABORT, 'log unavailable');
         END;",
            )
        })
        .unwrap();

    assert!(f
        .records
        .write(|tx| claim_pending_grants(tx, &bo.id, true))
        .is_err());
    let view = roles_view(&f.records, "alpha", false).unwrap();
    assert!(view.grants.is_empty());
    assert_eq!(view.pending[0].invitee, "bo@example.com");
    assert_eq!(view.log[0].subject, "bo@example.com");
}

fn write_document(root: &Path, path: &str) -> Batch {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "# Alpha\n").unwrap();
    Batch {
        added: vec![path.into()],
        ..Batch::default()
    }
}

#[test]
fn test_fulfil_pending_creation_when_vision_follows_section() {
    let f = Fixture::new();
    TestRepo::builder().init_in(f._dir.path());
    let creator = f.person("bo", "Bo", "bo@example.com", &[]);
    let (dir, ctx) = f.into_context();
    install(&ctx);
    creation::record_pending(&ctx, &creator.id, "alpha", "kickoff-1").unwrap();

    let section = write_document(dir.path(), "doc/product/alpha/section_01.md");
    apply_batch(&ctx, &section);
    assert!(ctx.project().tree.feature_names().contains("alpha"));
    assert_eq!(
        creation::pending_of(&ctx, "alpha").as_ref(),
        Some(&creator.id)
    );
    assert_eq!(
        ctx.access().role_of(&creator, "alpha"),
        Some(FeatureRole::Viewer)
    );

    let vision = write_document(dir.path(), "doc/product/alpha/index.md");
    apply_batch(&ctx, &vision);
    assert_eq!(creation::pending_of(&ctx, "alpha"), None);
    assert_eq!(
        ctx.access().role_of(&creator, "alpha"),
        Some(FeatureRole::Owner)
    );
}

fn record_changes(ctx: &PlanContext) -> Arc<Mutex<Vec<MembershipChange>>> {
    let changes = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&changes);
    on_change(
        ctx,
        Box::new(move |_, change| {
            recorded.lock().unwrap().push(change.clone());
        }),
    );
    changes
}

#[test]
fn test_claim_keeps_grant_without_publishing_for_missing_feature() {
    let f = Fixture::new();
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    assert!(matches!(
        f.set(&ada, "bo", FeatureRole::Editor),
        Ok(Change::Pending)
    ));
    let bo = f.person("bo", "Bo", "bo@example.com", &[]);
    let (_dir, ctx) = f.into_context();
    let changes = record_changes(&ctx);

    after_install(&ctx);

    let view = roles_view(&ctx.hosted().unwrap().records, "alpha", false).unwrap();
    assert!(view.pending.is_empty());
    assert_eq!(view.grants[0].person.id, bo.id.0);
    assert_eq!(view.grants[0].role, FeatureRole::Editor);
    assert!(changes.lock().unwrap().is_empty());
}

#[test]
fn test_claim_publishes_role_changed_for_raised_direct_grant() {
    use FeatureRole::{Commenter, Editor};

    let f = Fixture::new();
    write_document(f._dir.path(), "doc/product/alpha/index.md");
    let ada = f.person("ada", "Ada", "ada@example.com", &[]);
    assert!(matches!(
        f.set(&ada, "bo@example.com", Editor),
        Ok(Change::Pending)
    ));
    f.person("bo", "Bo", "old@example.com", &[]);
    assert!(matches!(f.set(&ada, "bo", Commenter), Ok(Change::Grant(_))));
    let bo = f.person("bo", "Bo", "bo@example.com", &[]);
    let (_dir, ctx) = f.into_context();
    let changes = record_changes(&ctx);

    after_install(&ctx);

    assert_eq!(
        changes.lock().unwrap().as_slice(),
        [MembershipChange {
            feature: "alpha".into(),
            subject: RoleSubject::Person(bo.id),
            kind: MembershipChangeKind::RoleChanged,
            role: Editor,
            actor: None,
        }]
    );
    let view = roles_view(&ctx.hosted().unwrap().records, "alpha", false).unwrap();
    assert!(view.pending.is_empty());
    assert_eq!(view.grants[0].role, Editor);
    assert_eq!(view.log.len(), 2);
    assert_eq!(view.log[1].subject, "bo");
}

#[test]
fn test_new_person_claim_notifies_once_only_for_an_existing_feature() {
    for exists in [false, true] {
        let f = Fixture::new();
        if exists {
            write_document(f._dir.path(), "doc/product/alpha/index.md");
        }
        let ada = f.person("ada", "Ada", "ada@example.com", &[]);
        assert!(matches!(
            f.set(&ada, "bo", FeatureRole::Editor),
            Ok(Change::Pending)
        ));
        let bo = f.person("bo", "Bo", "bo@example.com", &[]);
        let (_dir, ctx) = f.into_context();
        install(&ctx);
        let changes = record_changes(&ctx);

        people::new_person_seen(&ctx, &bo);
        people::new_person_seen(&ctx, &bo);

        let view = roles_view(&ctx.hosted().unwrap().records, "alpha", false).unwrap();
        assert!(view.pending.is_empty());
        assert_eq!(view.grants[0].role, FeatureRole::Editor);
        let changes = changes.lock().unwrap();
        assert_eq!(changes.len(), usize::from(exists));
        if exists {
            assert_eq!(changes[0].feature, "alpha");
            assert_eq!(changes[0].subject, RoleSubject::Person(bo.id));
        }
    }
}

#[test]
fn test_superowner_warnings_name_each_email_when_email_cannot_identify() {
    use crate::plan_server::hosted::oplog::OpEvent;

    let mut config = Fixture::new().config;
    config
        .superowners
        .extend(["Ada@example.com".into(), "bo@example.com".into()]);
    assert_eq!(super::levels::superowner_warnings(&config).count(), 0);

    config.provider.as_mut().unwrap().kind = ProviderKind::EntraAppProxy;
    let messages: Vec<_> = super::levels::superowner_warnings(&config)
        .map(|event| match event {
            OpEvent::Warning { message } => message,
            _ => panic!("expected an operator warning"),
        })
        .collect();
    assert_eq!(
        messages,
        [
            "plan.superowners: Ada@example.com cannot match anyone under entra-app-proxy",
            "plan.superowners: bo@example.com cannot match anyone under entra-app-proxy"
        ]
    );
}
