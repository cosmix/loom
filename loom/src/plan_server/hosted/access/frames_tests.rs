use super::{filter_for, FrameFilter, FrameScope};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{schema, Records};
use crate::plan_server::wire::chat::ChatFrame;
use crate::plan_server::wire::kickoff::KickoffDraftView;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::wire::review::ReviewMessage;
use crate::plan_server::wire::summaries::{SummaryPanel, SummaryQuestion};
use crate::plan_session::model::{ChatSnapshot, EndedChat};
use std::{fs, sync::Arc};

const PANEL: &str = include_str!("../../../../../web/src/plan/api/fixtures/summary-panel.json");
const QUESTION: &str =
    include_str!("../../../../../web/src/plan/api/fixtures/summary-question.json");
const SNAPSHOT: &str = include_str!("../../../../../web/src/plan/api/fixtures/chat-snapshot.json");

fn with_context(test: impl FnOnce(&Arc<PlanContext>)) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let _config = crate::user_config::redirect_user_config(root.join("config.toml"));
    fs::create_dir_all(root.join("doc/product/demo")).unwrap();
    fs::write(root.join("doc/product/demo/index.md"), "# Demo\n").unwrap();
    fs::create_dir_all(root.join("doc/plans")).unwrap();
    for slug in ["loom-planner-ui", "loom-rebuilds"] {
        fs::write(root.join(format!("doc/plans/PLAN-{slug}.md")), "# Plan\n").unwrap();
    }
    let config = HostedConfig::for_tests(root.to_owned());
    let bind = BindInfo::hosted(config.listen, &config);
    let ctx = PlanContext::new(
        root.to_owned(),
        ReadOnly::from_problems(vec![]),
        bind,
        Default::default(),
    )
    .unwrap();
    let records = Records::open(root, &schema::all_parts()).unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(records),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    test(&Arc::new(ctx));
}

fn person(id: &str) -> Person {
    Person {
        id: PersonId(id.into()),
        display_name: id.into(),
        email: None,
        avatar: None,
        groups: vec![],
    }
}

fn receive(ctx: &PlanContext, id: &str, msg: &PlanMessage) -> Option<PlanMessage> {
    let recipient = person(id);
    filter_for(ctx, &ctx.access().visible(&recipient), &recipient, msg)
}

#[test]
fn test_open_questions_and_trace_follow_existing_features_for_viewers() {
    with_context(|ctx| {
        let questions = |paths: &[&str]| {
            PlanMessage::Review(ReviewMessage::OpenQuestions {
                counts: paths.iter().map(|p| (p.to_string(), 3)).collect(),
            })
        };
        let demo = "doc/product/demo/index.md";
        let gone = "doc/product/gone/index.md";
        assert_eq!(
            receive(ctx, "bo", &questions(&[demo])),
            Some(questions(&[demo]))
        );
        assert_eq!(
            receive(ctx, "bo", &questions(&[gone, demo])),
            Some(questions(&[demo]))
        );
        let trace = |f: &str| PlanMessage::TraceChanged { feature: f.into() };
        assert_eq!(receive(ctx, "bo", &trace("demo")), Some(trace("demo")));
        assert_eq!(receive(ctx, "bo", &trace("gone")), None);
    });
}

#[test]
fn test_panel_preserves_visible_ids_and_filters_every_nested_list() {
    with_context(|ctx| {
        let mut panel: SummaryPanel = serde_json::from_str(PANEL).unwrap();
        let mut question: SummaryQuestion = serde_json::from_str(QUESTION).unwrap();
        question.ids = vec!["overview/demo/product".into()];
        question.count = 1;
        panel.question = Some(question);
        let frame = |p| PlanMessage::SummaryPanel(Box::new(p));
        let expected = frame(panel.clone());
        assert_eq!(receive(ctx, "bo", &expected), Some(expected.clone()));
        let gone = "overview/gone/product".to_string();
        let mut failure = panel.failed[0].clone();
        failure.id = "plans/missing".into();
        panel.failed.push(failure);
        panel.running.as_mut().unwrap().ids.push(gone.clone());
        panel.queue.push(gone.clone());
        panel.waiting.push(gone.clone());
        panel.incomplete.push(gone.clone());
        panel.terminal_claims.push(gone.clone());
        panel.last.as_mut().unwrap().summaries.push(gone.clone());
        let question = panel.question.as_mut().unwrap();
        question.ids.push(gone.clone());
        question.count += 1;
        assert_eq!(receive(ctx, "bo", &frame(panel.clone())), Some(expected));
        panel.running.as_mut().unwrap().ids = vec![gone.clone()];
        let question = panel.question.as_mut().unwrap();
        question.ids = vec![gone];
        assert_eq!(
            receive(ctx, "bo", &PlanMessage::SummaryQuestion(question.clone())),
            None
        );
        let Some(PlanMessage::SummaryPanel(filtered)) = receive(ctx, "bo", &frame(panel)) else {
            panic!("expected panel");
        };
        assert!(filtered.running.is_none() && filtered.question.is_none());
    });
}

fn store_draft(ctx: &PlanContext, starter: &str) -> KickoffDraftView {
    let id = uuid::Uuid::new_v4().to_string();
    let at = chrono::Utc::now().to_rfc3339();
    let json = serde_json::json!({
        "session": id, "starter": starter, "size": "feature", "live": false,
        "started_at": at, "updated_at": at,
    });
    let dir = ctx.runtime().dir.join("kickoffs");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{id}.json")), json.to_string()).unwrap();
    KickoffDraftView {
        session: id,
        name: None,
        size: crate::plan_session::scope::KickoffSize::Feature,
        problem: None,
        started_at: at.clone(),
        updated_at: at,
        live: false,
    }
}

#[test]
fn test_draft_starters_are_resolved_once_per_send() {
    with_context(|ctx| {
        let filter = FrameFilter::new(ctx);
        let bo = store_draft(ctx, "bo");
        let ada = store_draft(ctx, "ada");
        let list = |drafts| PlanMessage::KickoffDrafts { drafts };
        let msg = list(vec![bo.clone(), ada.clone()]);
        let scope = filter.scope_of(&msg).unwrap();
        let path = ctx
            .runtime()
            .dir
            .join("kickoffs")
            .join(format!("{}.json", bo.session));
        fs::remove_file(path).unwrap();
        assert_eq!(
            filter.for_person(&person("bo"), &scope, &msg),
            Some(list(vec![bo]))
        );
        assert_eq!(
            filter.for_person(&person("ada"), &scope, &msg),
            Some(list(vec![ada]))
        );
        assert_eq!(receive(ctx, "bo", &msg), Some(list(vec![])));
    });
}

#[test]
fn test_previous_kickoff_in_idle_chat_snapshot_reaches_only_its_starter() {
    with_context(|ctx| {
        let draft = store_draft(ctx, "bo");
        let mut snapshot: ChatSnapshot = serde_json::from_str(SNAPSHOT).unwrap();
        let mut session = snapshot.session.take().unwrap();
        session.id = draft.session;
        snapshot.previous = Some(EndedChat {
            session,
            turns: std::mem::take(&mut snapshot.turns),
        });
        snapshot.queue.clear();
        let frame = |view| PlanMessage::Chat(Box::new(ChatFrame::Snapshot(view)));
        let msg = frame(snapshot.clone());
        assert_eq!(super::scope_of(ctx, &msg), FrameScope::All);
        assert_eq!(receive(ctx, "bo", &msg), Some(msg.clone()));
        snapshot.previous = None;
        assert_eq!(receive(ctx, "ada", &msg), Some(frame(snapshot)));
    });
}

#[test]
fn test_tree_filters_nested_entries_by_their_document_and_gap_paths() {
    let json = include_str!("../../../../../web/src/plan/api/fixtures/files-tree-changed.json");
    let expected: PlanMessage = serde_json::from_str(json).unwrap();
    let PlanMessage::TreeChanged(mut tree) = expected.clone() else {
        panic!("expected tree")
    };
    let mut hidden = tree.product[0].children[0].clone();
    hidden.feature = None;
    hidden.path = Some("doc/product/missing/index.md".into());
    tree.product[0].children.push(hidden.clone());
    hidden.target = hidden.path.take();
    tree.knowledge[0].children.push(hidden);
    with_context(|ctx| {
        assert_eq!(
            receive(ctx, "bo", &PlanMessage::TreeChanged(tree)),
            Some(expected)
        );
    });
}

#[test]
fn test_concept_change_checks_feature_page_key_source_and_summary_id() {
    use crate::plan_server::wire::concept::ConceptChanged;
    with_context(|ctx| {
        let visible = ConceptChanged {
            feature: None,
            pages: vec!["demo/product/vision".into(), "plans/loom-rebuilds".into()],
            sources: vec!["doc/product/demo/index.md".into()],
            out_of_date: vec!["overview/demo/product".into()],
        };
        let mut mixed = visible.clone();
        mixed.pages.push("overview/gone/product".into());
        mixed.sources.push("doc/product/gone/index.md".into());
        mixed.out_of_date.push("plans/missing".into());
        let frame = PlanMessage::ConceptChanged;
        assert_eq!(
            receive(ctx, "bo", &frame(mixed.clone())),
            Some(frame(visible))
        );
        mixed.feature = Some("gone".into());
        assert_eq!(receive(ctx, "bo", &frame(mixed)), None);
    });
}

#[test]
fn test_cleared_reaches_every_viewer_before_the_new_session() {
    use crate::plan_session::model::ChatDelta;
    with_context(|ctx| {
        let msg = PlanMessage::Chat(Box::new(ChatFrame::Delta(ChatDelta::Cleared)));
        assert_eq!(super::scope_of(ctx, &msg), FrameScope::All);
        assert_eq!(receive(ctx, "bo", &msg), Some(msg));
    });
}
