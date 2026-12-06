use super::*;
use crate::fs::docs_root::DocsRoot;
use crate::plan_server::collab::doc_key::live_path;
use crate::plan_server::collab::reviews::answers::{answer, AnswerInput};
use crate::plan_server::collab::reviews::state::ReviewState;
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{open::nickname_person, IdentityGate};
use crate::plan_server::ids::{BrowserId, ConnId};
use crate::plan_server::live::docs::{Peer, WriteOutcome, WriteReason};
use crate::plan_server::live::versions::VersionId;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::schema;
use crate::plan_server::tests::support::{project, WAIT};
use crate::plan_server::watch;
use crate::planning::runtime::runtime_paths_under;
use std::sync::{mpsc::Receiver, Arc};

const PLAN: &str = "doc/plans/alpha/PLAN-first.md";
const BRIEF: &str = "doc/plans/alpha/briefs/first/common.md";

fn hosted_context() -> Arc<PlanContext> {
    let dir = project();
    let root = dir.path();
    let brief = root.join(BRIEF);
    fs::create_dir_all(brief.parent().unwrap()).unwrap();
    fs::write(&brief, "# Plan brief\n").unwrap();
    seed_repository(root);
    let mut config = HostedConfig::for_tests(root.to_path_buf());
    config.superowners = vec![OWNER.into()];
    let ctx = Arc::new(
        PlanContext::unloaded(
            root.to_path_buf(),
            runtime_paths_under(root, root).unwrap(),
            BindInfo::hosted(config.listen, &config),
            Default::default(),
        )
        .unwrap(),
    );
    ctx.load_project(ReadOnly::from_problems(Vec::new()))
        .unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(Records::open(root, &schema::all_parts()).unwrap()),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    ctx.services().keep(Arc::new(dir));
    PlanContext::install_hub_hooks(&ctx);
    crate::plan_server::files::install(&ctx);
    crate::plan_server::collab::reviews::install(&ctx);
    crate::plan_server::live::install(&ctx);
    ctx
}

fn approve_document(ctx: &PlanContext, doc: &str) -> VersionId {
    let person = nickname_person(&PersonId(OWNER.into()), "Owner").unwrap();
    let path = live_path(Path::new(doc), &DocsRoot::default()).unwrap();
    let version = panel::versions(ctx)
        .unwrap()
        .pin_current(path, Author::Person(person.id.clone()))
        .unwrap();
    let panel = answer(
        ctx,
        &person,
        &panel::ReviewDocument::load(ctx, doc).unwrap(),
        &AnswerInput {
            verdict: records::Verdict::Approve,
            version: Some(&version.0),
            note: None,
            body: None,
            client_id: "approval",
        },
    )
    .unwrap();
    assert_eq!(panel.reviewers[0].state, ReviewState::Approved);
    version
}

fn viewer_frames(ctx: &PlanContext) -> Receiver<Arc<String>> {
    let mut tab = ctx.conn_ctx(BrowserId::mint().unwrap());
    tab.person = Some(
        nickname_person(&PersonId("viewer".into()), "Viewer")
            .unwrap()
            .into(),
    );
    ctx.hub().register(&tab)
}

fn stale_panel(frames: &Receiver<Arc<String>>, doc: &str) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "no stale review panel for {doc}");
        let text = frames
            .recv_timeout(remaining)
            .expect("wait for a stale review panel");
        let frame: Value = serde_json::from_str(&text).unwrap();
        if frame["type"] == "reviews"
            && frame["event"] == "panel"
            && frame["feature"] == "alpha"
            && frame["doc_path"] == doc
            && frame["panel"]["reviewers"][0]["state"] == "stale"
        {
            return frame["panel"].clone();
        }
    }
}

#[test]
fn test_review_panel_pushes_stale_approval_after_live_write() {
    let ctx = hosted_context();
    let previous = approve_document(&ctx, DOC);
    let frames = viewer_frames(&ctx);
    let live = ctx.services().live().unwrap();
    let person = PersonId(OWNER.into());
    let peer = Peer {
        conn: ConnId(42),
        person: person.clone(),
    };
    live.docs.open(&peer, REL).unwrap();
    let path = Path::new(REL);
    let edited = "# Scope\n\nEdited in the live document.\n";
    live.docs
        .apply_as(path, Author::Person(person), edited)
        .unwrap();
    assert!(matches!(
        live.docs.write_now(path, WriteReason::CtrlS).unwrap(),
        WriteOutcome::Written { .. } | WriteOutcome::Unchanged
    ));
    let panel = stale_panel(&frames, DOC);
    let version = VersionId(panel["current_version"].as_str().unwrap().into());
    assert_ne!(version, previous);
    assert_eq!(
        live.versions
            .get()
            .unwrap()
            .text_at(path, &version)
            .unwrap(),
        edited
    );
    ctx.stop_workers().unwrap();
}

#[test]
fn test_review_panel_pushes_stale_plan_approval_after_closed_brief_changes_on_disk() {
    let ctx = hosted_context();
    let plan = approve_document(&ctx, PLAN);
    let frames = viewer_frames(&ctx);
    let root = ctx.root();
    let mut watcher = watch::baseline(root.to_path_buf(), ctx.own_writes().clone());
    let live = ctx.services().live().unwrap();
    assert!(live
        .docs
        .text(live_path(Path::new(BRIEF), &DocsRoot::default()).unwrap())
        .is_none());
    fs::write(root.join(BRIEF), "# Edited plan brief\n").unwrap();
    assert!(watcher.poll().unwrap().is_none());
    let batch = watcher.poll().unwrap().unwrap();
    assert_eq!(batch.changed, [Path::new(BRIEF)]);
    watch::apply_batch(&ctx, &batch);
    let panel = stale_panel(&frames, PLAN);
    assert_eq!(panel["current_version"], plan.0);
    ctx.stop_workers().unwrap();
}
