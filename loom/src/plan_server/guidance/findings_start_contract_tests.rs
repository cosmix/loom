//! Contract: a chat whose first message carries a findings chip starts the findings skill,
//! whatever offer came with it, and keeps the typed text after the generated opening.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::sync::Arc;

use tempfile::TempDir;

use super::PlanGuidance;
use crate::fs::work_dir::PlanConfig;
use crate::plan_server::context::PlanContext;
use crate::plan_session::attachments::{format_message, Attachment, AttachmentKind, FindingsMeta};
use crate::plan_session::kind::SessionDir;
use crate::planning::guidance::GuidanceModels;
use crate::user_config::UserConfig;

const F1_TEXT: &str = "The cache key omits the feature flags.";
const F2_TEXT: &str = "The weekly report omits the totals row.";
const TYPED: &str = "Plan a fix for these two.";

const FILES: &[(&str, &str)] = &[
    ("doc/product/alpha/index.md", "# Vision\n\nAlpha vision.\n"),
    (
        "doc/plans/alpha/index.md",
        "# Metaplan\n\n## 1. Delivery (`PLAN-delivery.md`)\n",
    ),
    ("doc/plans/alpha/PLAN-delivery.md", "# Plan: delivery\n"),
    (
        "doc/plans/alpha/findings.md",
        "# Findings\n\n\
         ## F-1 Cache key ignores flags\n\nImportance: high\nStatus: open\n\n\
         The cache key omits the feature flags.\n\n\
         ## F-2 Report lacks totals\n\nStatus: open\n\n\
         The weekly report omits the totals row.\n",
    ),
];

struct HomeGuard(Option<OsString>);

impl Drop for HomeGuard {
    fn drop(&mut self) {
        match &self.0 {
            Some(value) => std::env::set_var("LOOM_HOME", value),
            None => std::env::remove_var("LOOM_HOME"),
        }
    }
}

struct Fixture {
    ctx: Arc<PlanContext>,
    provider: PlanGuidance,
    temp: TempDir,
    _home: HomeGuard,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = HomeGuard(std::env::var_os("LOOM_HOME"));
        std::env::set_var("LOOM_HOME", temp.path().join("home"));
        let root = temp.path().join("project");
        for (relative, text) in FILES {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let models = GuidanceModels::resolve(&PlanConfig::default(), &UserConfig::default());
        Self {
            ctx: PlanContext::for_test(&root),
            provider: PlanGuidance::new(models),
            temp,
            _home: home,
        }
    }

    /// Starts a chat in `alpha`; returns the opening and the opening followed by the brief.
    fn start(&self, name: &str, offer: Option<&str>, message: &str) -> (String, String) {
        let path = self.temp.path().join(name);
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let dir = SessionDir::new(path);
        let guidance = self
            .provider
            .authoring_in_feature(&self.ctx, &dir, offer, Some(message), Some("alpha"))
            .unwrap();
        let brief = fs::read_to_string(&guidance.brief_path).unwrap();
        let both = format!("{}\n{brief}", guidance.opening_message);
        (guidance.opening_message, both)
    }
}

fn chip(kind: AttachmentKind, path: &str, quote: &str) -> Attachment {
    Attachment {
        kind,
        path: path.into(),
        anchor: None,
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: quote.into(),
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: None,
    }
}

/// The chip names the ids only, so the entries' texts can reach the opening only from the ledger.
fn findings_message() -> String {
    let mut findings = chip(
        AttachmentKind::Findings,
        "doc/plans/alpha/findings.md",
        "F-1\nF-2",
    );
    findings.findings = Some(FindingsMeta {
        feature: "alpha".into(),
        ids: vec!["F-1".into(), "F-2".into()],
        group: None,
        label: "2 findings".into(),
    });
    format_message(TYPED, &[findings])
}

fn assert_findings_opening(opening: &str) {
    assert!(opening.contains("loom-plan:findings"), "{opening}");
    assert!(!opening.contains("loom-plan:metaplan"), "{opening}");
    let typed = opening.find(TYPED).expect("the typed text is kept");
    for text in [F1_TEXT, F2_TEXT] {
        let entry = opening.find(text).expect("each chosen entry's text");
        assert!(
            entry < typed,
            "entries come before the typed text: {opening}"
        );
    }
}

#[test]
#[serial_test::serial]
fn findings_chip_starts_the_findings_skill_over_an_offer_and_keeps_the_typed_text() {
    let fixture = Fixture::new();

    let (opening, _) = fixture.start("no-offer", None, &findings_message());
    assert_findings_opening(&opening);

    let (opening, _) = fixture.start("offer", Some("plan-follow-ups"), &findings_message());
    assert_findings_opening(&opening);

    let document = chip(
        AttachmentKind::Source,
        "doc/product/alpha/index.md",
        "Alpha vision.",
    );
    let message = format_message("Tighten the vision.", &[document]);
    let (_, both) = fixture.start("document", None, &message);
    assert!(both.contains("Skill: loom-plan:refine."), "{both}");
    assert!(!both.contains("Skill: loom-plan:findings."), "{both}");
}
