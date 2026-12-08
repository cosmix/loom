//! Starts whose first message carries a findings chip.

use std::sync::Arc;

use super::{Fixture, HomeGuard};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::IdentityGate;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{schema, Records};
use crate::plan_session::attachments::{
    format_message, Attachment, AttachmentError, AttachmentKind, FindingsMeta,
};
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};

const LEDGER: (&str, &str) = (
    "doc/plans/demo/findings.md",
    "## F-1 Cache key\n\nStatus: open\n\nThe cache key omits the flags.\n",
);
const TYPED: &str = "Plan a fix.";

fn message(feature: &str, ids: &[&str]) -> String {
    let chip = Attachment {
        kind: AttachmentKind::Findings,
        path: format!("doc/plans/{feature}/findings.md"),
        anchor: None,
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: ids.join("\n"),
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: Some(FindingsMeta {
            feature: feature.into(),
            ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            group: None,
            label: "findings".into(),
        }),
    };
    format_message(TYPED, &[chip])
}

#[test]
#[serial_test::serial]
fn a_findings_chip_starts_the_findings_skill_with_or_without_an_offer() {
    let sent = message("demo", &["F-1"]);
    for offer in [None, Some("plan-follow-ups")] {
        let fixture = Fixture::with_files(&[LEDGER]);

        let guidance = fixture.render(offer, Some(&sent)).unwrap();

        let opening = &guidance.opening_message;
        assert!(
            opening.starts_with("loom plan: any, Findings.\n"),
            "{opening}"
        );
        assert!(opening.contains("loom-plan:findings"), "{opening}");
        assert!(
            opening.contains("The cache key omits the flags."),
            "{opening}"
        );
        assert!(opening.ends_with(&format!("\n\n{sent}")), "{opening}");
        assert!(!opening.contains("This is a hosted session"), "{opening}");
        let typed = std::fs::read_to_string(fixture.session.opening_typed()).unwrap();
        assert_eq!(typed, sent);
        assert_eq!(guidance.display_name, "loom plan: findings");
    }
}

#[test]
#[serial_test::serial]
fn a_message_without_a_findings_chip_stays_the_whole_opening() {
    let fixture = Fixture::with_files(&[LEDGER]);

    let guidance = fixture.render(None, Some("Tighten the vision.")).unwrap();

    assert_eq!(guidance.opening_message, "Tighten the vision.");
    assert!(!fixture.session.opening_typed().exists());
}

#[test]
#[serial_test::serial]
fn an_id_the_ledger_lacks_fails_like_a_missing_document() {
    let fixture = Fixture::with_files(&[LEDGER]);

    let error = fixture
        .render(None, Some(&message("demo", &["F-1", "F-9"])))
        .unwrap_err();

    assert_eq!(error.to_string(), AttachmentError::NotADocument.to_string());
}

#[test]
#[serial_test::serial]
fn the_chips_feature_scopes_a_chat_without_one_and_refuses_another() {
    let fixture = Fixture::with_files(&[LEDGER]);
    let sent = message("demo", &["F-1"]);
    let start = |feature| {
        fixture.provider.authoring_in_feature(
            &fixture.ctx,
            &fixture.session,
            None,
            Some(&sent),
            feature,
        )
    };

    let error = start(Some("other")).unwrap_err().to_string();
    assert!(error.contains("belong to feature demo"), "{error}");

    let opening = start(None).unwrap().opening_message;
    assert!(opening.contains("Feature: demo."), "{opening}");
}

/// A hosted context over `root`, whose runtime lives under it.
fn hosted_context(root: &std::path::Path) -> Arc<PlanContext> {
    let runtime = runtime_paths_under(&root.join("runtime"), root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let config = HostedConfig::for_tests(root.to_owned());
    let bind = BindInfo::hosted(config.listen, &config);
    let ctx =
        PlanContext::unloaded(root.into(), runtime.clone(), bind, Default::default()).unwrap();
    ctx.load_project(ReadOnly::from_problems(Vec::new()))
        .unwrap();
    let records = Records::open(&runtime.dir, &schema::all_parts()).unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(records),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    Arc::new(ctx)
}

#[test]
#[serial_test::serial]
fn a_hosted_findings_opening_sends_changes_to_the_findings_page() {
    let fixture = Fixture::with_files(&[LEDGER]);
    let temp = tempfile::tempdir().unwrap();
    let _home = HomeGuard::set(&temp.path().join("home"));
    let ctx = hosted_context(fixture.ctx.root());

    let guidance = fixture
        .provider
        .authoring_in_feature(
            &ctx,
            &fixture.session,
            None,
            Some(&message("demo", &["F-1"])),
            Some("demo"),
        )
        .unwrap();

    let opening = guidance.opening_message;
    assert!(opening.contains("This is a hosted session"), "{opening}");
}
