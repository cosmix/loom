//! Follow-up candidates use the same attention set as trace triage.

use std::{fs, path::Path};

use super::{ledger_candidates, CandidateKind, CandidateView, ImportanceView};
use crate::plan_server::wire::checklist::ProjectChecklistView;
use crate::planning::project::Project;
use crate::planning::trace::GapKind;

fn load(root: &Path, ledger: Option<&str>) -> Project {
    let dir = root.join("doc/plans/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("index.md"),
        "# Demo\n\n## 1. One (`PLAN-one.md`)\n",
    )
    .unwrap();
    fs::write(dir.join("PLAN-one.md"), "# Plan\n\nResolves: F-2, F-8\n").unwrap();
    if let Some(ledger) = ledger {
        fs::write(dir.join("findings.md"), ledger).unwrap();
    }
    Project::load(root).unwrap()
}

#[test]
fn a_feature_without_a_ledger_has_no_candidates() {
    let temp = tempfile::tempdir().unwrap();
    assert!(ledger_candidates(&load(temp.path(), None), "demo").is_empty());
}

const LEDGER: &str = "# Findings\n\n\
    ## G-1 Derived high\n\nImportance: low\n\nSummary.\n\n\
    ## G-2 Pinned normal\n\nImportance: normal\nPinned: yes\n\nSummary.\n\n\
    ## G-3 Closed\n\nImportance: high\n\nSummary.\n\n\
    ## F-1 High member\n\nGroup: G-1\nImportance: high\nStatus: open\n\nText.\n\n\
    ## F-2 Planned member\n\nGroup: G-1\nImportance: high\nStatus: open\n\nText.\n\n\
    ## F-3 Low member\n\nGroup: G-1\nImportance: low\nStatus: open\n\nText.\n\n\
    ## F-4 High pinned member\n\nGroup: G-2\nImportance: high\nStatus: open\n\nText.\n\n\
    ## F-5 Dropped member\n\nGroup: G-3\nImportance: high\nStatus: dropped\n\nText.\n\n\
    ## F-6 Solo high\n\nImportance: high\nStatus: open\n\nText.\n\n\
    ## F-7 Solo normal\n\nStatus: open\n\nText.\n\n\
    ## F-8 Solo planned high\n\nImportance: high\nStatus: open\n\nText.\n";

#[test]
fn candidates_count_one_row_per_high_group_or_ungrouped_finding() {
    let temp = tempfile::tempdir().unwrap();
    let project = load(temp.path(), Some(LEDGER));
    let found = ledger_candidates(&project, "demo");
    assert_eq!(
        found,
        [
            CandidateView {
                id: "G-1".into(),
                kind: CandidateKind::Group,
                title: "Derived high".into(),
                count: 2,
                importance: ImportanceView::High,
            },
            CandidateView {
                id: "F-6".into(),
                kind: CandidateKind::Finding,
                title: "Solo high".into(),
                count: 1,
                importance: ImportanceView::High,
            },
        ],
    );
    let view = ProjectChecklistView::from(&project).checklists.remove(0);
    assert_eq!(view.candidates, found);
    let trace = &project.feature("demo").unwrap().trace;
    let triage = trace
        .gaps
        .iter()
        .find(|gap| gap.kind == GapKind::Triage)
        .unwrap();
    assert_eq!(triage.count, Some(2));
}
