//! The trace wire: the fixture project's view is checked byte for byte against
//! `wire/fixtures/trace.json`, which the web schema test parses too.
//!
//! `LOOM_WRITE_FIXTURES=1 cargo test ... trace_fixture` rewrites the file; copy the same bytes
//! to `web/src/plan/api/fixtures/trace.json`.

use std::path::{Path, PathBuf};

use super::super::tests_schema::assert_all_in_source;
use super::*;
use crate::planning::project::Project;
use crate::planning::trace::settle;

const SCHEMA_TRACE_TS: &str = include_str!("../../../../../web/src/plan/api/schema-trace.ts");

const VISION: &str = "# Demo\n\nA demo.\n\n## Specification sections\n\n| # | Section |\n\
                      | --- | --- |\n| 01 | Alpha |\n| 02 | Beta |\n| 03 | Gamma |\n";
const SECTION_01: &str =
    "# Alpha\n\n## One\n\nText one. (My call.)\n\n## Two\n\nText two names the budget.\n\n\
     ## Open questions\n\n- Which flag?\n";
const SECTION_02: &str = "# Beta\n\n## Three\n\nText three. (My call.)\n";
const METAPLAN: &str =
    "# Engineering\n\n## 1. First (`PLAN-first.md`)\n\nCovers: section_01#one\n\n\
     First plan.\n\n## 2. Second (`PLAN-second.md`)\n\nCovers: section_02\nResolves: F-5\n\n\
     Second plan.\n";
const PLAN: &str =
    "# First\n\nImplements: section_01#one\n\nImplements (stage:build): section_01#two\n\n\
     Resolves: F-5\n\nBody.\n";
const LEDGER: &str = "# Findings\n\n\
    ## G-1 Rebuild budget\n\nImportance: high\n\nThe rebuild inputs should match the budget.\n\n\
    ## G-2 Flag names\n\nImportance: normal\nPinned: yes\n\nKeep related flags consistent.\n\n\
    ## G-3 Prior decisions\n\nImportance: low\n\nRecords from earlier reviews.\n\n\
    ## F-1 Rebuild ignores briefs\n\nWhere: doc/product/demo/section_01.md#two\n\
    Source: REVIEW-PLAN-first.md#open-findings (build, 1a2b3c4d5e6f)\n\
    Group: G-1\nImportance: high\nStatus: open\n\
    Note: The right rebuild budget depends on how operators use the briefs.\n\n\
    The rebuild budget counts plans but omits briefs.\n\n\
    ## F-2 Rebuild counts generated files\n\nGroup: G-1\nImportance: normal\nStatus: open\n\n\
    Generated files should use their own budget.\n\n\
    ## F-3 Rename the flag\n\nGroup: G-2\nImportance: high\nStatus: open\n\n\
    The flag name should match the configuration key.\n\n\
    ## F-4 Describe the default\n\nImportance: normal\nStatus: open\n\n\
    Explain the default where the flag is documented.\n\n\
    ## F-5 Show the cache hit rate\n\nGroup: G-3\nImportance: high\nStatus: open\n\n\
    Show the cache hit rate in the summary.\n\n\
    ## F-6 Report the cache size\n\nGroup: G-3\nStatus: open\n\n\
    Add the cache size to the build output.\n\n\
    ## F-7 Move the cache\n\nGroup: G-3\nStatus: dropped: not needed\n\n\
    Move the cache to a separate directory.\n\n\
    ## F-8 Restore the report\n\nGroup: G-3\nStatus: closed: the report is available\n\
    Decided-by: claude\n\nThe report was missing from the build output.\n\n\
    ## F-9 Count the briefs\n\nGroup: G-3\nStatus: duplicate of F-1\n\n\
    Include briefs in the rebuild budget.\n";

fn put(root: &Path, rel: &str, text: &str) {
    std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
    std::fs::write(root.join(rel), text).unwrap();
}

/// Settle the document at `rel` as the loaded project describes it.
fn settle_file(root: &Path, rel: &str) {
    let project = Project::load(root).unwrap();
    let trace = &project.feature("demo").unwrap().trace;
    let doc = trace
        .documents
        .iter()
        .find(|d| d.path == Path::new(rel))
        .unwrap();
    let text = std::fs::read_to_string(root.join(rel)).unwrap();
    put(root, rel, &settle::mark(&text, &doc.current));
}

/// The fixture project: section 01 settled, section 02 settled and edited since, a plan with
/// a stage line, a ledger with every finding state, and a section only the vision lists.
fn fixture_view() -> TraceView {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "doc/product/demo/index.md", VISION);
    put(root, "doc/product/demo/section_01.md", SECTION_01);
    put(root, "doc/product/demo/section_02.md", SECTION_02);
    put(root, "doc/plans/demo/index.md", METAPLAN);
    put(root, "doc/plans/demo/PLAN-first.md", PLAN);
    put(
        root,
        "doc/plans/demo/archive/DONE-PLAN-cache.md",
        "# Cache\n\nImplements: none\n\nResolves: F-6\n\nReport the cache size.\n",
    );
    put(root, "doc/plans/demo/findings.md", LEDGER);
    put(
        root,
        "doc/plans/demo/briefs/first/build/r1.md",
        "# Brief\n\nBuild it.\n",
    );
    settle_file(root, "doc/product/demo/section_01.md");
    settle_file(root, "doc/product/demo/section_02.md");
    let edited = format!("{}\n## Four\n\nText four.\n", SECTION_02);
    let settled = std::fs::read_to_string(root.join("doc/product/demo/section_02.md")).unwrap();
    put(
        root,
        "doc/product/demo/section_02.md",
        &format!("{settled}{}", &edited[SECTION_02.len()..]),
    );
    let project = Project::load(root).unwrap();
    TraceView::from(&project.feature("demo").unwrap().trace)
}

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/plan_server/wire/fixtures/trace.json")
}

fn render(view: &TraceView) -> String {
    let mut text = serde_json::to_string_pretty(view).unwrap();
    text.push('\n');
    text
}

#[test]
fn trace_fixture_matches_serde_output() {
    let view = fixture_view();
    let written = render(&view);
    if std::env::var("LOOM_WRITE_FIXTURES").as_deref() == Ok("1") {
        std::fs::write(fixture_path(), &written).unwrap();
    }
    let fixture = std::fs::read_to_string(fixture_path()).expect("wire/fixtures/trace.json");
    assert_eq!(fixture, written, "regenerate with LOOM_WRITE_FIXTURES=1");
    let parsed: TraceView = serde_json::from_str(&fixture).unwrap();
    assert_eq!(parsed, view);
}

#[test]
fn the_fixture_view_carries_the_hash_of_the_ledger_it_shows() {
    let hash = crate::planning::sections::normalized_hash(LEDGER);
    assert_eq!(fixture_view().ledger_hash.as_deref(), Some(hash.as_str()));
}

/// The web schema test parses the web copy; it must stay the bytes the writer test checks
/// (`web/.oxfmtrc.json` ignores the file so the formatter leaves them alone).
#[test]
fn the_web_trace_fixture_is_byte_identical() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let web = std::fs::read(root.join("../web/src/plan/api/fixtures/trace.json"))
        .expect("web/src/plan/api/fixtures/trace.json");
    let rust = std::fs::read(fixture_path()).expect("wire/fixtures/trace.json");
    assert!(
        web == rust,
        "copy wire/fixtures/trace.json to the web fixture"
    );
}

#[test]
fn the_fixture_view_shows_each_part_of_the_trace() {
    let view = fixture_view();
    let state = |path: &str| {
        view.documents
            .iter()
            .find(|d| d.path == path)
            .map(|d| d.settle)
    };
    assert_eq!(
        state("doc/product/demo/section_01.md"),
        Some(SettleStateView::Settled)
    );
    assert_eq!(
        state("doc/product/demo/section_02.md"),
        Some(SettleStateView::Revised)
    );
    assert!(view
        .documents
        .iter()
        .any(|d| d.progress == ProgressView::Stub));
    assert!(view.headings.iter().any(|h| {
        h.covered_by
            .iter()
            .any(|c| c.kind == CoverKindView::Stage && c.stage.as_deref() == Some("build"))
    }));
    assert!(view
        .documents
        .iter()
        .any(|d| (d.my_calls, d.open_questions) == (1, 1)));
    assert!(view
        .documents
        .iter()
        .any(|d| d.bundle == ["doc/plans/demo/briefs/first/build/r1.md"]));
    assert!((3..=5).contains(&view.frontier.len()));
}

#[test]
fn the_fixture_view_shows_the_findings_of_the_trace() {
    let view = fixture_view();
    use FindingStateView::{Closed, Done, Dropped, Duplicate, Open, Planned};
    let states: Vec<_> = view.findings.iter().map(|f| f.state).collect();
    assert_eq!(
        states,
        [Open, Open, Open, Open, Planned, Done, Dropped, Closed, Duplicate],
    );
    assert_eq!(view.findings[4].plan.as_deref(), Some("first"));
    assert_eq!(view.findings[5].plan.as_deref(), Some("cache"));
    assert_eq!(
        view.findings[6].finding.status.detail.as_deref(),
        Some("not needed")
    );
    assert_eq!(
        view.findings[7].finding.decided_by.as_deref(),
        Some("claude")
    );
    assert_eq!(
        view.findings[8].finding.status.detail.as_deref(),
        Some("F-1")
    );
    assert!(view.findings[0].finding.note.is_some());
    assert_eq!(view.finding_groups[0].members, ["F-1", "F-2"]);
    assert_eq!(view.finding_groups[0].importance, ImportanceView::High);
    assert_eq!(view.finding_groups[1].members, ["F-3"]);
    assert!(view.finding_groups[1].pinned);
    assert_eq!(view.finding_groups[1].importance, ImportanceView::Normal);
    let loose: Vec<_> = view
        .findings
        .iter()
        .filter(|f| f.finding.group.is_none())
        .collect();
    assert_eq!(loose.len(), 1);
    assert_eq!(loose[0].finding.id, "F-4");
}

#[test]
fn the_sorted_flag_requires_a_hash_of_the_current_finding_text() {
    use crate::planning::findings::Finding;
    use crate::planning::sections::normalized_hash;

    let mut finding = Finding {
        text: "Some text.".to_owned(),
        ..Finding::default()
    };
    assert!(!FindingView::from(&finding).sorted);
    finding.sorted = Some(settle::short_hash(&normalized_hash(&finding.text)));
    assert!(FindingView::from(&finding).sorted);
    finding.text.push_str(" A correction.");
    assert!(!FindingView::from(&finding).sorted);
}

#[test]
fn views_reject_unknown_fields() {
    let mut value = serde_json::to_value(fixture_view()).unwrap();
    value["extra"] = serde_json::json!(true);
    assert!(serde_json::from_value::<TraceView>(value).is_err());
}

// Each match fails to compile when a variant is added without a case here.
fn all_doc_roles() -> Vec<DocRoleView> {
    match DocRoleView::Vision {
        DocRoleView::Vision | DocRoleView::Section | DocRoleView::Metaplan | DocRoleView::Plan => {}
    }
    use DocRoleView::*;
    vec![Vision, Section, Metaplan, Plan]
}

fn all_progress() -> Vec<ProgressView> {
    match ProgressView::Stub {
        ProgressView::Stub
        | ProgressView::Written
        | ProgressView::Planned
        | ProgressView::Built
        | ProgressView::Running
        | ProgressView::Done => {}
    }
    use ProgressView::*;
    vec![Stub, Written, Planned, Built, Running, Done]
}

fn all_settle_states() -> Vec<SettleStateView> {
    match SettleStateView::Draft {
        SettleStateView::Draft
        | SettleStateView::Revised
        | SettleStateView::StubChanged
        | SettleStateView::UpstreamChanged
        | SettleStateView::Settled => {}
    }
    use SettleStateView::*;
    vec![Draft, Revised, StubChanged, UpstreamChanged, Settled]
}

fn all_gap_kinds() -> Vec<GapKindView> {
    match GapKindView::Revised {
        GapKindView::Revised
        | GapKindView::StubChanged
        | GapKindView::UpstreamChanged
        | GapKindView::Settle
        | GapKindView::Uncovered
        | GapKindView::Triage => {}
    }
    use GapKindView::*;
    vec![
        Revised,
        StubChanged,
        UpstreamChanged,
        Settle,
        Uncovered,
        Triage,
    ]
}

fn all_cover_and_finding_kinds() -> (Vec<CoverKindView>, Vec<FindingKindView>) {
    match (CoverKindView::Entry, FindingKindView::Open) {
        (
            CoverKindView::Entry | CoverKindView::Plan | CoverKindView::Stage,
            FindingKindView::Open
            | FindingKindView::Dropped
            | FindingKindView::Closed
            | FindingKindView::Duplicate,
        ) => {}
    }
    (
        vec![
            CoverKindView::Entry,
            CoverKindView::Plan,
            CoverKindView::Stage,
        ],
        vec![
            FindingKindView::Open,
            FindingKindView::Dropped,
            FindingKindView::Closed,
            FindingKindView::Duplicate,
        ],
    )
}

fn all_importances() -> Vec<ImportanceView> {
    use ImportanceView::{High, Low, Normal};
    match High {
        High | Normal | Low => {}
    }
    vec![High, Normal, Low]
}

fn all_finding_states() -> Vec<FindingStateView> {
    use FindingStateView::{Closed, Done, Dropped, Duplicate, Open, Planned};
    match Open {
        Open | Planned | Done | Dropped | Closed | Duplicate => {}
    }
    vec![Open, Planned, Done, Dropped, Closed, Duplicate]
}

#[test]
fn trace_enum_wire_values_are_in_trace_schema() {
    let ts = SCHEMA_TRACE_TS;
    assert_all_in_source(ts, &all_doc_roles(), "DocRoleView", "DOC_ROLES", None);
    assert_all_in_source(ts, &all_progress(), "ProgressView", "PROGRESS_KINDS", None);
    assert_all_in_source(
        ts,
        &all_settle_states(),
        "SettleStateView",
        "SETTLE_STATES",
        None,
    );
    assert_all_in_source(ts, &all_gap_kinds(), "GapKindView", "GAP_KINDS", None);
    let (covers, findings) = all_cover_and_finding_kinds();
    assert_all_in_source(ts, &covers, "CoverKindView", "COVER_KINDS", None);
    assert_all_in_source(ts, &findings, "FindingKindView", "FINDING_KINDS", None);
    assert_all_in_source(
        ts,
        &all_importances(),
        "ImportanceView",
        "IMPORTANCES",
        None,
    );
    assert_all_in_source(
        ts,
        &all_finding_states(),
        "FindingStateView",
        "FINDING_STATES",
        None,
    );
}

#[test]
fn settle_saved_fixture_matches_serde_output() {
    let fixture = include_str!("../../../../../web/src/plan/api/fixtures/trace-settle-saved.json");
    let expected: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let answer: SettleResult = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(serde_json::to_value(&answer).unwrap(), expected);
    let refused = SettleResult::Saved {
        hash: "sha256:def".to_owned(),
        validation: None,
        commit: SettleCommitStart::NotCommitted {
            reason: "the commit worker could not start".to_owned(),
        },
    };
    let wire = serde_json::to_value(&refused).unwrap();
    assert_eq!(
        wire["commit"],
        serde_json::json!({"state": "not_committed", "reason": "the commit worker could not start"})
    );
    let mut extra = expected;
    extra["commit_error"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<SettleResult>(extra).is_err());
}

fn all_settle_commit_states() -> Vec<SettleCommitState> {
    match SettleCommitState::Committed {
        SettleCommitState::Committed
        | SettleCommitState::Unchanged
        | SettleCommitState::NotCommitted => {}
    }
    use SettleCommitState::*;
    vec![Committed, Unchanged, NotCommitted]
}

#[test]
fn settle_commit_message_fixture_matches_serde_output() {
    use crate::plan_server::wire::message::PlanMessage;
    let fixture = include_str!("../../../../../web/src/plan/api/fixtures/trace-settle-commit.json");
    let expected: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let message: PlanMessage = serde_json::from_value(expected.clone()).unwrap();
    assert!(matches!(&message, PlanMessage::SettleCommit(view) if view.job == "3f9a1c2e-7"));
    assert_eq!(serde_json::to_value(&message).unwrap(), expected);
    let mut extra = expected;
    extra["extra"] = serde_json::json!(1);
    assert!(serde_json::from_value::<PlanMessage>(extra).is_err());
    assert_all_in_source(
        SCHEMA_TRACE_TS,
        &all_settle_commit_states(),
        "SettleCommitState",
        "SETTLE_COMMIT_STATES",
        None,
    );
}
