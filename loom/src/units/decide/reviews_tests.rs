use super::*;
use crate::models::stage::units::UnitSpec;
use crate::units::decide::fill::entry_for;

fn writer(id: &str, owns: &[&str]) -> QueueEntry {
    let mut entry = entry_for(
        &UnitSpec {
            id: id.into(),
            owns: vec![],
            creates: vec![],
            changes: vec![],
            brief: "brief".into(),
            after: vec![],
            lane: Lane::Haiku,
            effort: None,
            facts: Default::default(),
            check: vec![],
            why: String::new(),
        },
        &Default::default(),
    );
    entry.kind = UnitKind::Implement;
    entry.owns = strings(owns);
    entry.state = UnitState::Ended;
    entry.verdict = Some(Verdict::Passed);
    entry
}

fn queue_of(units: Vec<QueueEntry>) -> UnitQueue {
    UnitQueue {
        v: 1,
        stage_id: "stage".into(),
        unscoped_review_queued: false,
        drained_at: None,
        units,
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

#[test]
fn a_passed_unit_gets_a_review_of_its_due_files() {
    let unit = writer("a", &["src/store"]);
    let mut queue = queue_of(vec![unit.clone()]);
    let due = strings(&["src/store/a.rs", "src/web/b.rs"]);
    let review = scoped_review(&queue, &unit, &due).unwrap();
    assert_eq!(review.id, "review-1");
    assert_eq!(review.kind, UnitKind::Review);
    assert_eq!(review.scope, Some(strings(&["src/store/a.rs"])));
    assert_eq!(review.agent_type.as_deref(), Some("loom-code-reviewer"));
    assert_eq!(
        (review.model.as_deref(), review.effort.as_deref()),
        (None, None)
    );
    queue.units.push(review);
    assert_eq!(scoped_review(&queue, &unit, &due).unwrap().id, "review-2");
}

#[test]
fn nothing_due_queues_no_review() {
    let unit = writer("a", &["src/store"]);
    let queue = queue_of(vec![unit.clone()]);
    assert!(scoped_review(&queue, &unit, &[]).is_none());
    assert!(scoped_review(&queue, &unit, &strings(&["src/web/b.rs"])).is_none());
}

#[test]
fn a_fix_entry_is_reviewed_over_every_due_file() {
    let mut fix = writer("fix", &[]);
    fix.kind = UnitKind::Fix;
    let queue = queue_of(vec![fix.clone()]);
    let due = strings(&["src/web/b.rs", "src/store/a.rs"]);
    assert_eq!(scoped_review(&queue, &fix, &due).unwrap().scope, Some(due));
}

#[test]
fn no_scoped_review_after_the_unscoped_one() {
    let unit = writer("a", &["src"]);
    let mut queue = queue_of(vec![unit.clone()]);
    queue.unscoped_review_queued = true;
    assert!(scoped_review(&queue, &unit, &strings(&["src/a.rs"])).is_none());
}

#[test]
fn more_than_a_hundred_due_files_queue_no_scoped_review() {
    let unit = writer("a", &["src"]);
    let queue = queue_of(vec![unit.clone()]);
    let due: Vec<_> = (0..=MAX_REVIEW_SCOPE).map(|n| format!("src/{n}")).collect();
    assert!(scoped_review(&queue, &unit, &due).is_none());
    assert!(scoped_review(&queue, &unit, &due[..MAX_REVIEW_SCOPE]).is_some());
}

#[test]
fn an_owned_glob_covers_its_files() {
    assert!(owned(&strings(&["src/store/*.py"]), "src/store/a.py"));
    assert!(!owned(&strings(&["src/store/*.py"]), "src/store/a.rs"));
    assert!(owned(&strings(&["web/src/**"]), "web/src/a/b.ts"));
    assert!(owned(&strings(&["src/store"]), "src/store/a.rs"));
    assert!(owned(&strings(&["./src/store/"]), "./src/store/a.rs"));
    assert!(owned(&strings(&["src/store/a.rs"]), "src/store/a.rs"));
    assert!(!owned(&strings(&["src/store"]), "src/storehouse/a.rs"));
}

#[test]
fn the_unscoped_review_is_queued_once_when_every_writer_passed() {
    let mut queue = queue_of(vec![writer("a", &["src"])]);
    let review = unscoped_review(&queue).unwrap();
    assert_eq!(
        (review.id.as_str(), &review.scope),
        (UNSCOPED_REVIEW_ID, &None)
    );

    queue.units[0].verdict = Some(Verdict::Checking);
    assert!(unscoped_review(&queue).is_none());
    queue.units[0].verdict = Some(Verdict::Exhausted);
    assert!(unscoped_review(&queue).is_none());
    queue.units[0].verdict = Some(Verdict::Passed);

    let mut out = review;
    out.id = "review-1".into();
    out.state = UnitState::Started;
    queue.units.push(out);
    assert!(unscoped_review(&queue).is_none());
    queue.units[1].state = UnitState::Ended;
    assert!(unscoped_review(&queue).is_some());

    queue.unscoped_review_queued = true;
    assert!(unscoped_review(&queue).is_none());
    assert!(unscoped_review(&queue_of(vec![])).is_none());
}

#[test]
fn the_unscoped_review_never_takes_a_units_id() {
    let queue = queue_of(vec![writer("review-final", &["src"])]);
    let review = unscoped_review(&queue).unwrap();
    assert_eq!((review.id.as_str(), review.scope), ("review-final-2", None));
}

#[test]
fn a_changed_path_no_unit_owns_is_stray() {
    let queue = queue_of(vec![writer("a", &["src/store", "README.md"])]);
    let changed = strings(&[
        "web/b.ts",
        "README.md",
        "src/store/deep/a.rs",
        "docs/a.md",
        "web/b.ts",
    ]);
    assert_eq!(
        stray_paths(&queue, &changed),
        strings(&["docs/a.md", "web/b.ts"])
    );
}
