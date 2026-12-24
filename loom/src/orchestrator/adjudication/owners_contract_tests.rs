//! Contract `one-accept-amends-both-owners`: one accepted verdict on a
//! dispute over the wiring of two completed stages amends both lists, and
//! applying it again amends neither a second time.

use std::path::{Path, PathBuf};

use super::tests::{make_stage, write_request, write_stage, write_verdict};
use super::AdjudicatorRegistry;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::dispute::{
    applied_marker, Citation, CriterionField, CriterionTarget, DisputeKind, DisputeVerdict,
    OwnerEntries, PlanPatch,
};
use crate::models::stage::{StageStatus, StageType, WiringCheck};
use crate::plan::amendment::count_amendments_for_stage;

/// `left` and `right` each own two wiring checks. The disputed one is entry 0
/// of `left` and entry 1 of `right`; the other of each must stay as it is.
const PLAN: &str = r#"# Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: left
      name: left
      working_dir: "."
      acceptance:
        - "true"
      wiring:
        - source: src/entry.txt
          pattern: left_stale
          description: the renamed export
        - source: src/entry.txt
          pattern: left_kept
          description: an export nobody disputes
    - id: right
      name: right
      working_dir: "."
      acceptance:
        - "true"
      wiring:
        - source: src/entry.txt
          pattern: right_kept
          description: an export nobody disputes
        - source: src/entry.txt
          pattern: right_stale
          description: the renamed export
    - id: iv
      name: iv
      working_dir: "."
      stage_type: integration-verify
      dependencies: [left, right]
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#;

fn write_plan(root: &Path) -> (PathBuf, PathBuf) {
    let work = root.join(".loom").join("work");
    std::fs::create_dir_all(work.join("stages")).unwrap();
    let plans = root.join("doc").join("plans");
    std::fs::create_dir_all(&plans).unwrap();
    let plan = plans.join("PLAN-two-owners.md");
    std::fs::write(&plan, PLAN).unwrap();
    let config = format!(
        "[plan]\nsource_path = \"{}\"\nplan_id = \"x\"\nplan_name = \"x\"\n\
         base_branch = \"main\"\n",
        plan.display()
    );
    std::fs::write(work.join("config.toml"), config).unwrap();
    (work, plan)
}

fn write_owner(work: &Path, id: &str, checks: [(&str, &str); 2]) {
    let mut owner = make_stage(id);
    owner.status = StageStatus::Completed;
    owner.merged = true;
    owner.wiring = checks
        .map(|(pattern, description)| WiringCheck {
            source: "src/entry.txt".to_string(),
            pattern: pattern.to_string(),
            description: description.to_string(),
            literal: false,
        })
        .to_vec();
    write_stage(work, &owner);
}

/// The accepted verdict: one `stages` entry with one replacement per owner.
fn accept_for_both() -> DisputeVerdict {
    let replace = |index: usize, pattern: &str| {
        let value =
            format!("source: src/entry.txt\npattern: {pattern}\ndescription: the new export\n");
        serde_json::json!([{ "op": "replace", "index": index, "value": value }])
    };
    DisputeVerdict::Accept {
        plan_patch: PlanPatch {
            inner: serde_json::json!({
                "field": "wiring",
                "stages": [
                    { "stage": "left", "patches": replace(0, "left_fresh") },
                    { "stage": "right", "patches": replace(1, "right_fresh") },
                ],
                "reason": "one reviewed rename moved both exports",
            }),
        },
        citations: vec![Citation {
            file: "src/entry.txt".to_string(),
            line: Some(1),
            excerpt: "left_fresh".to_string(),
            claim: "the exports were renamed".to_string(),
        }],
        reasoning: "both patterns name the export the rename removed".to_string(),
    }
}

/// `iv` in adjudication over its dispute 1, which names both owners, with the
/// accepted verdict on disk.
fn file_dispute_and_verdict(work: &Path) {
    let gone = "the renamed export";
    let kept = "an export nobody disputes";
    write_owner(work, "left", [("left_stale", gone), ("left_kept", kept)]);
    write_owner(work, "right", [("right_kept", kept), ("right_stale", gone)]);
    let mut iv = make_stage("iv");
    iv.stage_type = StageType::IntegrationVerify;
    iv.dispute_count = 1;
    write_stage(work, &iv);
    let kind = DisputeKind::from_target(CriterionTarget {
        field: CriterionField::Wiring,
        criterion_indices: vec![0],
        owner_stage: Some("left".to_string()),
        more_owners: vec![OwnerEntries {
            stage: "right".to_string(),
            criterion_indices: vec![1],
        }],
    });
    write_request(work, "iv", 1, kind);
    write_verdict(work, "iv", 1, accept_for_both(), 1);
}

/// Both lists hold their one replacement, in the plan and in the stage files,
/// the audit log records one amendment per owner, and `iv` is re-queued.
fn assert_amended_once(work: &Path, plan: &Path, when: &str) {
    let text = std::fs::read_to_string(plan).unwrap();
    for (id, expected) in [
        ("left", ["left_fresh", "left_kept"]),
        ("right", ["right_kept", "right_fresh"]),
    ] {
        let owner = load_stage(id, work).unwrap();
        let patterns: Vec<_> = owner.wiring.iter().map(|w| w.pattern.as_str()).collect();
        assert_eq!(patterns, expected, "{when}: wiring of '{id}'");
        assert_eq!(owner.status, StageStatus::Completed, "{when}: '{id}'");
        for pattern in expected {
            let found = text.matches(pattern).count();
            assert_eq!(found, 1, "{when}: {pattern}\n{text}");
        }
        assert!(!text.contains(&format!("{id}_stale")), "{when}: {text}");
        let amendments = count_amendments_for_stage(work, id).unwrap();
        assert_eq!(amendments, 1, "{when}: '{id}' is amended exactly once");
    }
    assert_eq!(count_amendments_for_stage(work, "iv").unwrap(), 0, "{when}");
    let iv = load_stage("iv", work).unwrap();
    assert_ne!(iv.status, StageStatus::NeedsAdjudication, "{when}");
    assert_ne!(iv.status, StageStatus::NeedsHumanReview, "{when}");
    assert_eq!(iv.dispute_count, 1, "{when}: a verdict spends no dispute");
}

#[test]
fn one_accept_amends_both_owners() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, plan) = write_plan(tmp.path());
    file_dispute_and_verdict(&work);
    let before = load_stage("iv", &work).unwrap();
    let registry = AdjudicatorRegistry::new();

    registry.apply_verdict(&work, "iv", 1).unwrap();
    assert_amended_once(&work, &plan, "first apply");

    registry.apply_verdict(&work, "iv", 1).unwrap();
    assert_amended_once(&work, &plan, "second apply");

    // A crash after the amendments and before the filing stage was saved
    // leaves neither receipt nor marker, so the verdict really runs again.
    update_stage("iv", &work, |iv| {
        *iv = before;
        Ok(())
    })
    .unwrap();
    std::fs::remove_file(applied_marker(&work.join("disputes"), "iv", 1)).unwrap();
    registry.apply_verdict(&work, "iv", 1).unwrap();
    assert_amended_once(&work, &plan, "replay after a crash");
}
