//! An integration-verify stage's dispute over a completed stage's wiring
//! entry, end to end: an accepted verdict amends THAT stage's wiring, in the
//! plan and its stage file, and re-queues the disputing stage.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::feedback::read_feedback;
use super::tests::{make_stage, write_request, write_stage, write_verdict};
use super::verdict::{parse_and_validate_for, ValidationOutcome};
use super::{AdjudicatorRegistry, MAX_APPLY_ATTEMPTS};
use crate::fs::stage_files::find_stage_file;
use crate::fs::stage_store::load_stage;
use crate::models::dispute::{
    Citation, CriterionField, CriterionTarget, DisputeKind, DisputeVerdict, OwnerEntries, PlanPatch,
};
use crate::models::stage::{StageStatus, StageType, WiringCheck};
use crate::plan::amendment::{
    apply_amendment, count_amendments_for_stage, AmendmentField, AmendmentPatch, AmendmentRequest,
};

/// `up` owns one wiring check the merged tree no longer satisfies; `iv` is
/// the integration-verify stage that re-verifies it.
const PLAN: &str = r#"# Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: up
      name: up
      working_dir: "."
      acceptance:
        - "true"
      wiring:
        - source: src/mod.rs
          pattern: "use old_export;"
          description: the old re-export
    - id: side
      name: side
      working_dir: "."
      acceptance:
        - "true"
      wiring:
        - source: src/mod.rs
          pattern: "use side_export;"
          description: the other old re-export
    - id: iv
      name: iv
      working_dir: "."
      stage_type: integration-verify
      dependencies: [up, side]
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#;

fn setup(root: &Path) -> (PathBuf, PathBuf) {
    let work = root.join(".loom").join("work");
    std::fs::create_dir_all(work.join("stages")).unwrap();
    let plans = root.join("doc").join("plans");
    std::fs::create_dir_all(&plans).unwrap();
    let plan = plans.join("PLAN-owner-wiring.md");
    std::fs::write(&plan, PLAN).unwrap();
    let config = format!(
        "[plan]\nsource_path = \"{}\"\nplan_id = \"x\"\nplan_name = \"x\"\n\
         base_branch = \"main\"\n",
        plan.display()
    );
    std::fs::write(work.join("config.toml"), config).unwrap();
    (work, plan)
}

fn accept_replacing_wiring_0() -> DisputeVerdict {
    DisputeVerdict::Accept {
        plan_patch: PlanPatch {
            inner: serde_json::json!({
                "field": "wiring",
                "patches": [{
                    "op": "replace",
                    "index": 0,
                    "value": "source: src/mod.rs\npattern: \"use new_export;\"\n\
                              description: the new re-export\n",
                }],
                "reason": "the integration fix replaced the export",
            }),
        },
        citations: vec![Citation {
            file: "src/mod.rs".to_string(),
            line: Some(1),
            excerpt: "use new_export;".to_string(),
            claim: "the export moved".to_string(),
        }],
        reasoning: "the old export would be an unused import".to_string(),
    }
}

/// `up` completed and merged with the stale check; `iv` the integration-verify
/// stage in adjudication over dispute 1, which names `up`'s wiring 0.
fn file_owner_dispute(work: &Path) {
    let mut up = make_stage("up");
    up.status = StageStatus::Completed;
    up.merged = true;
    up.completed_commit = Some("abc1234".to_string());
    up.wiring = vec![WiringCheck {
        source: "src/mod.rs".to_string(),
        pattern: "use old_export;".to_string(),
        description: "the old re-export".to_string(),
        literal: false,
    }];
    write_stage(work, &up);
    let mut iv = make_stage("iv");
    iv.stage_type = StageType::IntegrationVerify;
    write_stage(work, &iv);
    let kind = DisputeKind::from_target(CriterionTarget {
        field: CriterionField::Wiring,
        criterion_indices: vec![0],
        owner_stage: Some("up".to_string()),
        more_owners: Vec::new(),
    });
    write_request(work, "iv", 1, kind);
    write_verdict(work, "iv", 1, accept_replacing_wiring_0(), 1);
}

#[test]
fn an_accepted_owner_wiring_verdict_amends_the_owner_stage() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, plan) = setup(tmp.path());
    file_owner_dispute(&work);

    AdjudicatorRegistry::new()
        .apply_verdict(&work, "iv", 1)
        .unwrap();

    let amended_plan = std::fs::read_to_string(&plan).unwrap();
    assert!(amended_plan.contains("use new_export;"), "{amended_plan}");
    assert!(!amended_plan.contains("use old_export;"), "{amended_plan}");
    let up = load_stage("up", &work).unwrap();
    assert_eq!(up.wiring.len(), 1);
    assert_eq!(up.wiring[0].pattern, "use new_export;");
    assert_eq!(up.status, StageStatus::Completed);
    assert_eq!(
        up.completed_commit.as_deref(),
        Some("abc1234"),
        "a merged owner keeps the commit its merge was verified against"
    );
    let iv = load_stage("iv", &work).unwrap();
    assert!(
        iv.wiring.is_empty(),
        "the filing stage's own list is untouched"
    );
    assert_ne!(iv.status, StageStatus::NeedsAdjudication);
    assert_ne!(iv.status, StageStatus::NeedsHumanReview);
}

/// The kind of a dispute over wiring 0 of both `up` and `side`.
fn two_owner_kind() -> DisputeKind {
    DisputeKind::from_target(CriterionTarget {
        field: CriterionField::Wiring,
        criterion_indices: vec![0],
        owner_stage: Some("up".to_string()),
        more_owners: vec![OwnerEntries {
            stage: "side".to_string(),
            criterion_indices: vec![0],
        }],
    })
}

/// A `stages` entry replacing wiring `index` with `pattern`.
fn stage_entry(stage: &str, index: usize, pattern: &str) -> Value {
    let value = format!("source: src/mod.rs\npattern: \"{pattern}\"\ndescription: new\n");
    json!({ "stage": stage, "patches": [{ "op": "replace", "index": index, "value": value }] })
}

/// An accept of the two-owner dispute with `stages` as given.
fn raw_accept(stages: Value) -> String {
    json!({
        "verdict": "accept",
        "reasoning": "one rename moved both",
        "citations": [{ "file": "src/mod.rs", "excerpt": "use", "claim": "renamed" }],
        "plan_patch": { "field": "wiring", "stages": stages, "reason": "renamed" },
    })
    .to_string()
}

/// `iv` in adjudication over both owners with an accept of `stages` recorded
/// as the daemon records it.
fn file_two_owner_dispute(work: &Path, stages: Value) {
    for (id, pattern) in [("up", "use old_export;"), ("side", "use side_export;")] {
        let mut owner = make_stage(id);
        owner.status = StageStatus::Completed;
        owner.merged = true;
        owner.wiring = vec![WiringCheck {
            source: "src/mod.rs".to_string(),
            pattern: pattern.to_string(),
            description: "old".to_string(),
            literal: false,
        }];
        write_stage(work, &owner);
    }
    let mut iv = make_stage("iv");
    iv.stage_type = StageType::IntegrationVerify;
    iv.dispute_count = 1;
    write_stage(work, &iv);
    write_request(work, "iv", 1, two_owner_kind());
    let outcome = parse_and_validate_for(&raw_accept(stages), &two_owner_kind());
    let ValidationOutcome::Verdict(verdict) = outcome else {
        panic!("{outcome:?}");
    };
    write_verdict(work, "iv", 1, verdict, 1);
}

fn pattern_of(work: &Path, stage: &str) -> String {
    load_stage(stage, work).unwrap().wiring[0].pattern.clone()
}

#[test]
fn a_two_owner_accept_amends_both_once_however_often_it_applies() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, _plan) = setup(tmp.path());
    let stages = json!([
        stage_entry("up", 0, "use new_up;"),
        stage_entry("side", 0, "use new_side;"),
    ]);
    file_two_owner_dispute(&work, stages);
    let registry = AdjudicatorRegistry::new();

    for _ in 0..2 {
        registry.apply_verdict(&work, "iv", 1).unwrap();
        assert_eq!(pattern_of(&work, "up"), "use new_up;");
        assert_eq!(pattern_of(&work, "side"), "use new_side;");
        assert_eq!(count_amendments_for_stage(&work, "up").unwrap(), 1);
        assert_eq!(count_amendments_for_stage(&work, "side").unwrap(), 1);
        assert_eq!(load_stage("iv", &work).unwrap().dispute_count, 1);
    }
    let notice = read_feedback(&work, "iv").unwrap().unwrap();
    assert!(
        notice.contains("stage 'up' wiring 0 replaced; stage 'side' wiring 0 replaced"),
        "{notice}"
    );
    assert!(!notice.contains("Not amended"), "{notice}");
}

#[test]
fn a_subset_is_applied_and_the_owner_left_out_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, _plan) = setup(tmp.path());
    file_two_owner_dispute(&work, json!([stage_entry("side", 0, "use new_side;")]));

    AdjudicatorRegistry::new()
        .apply_verdict(&work, "iv", 1)
        .unwrap();

    assert_eq!(pattern_of(&work, "up"), "use old_export;");
    assert_eq!(pattern_of(&work, "side"), "use new_side;");
    let notice = read_feedback(&work, "iv").unwrap().unwrap();
    assert!(notice.contains("Not amended: stage 'up'."), "{notice}");
}

#[test]
fn a_malformed_stages_list_is_refused_by_name() {
    let good = stage_entry("up", 0, "use new_up;");
    let mut inner_stage = good.clone();
    inner_stage["patches"][0]["stage"] = json!("side");
    let mut beside = good.clone();
    beside["patch"] = json!({ "op": "delete", "index": 0 });
    let mut own_reason = good.clone();
    own_reason["reason"] = json!("its own");
    let mut own_field = good.clone();
    own_field["field"] = json!("reachable");
    let cases = [
        (json!([beside]), "carries 'patch'"),
        (json!([own_reason]), "carries 'reason'"),
        (json!([own_field]), "carries 'field'"),
        (json!([stage_entry("iv", 0, "x")]), "names 'iv'"),
        (json!([good, good]), "'up' twice"),
        (json!([]), "non-empty 'stages'"),
        (json!([inner_stage]), "carries a 'stage' key"),
        (json!([stage_entry("side", 1, "x")]), "Stage 'side':"),
    ];
    for (stages, expected) in cases {
        let outcome = parse_and_validate_for(&raw_accept(stages), &two_owner_kind());
        let ValidationOutcome::Verdict(DisputeVerdict::NeedsMoreEvidence { questions }) = outcome
        else {
            panic!("{expected}: {outcome:?}");
        };
        assert!(questions[0].contains(expected), "{expected}: {questions:?}");
    }
}

#[test]
fn a_one_owner_verdict_still_parses_as_a_single_patch_list() {
    let kind = DisputeKind::from_target(CriterionTarget {
        field: CriterionField::Wiring,
        criterion_indices: vec![0],
        owner_stage: Some("up".to_string()),
        more_owners: Vec::new(),
    });
    let DisputeVerdict::Accept { plan_patch, .. } = accept_replacing_wiring_0() else {
        unreachable!()
    };
    let raw = json!({
        "verdict": "accept",
        "reasoning": "r",
        "citations": [{ "file": "src/mod.rs", "excerpt": "use", "claim": "c" }],
        "plan_patch": plan_patch.inner,
    });
    let outcome = parse_and_validate_for(&raw.to_string(), &kind);
    let ValidationOutcome::Verdict(DisputeVerdict::Accept { plan_patch, .. }) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(plan_patch.inner["patches"][0]["index"], 0);
    assert!(plan_patch.inner.get("stages").is_none());
}

#[test]
fn a_rejected_two_owner_dispute_names_both_owners_for_the_human() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, _plan) = setup(tmp.path());
    file_two_owner_dispute(&work, json!([stage_entry("up", 0, "use new_up;")]));
    let reject = DisputeVerdict::Reject {
        citations: Vec::new(),
        reasoning: "both checks are right".to_string(),
    };
    write_verdict(&work, "iv", 1, reject, 1);

    AdjudicatorRegistry::new()
        .apply_verdict(&work, "iv", 1)
        .unwrap();

    let reason = load_stage("iv", &work).unwrap().review_reason.unwrap();
    assert!(
        reason.contains("of each of stages 'up', 'side'"),
        "{reason}"
    );
}

/// A `stages` list whose `side` patch inserts past the end of its list, so
/// that amendment fails after `up`'s applied.
#[test]
fn the_review_reason_names_the_owner_amended_before_a_later_one_failed() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, _plan) = setup(tmp.path());
    let mut side = stage_entry("side", 99, "use new_side;");
    side["patches"][0]["op"] = json!("insert");
    let stages = json!([stage_entry("up", 0, "use new_up;"), side]);
    file_two_owner_dispute(&work, stages);
    let registry = AdjudicatorRegistry::new();

    for _ in 0..MAX_APPLY_ATTEMPTS {
        let _ = registry.apply_verdict(&work, "iv", 1);
    }

    let reason = load_stage("iv", &work).unwrap().review_reason.unwrap();
    assert!(reason.contains("already amended: stage 'up'"), "{reason}");
    assert_eq!(count_amendments_for_stage(&work, "up").unwrap(), 1);
    assert_eq!(count_amendments_for_stage(&work, "side").unwrap(), 0);
}

#[test]
fn a_retry_after_a_later_owner_failed_amends_each_owner_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, _plan) = setup(tmp.path());
    let stages = json!([
        stage_entry("up", 0, "use new_up;"),
        stage_entry("side", 0, "use new_side;"),
    ]);
    file_two_owner_dispute(&work, stages);
    let side = find_stage_file(&work.join("stages"), "side")
        .unwrap()
        .unwrap();
    let away = tmp.path().join("side.away");
    std::fs::rename(&side, &away).unwrap();
    let registry = AdjudicatorRegistry::new();

    let error = registry.apply_verdict(&work, "iv", 1).unwrap_err();
    assert!(format!("{error:#}").contains("already amended: stage 'up'"));
    std::fs::rename(&away, &side).unwrap();
    registry.apply_verdict(&work, "iv", 1).unwrap();

    assert_eq!(pattern_of(&work, "up"), "use new_up;");
    assert_eq!(pattern_of(&work, "side"), "use new_side;");
    assert_eq!(count_amendments_for_stage(&work, "up").unwrap(), 1);
    assert_eq!(count_amendments_for_stage(&work, "side").unwrap(), 1);
}

/// Dispute ids are numbered per filing stage. The owner's own dispute 1
/// already amended its wiring; the integration-verify stage's dispute 1 is a
/// different verdict and must still apply, not read as that one replayed.
#[test]
fn an_owner_verdict_is_not_mistaken_for_the_owners_own_dispute_of_the_same_id() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, plan) = setup(tmp.path());
    file_owner_dispute(&work);
    let own = AmendmentRequest {
        stage_id: "up".to_string(),
        field: AmendmentField::Wiring,
        patch: AmendmentPatch::Replace {
            index: 0,
            value: "source: src/mod.rs\npattern: \"use mid_export;\"\n\
                    description: the interim re-export\n"
                .to_string(),
        },
        reason: None,
        dispute_id: Some("1.0".to_string()),
    };
    apply_amendment(&plan, &work, own).unwrap();

    AdjudicatorRegistry::new()
        .apply_verdict(&work, "iv", 1)
        .unwrap();

    let amended_plan = std::fs::read_to_string(&plan).unwrap();
    assert!(amended_plan.contains("use new_export;"), "{amended_plan}");
    assert!(!amended_plan.contains("use mid_export;"), "{amended_plan}");
    assert_eq!(count_amendments_for_stage(&work, "up").unwrap(), 2);
    assert_eq!(count_amendments_for_stage(&work, "iv").unwrap(), 0);
}
