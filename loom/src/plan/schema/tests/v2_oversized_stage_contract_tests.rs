//! Frozen contract: a standard stage with more than 16 contracts draws one warning to split it.

use std::path::Path;

use super::fixture_unit;
use crate::plan::schema::validation::v2_lints::{run, LintContext, LintFinding};
use crate::plan::schema::{ContractSpec, LoomConfig, LoomMetadata, StageDefinition, StageType};

const NEEDLE: &str = "contracts, more than";

fn contract(i: usize) -> ContractSpec {
    ContractSpec {
        id: format!("c{i}"),
        file: "tests/greeting.rs".to_string(),
        test: Some(format!("greets_{i}")),
        runner: Some("cargo-test".to_string()),
        cwd: None,
        scenario: "a greeting is built for Ada".to_string(),
        rejects: "a greeting that ignores the name".to_string(),
    }
}

fn stage(stage_type: StageType, count: usize) -> StageDefinition {
    StageDefinition {
        id: "big".to_string(),
        name: "big".to_string(),
        working_dir: ".".to_string(),
        stage_type: Some(stage_type),
        units: if stage_type == StageType::Standard {
            vec![fixture_unit("big")]
        } else {
            Vec::new()
        },
        contracts: (0..count).map(contract).collect(),
        ..Default::default()
    }
}

fn plan(stage: StageDefinition) -> LoomMetadata {
    LoomMetadata {
        loom: LoomConfig {
            version: 2,
            stages: vec![stage],
            ..Default::default()
        },
    }
}

/// The findings for `metadata` whose message contains `needle`.
fn matching(metadata: &LoomMetadata, repo_root: Option<&Path>, needle: &str) -> Vec<LintFinding> {
    let ctx = LintContext {
        metadata,
        repo_root,
    };
    run(&ctx, &mut Vec::new())
        .into_iter()
        .filter(|finding| finding.message.contains(needle))
        .collect()
}

#[test]
fn a_standard_stage_with_17_contracts_warns() {
    let findings = matching(&plan(stage(StageType::Standard, 17)), None, NEEDLE);

    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = &findings[0];
    assert_eq!(finding.stage_id.as_deref(), Some("big"));
    assert!(!finding.error_in_v2, "the lint warns: {finding:?}");
    assert!(finding.message.contains("'big'"), "{}", finding.message);
    assert!(
        finding.message.contains("17 contracts"),
        "{}",
        finding.message
    );

    let at_bound = matching(&plan(stage(StageType::Standard, 16)), None, NEEDLE);
    assert!(at_bound.is_empty(), "16 contracts is allowed: {at_bound:?}");

    let other_type = matching(&plan(stage(StageType::IntegrationVerify, 17)), None, NEEDLE);
    assert!(
        other_type.is_empty(),
        "only standard stages count: {other_type:?}"
    );
}
