//! Finding state, heading attachment and ledger problems.

use super::{doc, heading, node, section, vision, Fixture, LEDGER, METAPLAN, PLAN_FIRST, VISION};
use crate::planning::sections::normalized_hash;
use crate::planning::trace::{FindingState, SettleState};

#[test]
fn spec_where_attaches_only_when_it_names_an_existing_anchor_of_this_feature() {
    let ledger = "# Findings\n\n\
        ## F-1 Open anchored\n\nWhere: doc/product/demo/section_01.md#one\nStatus: open\n\nText.\n\n\
        ## F-2 Planned anchored\n\nWhere: doc/product/demo/section_01.md#one\nStatus: open\n\nText.\n\n\
        ## F-3 Whole section\n\nWhere: doc/product/demo/section_01.md\nStatus: open\n\nText.\n\n\
        ## F-4 Missing anchor\n\nWhere: doc/product/demo/section_01.md#gone\nStatus: open\n\nText.\n\n\
        ## F-5 Other feature\n\nWhere: doc/product/other/section_01.md#one\nStatus: open\n\nText.\n";
    let section_text = "# S1\n\n## One\n\nText.\n";
    let fx = Fixture::new(&[
        (VISION, &vision(&[1])),
        (&section(1), section_text),
        ("doc/product/other/section_01.md", section_text),
        (PLAN_FIRST, "# First\n\nResolves: F-2\n"),
        (LEDGER, ledger),
    ]);
    let trace = fx.trace();
    let expected = node(&section(1), Some("one"));
    assert_eq!(trace.findings[0].heading.as_ref(), Some(&expected));
    assert_eq!(trace.findings[1].heading.as_ref(), Some(&expected));
    assert!(trace.findings[2..]
        .iter()
        .all(|finding| finding.heading.is_none()));
    assert_eq!(heading(&trace, &section(1), "one").findings, ["F-1"]);
}

#[test]
fn plan_states_take_precedence_over_metaplan_stubs_and_status_takes_precedence_over_both() {
    let ledger = "# Findings\n\n\
        ## F-1 Written\n\nStatus: open\n\nText.\n\n\
        ## F-2 Done\n\nStatus: open\n\nText.\n\n\
        ## F-3 Stub\n\nStatus: open\n\nText.\n\n\
        ## F-4 Retired\n\nStatus: open\n\nText.\n\n\
        ## F-5 Dropped\n\nStatus: dropped\n\nText.\n\n\
        ## F-6 Written without declaration\n\nStatus: open\n\nText.\n";
    let fx = Fixture::new(&[
        (VISION, &vision(&[])),
        (LEDGER, ledger),
        (
            METAPLAN,
            "# E\n\n## 1. Stub (`PLAN-stub.md`)\n\nResolves: F-1, F-3\n\n\
             ## 2. Retired (`PLAN-retired.md`)\n\nResolves: F-4\n\n\
             ## 3. Written (`PLAN-z.md`)\n\nResolves: F-6\n",
        ),
        ("doc/plans/demo/PLAN-a.md", "# A\n\nResolves: F-1, F-2\n"),
        ("doc/plans/demo/PLAN-z.md", "# Z\n\nResolves: F-1\n"),
        (
            "doc/plans/demo/DONE-PLAN-done.md",
            "# D\n\nResolves: F-2, F-5\n",
        ),
        (
            "doc/plans/demo/RETIRED-PLAN-retired.md",
            "# R\n\nResolves: F-4\n",
        ),
    ]);
    let trace = fx.trace();
    let found: Vec<_> = trace
        .findings
        .iter()
        .map(|f| (f.state, f.plan.as_deref()))
        .collect();
    use FindingState::{Done, Dropped, Open, Planned};
    assert_eq!(
        found,
        [
            (Planned, Some("a")),
            (Done, Some("done")),
            (Planned, Some("stub")),
            (Open, None),
            (Dropped, None),
            (Open, None),
        ]
    );
}

#[test]
fn problems_cover_settled_lines_and_legacy_ledger_entries() {
    let ledger = "# Findings\n\n## Notes\n\nFree text.\n\n## F-1 Old format\n\n\
        About: section_01#one\nGroup: G-9\n\nText.\n";
    let section_text = "# S1\n\nSettled: bad\n\nSettled: 0123456789ab\n\n## One\n\nText.\n";
    let fx = Fixture::new(&[
        (VISION, &vision(&[1])),
        (&section(1), section_text),
        (
            "doc/plans/demo/IN_PROGRESS-PLAN-x.md",
            "# X\n\nSettled: bad\n\nImplements: none\n",
        ),
        (LEDGER, ledger),
    ]);
    let project = fx.load();
    let trace = &project.feature("demo").unwrap().trace;
    let found: Vec<_> = trace.problems.iter().map(|p| (p.code, p.line)).collect();
    assert_eq!(
        found,
        [
            ("findings-bad-entry", Some(3)),
            ("findings-old-format", Some(9)),
            ("findings-bad-status", Some(7)),
            ("findings-unknown-group", Some(10)),
            ("settled-bad", Some(3)),
            ("settled-duplicate", Some(5)),
        ]
    );
    assert_eq!(doc(trace, &section(1)).settle, SettleState::Revised);
}

#[test]
fn the_trace_carries_the_hash_of_the_ledger_text_it_parsed() {
    let ledger = "# Findings\n\n## F-1 Open\n\nStatus: open\n\nText.\n";
    let fx = Fixture::new(&[(VISION, &vision(&[])), (LEDGER, ledger)]);
    assert_eq!(fx.trace().ledger_hash, Some(normalized_hash(ledger)));

    let empty = Fixture::new(&[(VISION, &vision(&[]))]);
    assert_eq!(empty.trace().ledger_hash, None);
}
