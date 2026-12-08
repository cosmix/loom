//! A findings input resolves against its own feature's ledger.

use super::resolve_for;
use crate::plan_server::context::PlanContext;
use crate::plan_session::attachments::{
    AttachmentError, AttachmentInput, AttachmentKind, FindingsAttachmentInput, FindingsTag,
    QUOTE_CHARS,
};

fn input(feature: &str, ids: &[&str]) -> AttachmentInput {
    AttachmentInput::Findings(FindingsAttachmentInput {
        kind: FindingsTag::Findings,
        feature: feature.into(),
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        group: None,
        label: "F-1".into(),
    })
}

fn project(ledgers: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (feature, body) in ledgers {
        let plans = dir.path().join("doc/plans").join(feature);
        std::fs::create_dir_all(&plans).unwrap();
        let text = format!("# Findings\n\n## F-1 One\n\nStatus: open\n\n{body}\n");
        std::fs::write(plans.join("findings.md"), text).unwrap();
    }
    dir
}

#[test]
fn two_features_with_the_same_id_resolve_to_their_own_text() {
    let dir = project(&[
        ("alpha", "Alpha text.".into()),
        ("beta", "Beta text.".into()),
    ]);
    let ctx = PlanContext::for_test(dir.path());

    for (feature, quote) in [("alpha", "F-1 Alpha text."), ("beta", "F-1 Beta text.")] {
        let found = resolve_for(&ctx, &ctx.project(), input(feature, &["F-1"]), None).unwrap();
        assert_eq!(found.kind, AttachmentKind::Findings);
        assert_eq!(found.quote, quote);
        assert_eq!(found.path, format!("doc/plans/{feature}/findings.md"));
        assert_eq!(found.findings.unwrap().feature, feature);
    }
}

#[test]
fn a_missing_id_or_ledger_is_refused_and_a_long_quote_is_cut() {
    let dir = project(&[("alpha", "word ".repeat(1000))]);
    let ctx = PlanContext::for_test(dir.path());
    let resolve = |input| resolve_for(&ctx, &ctx.project(), input, None);

    for refused in [
        input("alpha", &["F-1", "F-2"]),
        input("alpha", &["F-1", "F-1"]),
        input("alpha", &[]),
        input("beta", &["F-1"]),
        input("../alpha", &["F-1"]),
    ] {
        assert_eq!(resolve(refused), Err(AttachmentError::NotADocument));
    }
    let long = resolve(input("alpha", &["F-1"])).unwrap().quote;
    assert!(
        long.ends_with("more characters; read the source]"),
        "{long}"
    );
    assert!(long.chars().count() < QUOTE_CHARS + 100);
}
