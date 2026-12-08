//! Contract `resolves-derives-planned-and-done`: a plan's `Resolves:` line marks its feature's
//! open findings planned, a Done plan's marks them done, and only the ledger's own feature's
//! plans count (common.md D6, D7).

use std::fs;

use tempfile::TempDir;

use crate::planning::problems::collect;
use crate::planning::project::Project;
use crate::planning::trace::{FindingState, GapKind, Trace};

const FIX: &str = "doc/plans/alpha/PLAN-fix.md";

/// An open, ungrouped, important entry.
fn entry(id: &str) -> String {
    format!("\n## {id} Entry {id}\n\nImportance: high\nStatus: open\n\nText of {id}.\n")
}

fn put(temp: &TempDir, rel: &str, text: &str) {
    let path = temp.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Feature alpha with three open entries, `PLAN-fix.md` holding `fix_line` and an archived
/// Done plan resolving F-2.
fn project(fix_line: &str) -> TempDir {
    let temp = TempDir::new().unwrap();
    put(
        &temp,
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    let ledger = format!(
        "# Findings\n{}{}{}",
        entry("F-1"),
        entry("F-2"),
        entry("F-3")
    );
    put(&temp, "doc/plans/alpha/findings.md", &ledger);
    put(
        &temp,
        FIX,
        &format!("# Fix\n\n{fix_line}\n\nFix the entries.\n"),
    );
    put(
        &temp,
        "doc/plans/alpha/archive/DONE-PLAN-old.md",
        "# Old\n\nResolves: F-2\n\nDone long ago.\n",
    );
    temp
}

fn trace(temp: &TempDir, feature: &str) -> Trace {
    let project = Project::load(temp.path()).unwrap();
    project.feature(feature).unwrap().trace.clone()
}

/// `(state, plan)` of entry `id`.
fn state(trace: &Trace, id: &str) -> (FindingState, Option<String>) {
    let found = trace.findings.iter().find(|f| f.finding.id == id);
    let found = found.unwrap_or_else(|| panic!("no entry {id}"));
    (found.state, found.plan.clone())
}

/// The D7 attention number: the count of the `Triage` gap, zero without one.
fn triage(trace: &Trace) -> u32 {
    let gap = trace.gaps.iter().find(|gap| gap.kind == GapKind::Triage);
    gap.and_then(|gap| gap.count).unwrap_or(0)
}

fn unknown_resolves(temp: &TempDir) -> usize {
    let project = Project::load(temp.path()).unwrap();
    let problems = collect(&project);
    problems
        .iter()
        .filter(|p| p.code == "findings-unknown-resolves")
        .count()
}

#[test]
fn resolves_derives_planned_and_done() {
    let temp = project("Resolves: F-1");
    let alpha = trace(&temp, "alpha");
    assert_eq!(
        state(&alpha, "F-1"),
        (FindingState::Planned, Some("fix".into()))
    );
    assert_eq!(state(&alpha, "F-2").0, FindingState::Done);
    assert_eq!(state(&alpha, "F-3"), (FindingState::Open, None));
    assert_eq!(triage(&alpha), 1);
    assert_eq!(unknown_resolves(&temp), 0);

    put(&temp, FIX, "# Fix\n\nFix the entries.\n");
    let alpha = trace(&temp, "alpha");
    assert_eq!(state(&alpha, "F-1"), (FindingState::Open, None));
    assert_eq!(triage(&alpha), 2);

    let temp = project("Resolves: F-9");
    assert_eq!(unknown_resolves(&temp), 1);

    let temp = project("Fixes nothing yet.");
    put(&temp, "doc/product/beta/index.md", "# Beta\n\nB feature.\n");
    let ledger = format!("# Findings\n{}", entry("F-3"));
    put(&temp, "doc/plans/beta/findings.md", &ledger);
    put(
        &temp,
        "doc/plans/beta/PLAN-other.md",
        "# Other\n\nResolves: F-3\n",
    );
    let alpha = trace(&temp, "alpha");
    assert_eq!(state(&alpha, "F-3"), (FindingState::Open, None));
    let beta = trace(&temp, "beta");
    assert_eq!(
        state(&beta, "F-3"),
        (FindingState::Planned, Some("other".into()))
    );
}
