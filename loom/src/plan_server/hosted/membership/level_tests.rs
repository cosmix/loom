use std::path::Path;
use std::sync::{Arc, Barrier, OnceLock};
use std::thread;

use chrono::Utc;
use serde_json::{json, Value};

use super::levels::{level_of, level_of_id, PlannerLevel};
use super::{install, level_store, prepare_first_raise, routes};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::{HostedConfig, ProviderKind};
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::hosted::oplog::OpEvent;
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{people, schema, Records};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::Method;
use crate::planning::runtime::runtime_paths_under;
use crate::web_server::http::parse_head;

fn context(config: HostedConfig, records: Records) -> Arc<PlanContext> {
    let root = config.repository.clone();
    let _user_config = crate::user_config::redirect_user_config(root.join("config.toml"));
    let runtime = runtime_paths_under(&root, &root).unwrap();
    let ctx = PlanContext::unloaded(
        root,
        runtime,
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
    Arc::new(ctx)
}

fn fixture(config: HostedConfig, dir: &Path) -> Arc<PlanContext> {
    context(config, Records::open(dir, &schema::all_parts()).unwrap())
}

fn see_person(ctx: &PlanContext, id: &str) -> Person {
    let person = Person {
        id: PersonId(id.into()),
        display_name: id.into(),
        email: Some(format!("{id}@example.com")),
        avatar: None,
        groups: vec![],
    };
    people::upsert_person(&ctx.hosted().unwrap().records, &person, Utc::now()).unwrap();
    person
}

fn call(
    ctx: &Arc<PlanContext>,
    actor: Person,
    method: Method,
    path: &str,
    body: Value,
) -> ApiResponse {
    let route = routes()
        .into_iter()
        .find(|route| route.method == method && route.path == path)
        .unwrap();
    let verb = if method == Method::Post {
        "POST"
    } else {
        "GET"
    };
    let head = parse_head(format!("{verb} {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
        .unwrap()
        .unwrap();
    (route.handler)(&ApiRequest {
        ctx,
        person: Some(Arc::new(actor)),
        sign_out_url: None,
        head: &head,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        query: Default::default(),
        body: body.to_string().into_bytes(),
    })
}

#[test]
fn test_first_raise_admits_one_of_two_concurrent_people() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = fixture(HostedConfig::for_tests(dir.path().into()), dir.path());
    let ada = see_person(&ctx, "ada");
    let bo = see_person(&ctx, "bo");
    assert_eq!(level_of_id(&ctx, &ada.id), None);
    let ready = Barrier::new(2);
    let outcomes = thread::scope(|scope| {
        let first = scope.spawn(|| {
            ready.wait();
            level_of(&ctx, &ada)
        });
        ready.wait();
        [level_of(&ctx, &bo), first.join().unwrap()]
    });
    assert!(outcomes.contains(&Some(PlannerLevel::Superowner)));
    assert!(outcomes.contains(&None));
    let hosted = ctx.hosted().unwrap();
    let log = hosted.records.read(level_store::recent_log).unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].actor, None);
    assert_eq!(log[0].level, Some(PlannerLevel::Superowner));
    assert!(prepare_first_raise(hosted).unwrap().is_none());
}

#[test]
fn test_install_warns_only_when_first_sign_in_can_raise() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = HostedConfig::for_tests(dir.path().into());
    let ctx = fixture(config.clone(), dir.path());
    let warning = prepare_first_raise(ctx.hosted().unwrap()).unwrap();
    assert!(
        matches!(warning, Some(OpEvent::Warning { message }) if message ==
        "no superowner yet: the next person to sign in becomes superowner; set plan.superowners to choose")
    );
    drop(ctx);

    config.superowners.push("absent".into());
    let ctx = fixture(config.clone(), dir.path());
    install(&ctx);
    assert!(prepare_first_raise(ctx.hosted().unwrap())
        .unwrap()
        .is_none());
    drop(ctx);

    config.superowners.clear();
    let ctx = fixture(config, dir.path());
    assert!(prepare_first_raise(ctx.hosted().unwrap())
        .unwrap()
        .is_none());
    let ada = see_person(&ctx, "ada");
    assert_eq!(level_of(&ctx, &ada), None);
}

#[test]
fn test_configured_superowners_use_only_stable_ids_with_entra() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = HostedConfig::for_tests(dir.path().into());
    config.superowners = vec!["ADA@EXAMPLE.COM".into(), "bo".into()];
    let ctx = fixture(config.clone(), dir.path());
    let ada = see_person(&ctx, "ada");
    let bo = see_person(&ctx, "bo");
    assert_eq!(level_of(&ctx, &ada), Some(PlannerLevel::Superowner));
    assert_eq!(level_of_id(&ctx, &ada.id), Some(PlannerLevel::Superowner));
    drop(ctx);

    config.provider.as_mut().unwrap().kind = ProviderKind::EntraAppProxy;
    let ctx = fixture(config, dir.path());
    assert_eq!(level_of(&ctx, &ada), None);
    assert_eq!(level_of_id(&ctx, &ada.id), None);
    assert_eq!(level_of(&ctx, &bo), Some(PlannerLevel::Superowner));
    assert_eq!(level_of_id(&ctx, &bo.id), Some(PlannerLevel::Superowner));
}

#[test]
fn test_levels_reset_raises_a_returning_person_and_keeps_roles() {
    let dir = tempfile::tempdir().unwrap();
    let config = HostedConfig::for_tests(dir.path().into());
    let ctx = fixture(config.clone(), dir.path());
    let ada = see_person(&ctx, "ada");
    let bo = see_person(&ctx, "bo");
    assert_eq!(level_of(&ctx, &ada), Some(PlannerLevel::Superowner));
    ctx.hosted()
        .unwrap()
        .records
        .write(|tx| {
            tx.execute(
                "INSERT INTO role_grants VALUES ('alpha', 'bo', 'owner', 'ada', 'today')",
                [],
            )
        })
        .unwrap();
    drop(ctx);

    let mut parts = schema::all_parts();
    let levels = parts.iter_mut().find(|part| part.name == "levels").unwrap();
    static UPDATED_SQL: OnceLock<String> = OnceLock::new();
    levels.sql = UPDATED_SQL.get_or_init(|| format!("{}\n-- new schema version", levels.sql));
    let records = Records::open(dir.path(), &parts).unwrap();
    assert_eq!(records.reset_parts(), &["levels"]);
    let ctx = context(config, records);
    assert_eq!(level_of_id(&ctx, &ada.id), None);
    assert_eq!(level_of(&ctx, &bo), Some(PlannerLevel::Superowner));
    let role: String = ctx
        .hosted()
        .unwrap()
        .records
        .read(|conn| {
            conn.query_row(
                "SELECT role FROM role_grants WHERE person_id = 'bo'",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(role, "owner");
}

#[test]
fn test_levels_list_includes_unseen_configured_people_and_committed_log() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = HostedConfig::for_tests(dir.path().into());
    config.superowners = vec!["ADA@EXAMPLE.COM".into(), "Zed".into()];
    let ctx = fixture(config, dir.path());
    let ada = see_person(&ctx, "ada");
    let viewer = see_person(&ctx, "bert");
    let owner = see_person(&ctx, "cy");
    let set = |actor, level| {
        call(
            &ctx,
            actor,
            Method::Post,
            "/api/levels/set",
            json!({ "person": owner.id, "level": level }),
        )
    };
    assert_eq!(set(viewer.clone(), "owner").status, 403);
    assert_eq!(set(ada.clone(), "owner").status, 200);
    assert_eq!(set(ada, "owner").status, 200);
    let response = call(&ctx, viewer, Method::Get, "/api/levels", Value::Null);
    assert_eq!(response.status, 200);
    let view: Value = serde_json::from_slice(&response.body).unwrap();
    let people = view["people"].as_array().unwrap();
    let ids: Vec<_> = people
        .iter()
        .map(|row| row["person"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["ada", "Zed", "cy", "bert"]);
    assert_eq!(people[0]["configured"], true);
    assert_eq!(people[1]["configured"], true);
    assert_eq!(people[2]["level"], "owner");
    assert_eq!(view["may_manage"], false);
    let log = view["log"].as_array().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["actor"]["id"], "ada");
    assert_eq!(log[0]["subject_person"]["id"], "cy");
}

#[test]
fn test_concurrent_step_downs_keep_one_superowner() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = fixture(HostedConfig::for_tests(dir.path().into()), dir.path());
    let ada = see_person(&ctx, "ada");
    let bo = see_person(&ctx, "bo");
    assert_eq!(level_of(&ctx, &ada), Some(PlannerLevel::Superowner));
    let set = |actor, subject: &PersonId, level| {
        call(
            &ctx,
            actor,
            Method::Post,
            "/api/levels/set",
            json!({ "person": subject, "level": level }),
        )
    };
    assert_eq!(set(ada.clone(), &bo.id, "superowner").status, 200);
    let ready = Barrier::new(2);
    let mut statuses = thread::scope(|scope| {
        let first = scope.spawn(|| {
            ready.wait();
            set(ada.clone(), &ada.id, "none").status
        });
        ready.wait();
        [
            set(bo.clone(), &bo.id, "none").status,
            first.join().unwrap(),
        ]
    });
    statuses.sort();
    assert_eq!(statuses, [200, 409]);
}
