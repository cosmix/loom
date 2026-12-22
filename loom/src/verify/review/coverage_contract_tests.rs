//! Contracts (D2.1): the review gate and the park rule read each file's own
//! reviews. A changed file is covered at the content the last round that
//! reviewed it recorded, whether that round was unscoped or listed the file,
//! and the stage still needs one unscoped round.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::fs::stage_store::save_stage;
use crate::git::target_guard::test_support::{commit_file, git};
use crate::models::review::Finding;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::verify::contracts::test_support::{
    contract_worktree, contract_worktree_with, pinned, CONTRACT_FILE,
};
use crate::verify::review::churn::{review_churn, ReviewChurn};
use crate::verify::review::coverage::{
    due_files, file_coverage, Coverage, DueReason, Exempt, FileCoverage,
};
use crate::verify::review::fingerprint::{self, ChangeFingerprint};
use crate::verify::review::gate::check;
use crate::verify::review::store::{
    finding_id, load_rounds, next_round, write_round, Carried, RecordedFinding, ReviewRound,
    Rulings, RECORD_VERSION,
};

const STAGE: &str = "s1";
const LIB: &str = "src/lib.rs";
const V1: &str = "pub fn version() -> u32 { 1 }\n";
const V2: &str = "pub fn version() -> u32 { 2 }\n";
const V3: &str = "pub fn version() -> u32 { 3 }\n";

struct Fixture {
    _tmp: TempDir,
    project: PathBuf,
    work_dir: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

impl Fixture {
    /// A standard v2 stage whose base also commits `base`, with its state
    /// directory outside the project.
    fn new(base: &[(&str, &str)]) -> Self {
        let tmp = TempDir::new().unwrap();
        let project = tmp.path().join("repo");
        let work_dir = tmp.path().join("work");
        std::fs::create_dir_all(&work_dir).unwrap();
        let worktree = contract_worktree_with(&project, STAGE, base);
        let stage = Stage {
            id: STAGE.to_string(),
            plan_version: 2,
            stage_type: StageType::Standard,
            ..Stage::default()
        };
        Self {
            _tmp: tmp,
            project,
            work_dir,
            worktree,
            stage,
        }
    }

    /// A saved, executing stage whose state directory is the project's own,
    /// so that git resolves from the stage record.
    fn in_project() -> Self {
        let tmp = TempDir::new().unwrap();
        let project = tmp.path().join("repo");
        let worktree = contract_worktree(&project, STAGE);
        let work_dir = project.join(".loom").join("work");
        std::fs::create_dir_all(work_dir.join("stages")).unwrap();
        let stage = Stage {
            id: STAGE.to_string(),
            status: StageStatus::Executing,
            plan_version: 2,
            stage_type: StageType::Standard,
            worktree: Some(STAGE.to_string()),
            ..Stage::default()
        };
        save_stage(&stage, &work_dir).unwrap();
        Self {
            _tmp: tmp,
            project,
            work_dir,
            worktree,
            stage,
        }
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.worktree.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn compute(&self) -> ChangeFingerprint {
        fingerprint::compute(&self.worktree, "main").unwrap()
    }

    /// Record the next round, clean, at `at`: unscoped, or over `scope`.
    fn review(&self, at: &ChangeFingerprint, scope: Option<&[&str]>) {
        let number = next_round(&self.work_dir, STAGE).unwrap();
        let round = ReviewRound {
            fingerprint: at.value.clone(),
            base: at.base.clone(),
            behaviour: at.behaviour.clone(),
            files: at.files.clone(),
            ..bare_round(number, scope)
        };
        write_round(&self.work_dir, STAGE, &round).unwrap();
    }

    fn rounds(&self) -> Vec<ReviewRound> {
        load_rounds(&self.work_dir, STAGE).unwrap()
    }

    fn exempt(&self, current: &ChangeFingerprint) -> Exempt {
        Exempt::for_stage(&self.stage, &self.work_dir, &self.rounds(), current)
    }

    fn due(&self, current: &ChangeFingerprint) -> Vec<String> {
        due_files(&self.rounds(), current, &self.exempt(current))
    }

    #[track_caller]
    fn assert_passes(&self, current: &ChangeFingerprint) {
        assert_eq!(self.due(current), Vec::<String>::new());
        check(&self.stage, &self.work_dir, current)
            .unwrap_or_else(|error| panic!("the gate refused a covered change: {error:#}"));
    }

    #[track_caller]
    fn refusal(&self, current: &ChangeFingerprint) -> String {
        let error = check(&self.stage, &self.work_dir, current)
            .expect_err("the gate passed a change that still needs review");
        format!("{error:#}")
    }
}

/// A clean round that records no base and no file.
fn bare_round(number: u32, scope: Option<&[&str]>) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: format!("agent-{number}"),
        harvested_at: chrono::Utc::now(),
        fingerprint: String::new(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        scope: scope.map(|paths| paths.iter().map(ToString::to_string).collect()),
        malformed: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

/// [`bare_round`] with one open major finding on `file`.
fn round_with_finding(number: u32, scope: Option<&[&str]>, file: &str) -> ReviewRound {
    let finding = Finding {
        severity: "major".to_string(),
        file: file.to_string(),
        line: 1,
        claim: "loses an update".to_string(),
        scenario: None,
        rule: None,
    };
    ReviewRound {
        findings: vec![RecordedFinding {
            id: finding_id(number, 1),
            finding,
        }],
        ..bare_round(number, scope)
    }
}

fn churn(rounds: &[ReviewRound]) -> ReviewChurn {
    review_churn(rounds, &Rulings::default(), &Carried::default(), None)
}

fn coverage_of(all: &[FileCoverage], path: &str) -> Option<Coverage> {
    all.iter()
        .find(|file| file.path == path)
        .map(|file| file.coverage)
}

fn remove(worktree: &Path, path: &str) {
    std::fs::remove_file(worktree.join(path)).unwrap();
}

/// `src/lib.rs` reviewed at v1 by unscoped round 1, then at v2 by round 2,
/// scoped to it. Returns the fingerprint at v2.
fn reviewed_twice(fx: &Fixture) -> ChangeFingerprint {
    fx.write(LIB, V1);
    fx.review(&fx.compute(), None);
    fx.write(LIB, V2);
    let edited = fx.compute();
    assert_eq!(fx.due(&edited), [LIB]);
    fx.review(&edited, Some(&[LIB]));
    edited
}

#[test]
fn a_scoped_round_covers_the_file_it_reviewed() {
    let fx = Fixture::new(&[]);
    let edited = reviewed_twice(&fx);
    fx.assert_passes(&edited);
}

#[test]
fn nothing_is_due_without_an_edit() {
    let fx = Fixture::new(&[]);
    fx.write(LIB, V1);
    let reviewed = fx.compute();
    assert!(reviewed.files.contains_key(LIB), "{reviewed:?}");
    fx.review(&reviewed, None);

    fx.assert_passes(&fx.compute());
}

#[test]
fn a_scoped_round_alone_never_passes_the_gate() {
    let fx = Fixture::new(&[]);
    fx.write(LIB, V1);
    let current = fx.compute();
    let every_path: Vec<&str> = current.files.keys().map(String::as_str).collect();
    assert!(every_path.contains(&LIB), "{every_path:?}");
    fx.review(&current, Some(&every_path));

    assert_eq!(fx.due(&current), Vec::<String>::new());
    let text = fx.refusal(&current);
    assert!(
        text.contains("no well-formed review round is recorded"),
        "{text}"
    );
    assert!(!text.contains("do not count"), "{text}");
}

#[test]
fn a_scoped_round_covers_only_its_scope() {
    let fx = Fixture::new(&[]);
    fx.write(LIB, V1);
    fx.review(&fx.compute(), None);
    fx.write(LIB, V2);
    fx.write("src/b.rs", "pub fn b() {}\n");
    let current = fx.compute();
    fx.review(&current, Some(&[LIB]));

    let recorded = &fx.rounds()[1].files;
    assert!(current.files.contains_key("src/b.rs"), "{current:?}");
    assert_eq!(recorded.get("src/b.rs"), current.files.get("src/b.rs"));
    assert_eq!(fx.due(&current), ["src/b.rs"]);
    let text = fx.refusal(&current);
    assert!(text.contains("src/b.rs"), "{text}");
}

#[test]
fn an_edit_after_a_scoped_round_is_due_again() {
    let fx = Fixture::new(&[]);
    reviewed_twice(&fx);

    fx.write(LIB, V3);
    let edited = fx.compute();
    assert_eq!(fx.due(&edited), [LIB]);
    let text = fx.refusal(&edited);
    assert!(text.contains(LIB), "{text}");

    fx.write(LIB, V2);
    assert_eq!(fx.due(&fx.compute()), Vec::<String>::new());

    // Round 1 recorded this version, and round 2 reviewed its replacement.
    fx.write(LIB, V1);
    let restored = fx.compute();
    assert_eq!(restored.files, fx.rounds()[0].files);
    assert_eq!(fx.due(&restored), [LIB]);
}

#[test]
fn four_rounds_over_one_file_park_scoped_or_not() {
    const FILE: &str = "src/a.rs";
    let mut unscoped = vec![round_with_finding(1, None, FILE)];
    unscoped.extend((2..=4).map(|number| bare_round(number, None)));
    let all = churn(&unscoped);
    assert_eq!((all.counted, all.open), (4, 1), "{all:?}");
    assert_eq!(all.rounds, [1, 2, 3, 4]);
    assert_eq!(all.file, None);
    assert!(all.exhausted(), "{all:?}");

    let mut scoped = vec![round_with_finding(1, None, FILE)];
    scoped.extend((2..=4).map(|number| bare_round(number, Some(&[FILE]))));
    let one_file = churn(&scoped);
    assert_eq!((one_file.counted, one_file.open), (4, 1), "{one_file:?}");
    assert_eq!(one_file.file.as_deref(), Some(FILE));
    assert!(one_file.exhausted(), "{one_file:?}");

    let three = churn(&scoped[..3]);
    assert!(!three.exhausted(), "{three:?}");
}

#[test]
fn one_scoped_round_per_unit_raises_no_file_above_one() {
    let units = ["u1.rs", "u2.rs", "u3.rs", "u4.rs", "u5.rs", "u6.rs"];
    let mut rounds: Vec<ReviewRound> = (1..)
        .zip(units)
        .map(|(number, unit)| bare_round(number, Some(&[unit])))
        .collect();
    rounds[0] = round_with_finding(1, Some(&["u1.rs"]), "u1.rs");
    let per_unit = churn(&rounds);
    assert_eq!((per_unit.counted, per_unit.open), (1, 1), "{per_unit:?}");
    assert!(!per_unit.exhausted(), "{per_unit:?}");

    rounds.push(bare_round(7, None));
    rounds.push(bare_round(8, Some(&["u3.rs"])));
    rounds.push(bare_round(9, Some(&["u3.rs"])));
    let fixed = churn(&rounds);
    assert_eq!(fixed.counted, 4, "{fixed:?}");
    assert_eq!(fixed.file.as_deref(), Some("u3.rs"));
    assert_eq!(fixed.rounds, [3, 7, 8, 9]);
    assert!(fixed.exhausted(), "{fixed:?}");
}

#[test]
fn a_moved_base_keeps_coverage_only_where_proven() {
    const OWN: &str = "src/stage.rs";
    const SHARED: &str = "src/shared.rs";
    let fx = Fixture::in_project();
    let observe = || fingerprint::compute_local(&pinned(&fx.worktree), "main").unwrap();
    commit_file(&fx.worktree, OWN, "pub fn stage() {}\n");
    commit_file(&fx.worktree, SHARED, "pub fn shared() -> u32 { 1 }\n");
    let reviewed = observe();
    fx.review(&reviewed, None);

    commit_file(&fx.project, SHARED, "pub fn shared() -> u32 { 2 }\n");
    commit_file(&fx.project, "src/other.rs", "pub fn other() {}\n");
    let merge = ["merge", "-q", "--no-edit", "-X", "ours", "main"];
    git(&fx.worktree, &merge);
    let current = observe();
    assert_ne!(current.base, reviewed.base);
    assert_eq!(current.files, reviewed.files);

    let all = file_coverage(&fx.rounds(), &current, &fx.exempt(&current));
    assert_eq!(
        coverage_of(&all, OWN),
        Some(Coverage::Covered { round: 1 }),
        "{all:?}"
    );
    assert_eq!(
        coverage_of(&all, SHARED),
        Some(Coverage::Due(DueReason::TargetChanged)),
        "{all:?}"
    );
    assert_eq!(fx.due(&current), [SHARED]);
    let text = fx.refusal(&current);
    assert!(
        text.contains("also changed on the target branch: src/shared.rs"),
        "{text}"
    );
}

const BASE_A: &str = "pub fn a() -> u32 { 0 }\n";
const BASE_FILES: [(&str, &str); 2] = [
    ("src/a.rs", BASE_A),
    ("src/b.rs", "pub fn b() -> u32 { 0 }\n"),
];

/// A deleted and a renamed file stay in the change set, so one scoped round
/// covers them.
fn deleted_and_renamed_files_are_due_once() {
    let fx = Fixture::new(&BASE_FILES);
    fx.write("src/a.rs", "pub fn a() -> u32 { 1 }\n");
    fx.write("src/b.rs", "pub fn b() -> u32 { 1 }\n");
    fx.review(&fx.compute(), None);

    remove(&fx.worktree, "src/a.rs");
    let source = fx.worktree.join("src");
    std::fs::rename(source.join("b.rs"), source.join("c.rs")).unwrap();
    let current = fx.compute();
    let moved = ["src/a.rs", "src/b.rs", "src/c.rs"];
    assert_eq!(fx.due(&current), moved);

    fx.review(&current, Some(&moved));
    fx.assert_passes(&current);
    fx.assert_passes(&fx.compute());
}

/// A reviewed change taken back out leaves the change set, so only an
/// unscoped round covers its absence.
fn dropped_changes_are_due_until_an_unscoped_round() {
    let fx = Fixture::new(&BASE_FILES);
    fx.write("src/n.rs", "pub fn n() {}\n");
    fx.write("src/a.rs", "pub fn a() -> u32 { 1 }\n");
    fx.review(&fx.compute(), None);

    remove(&fx.worktree, "src/n.rs");
    fx.write("src/a.rs", BASE_A);
    let current = fx.compute();
    let left: Vec<&String> = current.files.keys().collect();
    assert_eq!(left, [CONTRACT_FILE]);
    assert_eq!(fx.due(&current), ["src/a.rs", "src/n.rs"]);
    let text = fx.refusal(&current);
    assert!(
        text.contains("no longer changed by the stage, which only an unscoped round covers"),
        "{text}"
    );

    fx.review(&current, None);
    fx.assert_passes(&current);
}

#[test]
fn a_file_deleted_or_renamed_after_its_round_is_due_once_and_then_covered() {
    deleted_and_renamed_files_are_due_once();
    dropped_changes_are_due_until_an_unscoped_round();
}
