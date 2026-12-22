use super::{check, LintContext, LintFinding};
use crate::plan::schema::tests::fixture_unit;
use crate::plan::schema::{ContractSpec, LoomConfig, LoomMetadata, StageDefinition, StageType};

fn contract(i: usize) -> ContractSpec {
    ContractSpec {
        id: format!("c{i}"),
        file: "tests/greeting.rs".to_string(),
        test: Some(format!("greets_{i}")),
        runner: Some("cargo-test".to_string()),
        cwd: None,
        scenario: "a greeting is built".to_string(),
        rejects: "a greeting that ignores the name".to_string(),
    }
}

fn stage(id: &str, stage_type: StageType, contracts: usize) -> StageDefinition {
    StageDefinition {
        id: id.to_string(),
        name: id.to_string(),
        working_dir: ".".to_string(),
        stage_type: Some(stage_type),
        units: if stage_type == StageType::Standard {
            vec![fixture_unit(id)]
        } else {
            Vec::new()
        },
        contracts: (0..contracts).map(contract).collect(),
        ..Default::default()
    }
}

fn findings(stages: Vec<StageDefinition>) -> Vec<LintFinding> {
    let metadata = LoomMetadata {
        loom: LoomConfig {
            version: 2,
            stages,
            ..Default::default()
        },
    };
    let ctx = LintContext {
        metadata: &metadata,
        repo_root: None,
    };
    let mut out = Vec::new();
    check(&ctx, &mut out);
    out
}

#[test]
fn names_the_stage_and_the_count() {
    let out = findings(vec![stage("big", StageType::Standard, 17)]);

    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].stage_id.as_deref(), Some("big"));
    assert!(!out[0].error_in_v2);
    for expected in ["'big'", "17 contracts", "split it at a seam"] {
        assert!(out[0].message.contains(expected), "{}", out[0].message);
    }
}

#[test]
fn sixteen_contracts_draw_nothing() {
    let out = findings(vec![stage("fits", StageType::Standard, 16)]);

    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn other_stage_types_are_not_counted() {
    let out = findings(vec![
        stage("verify", StageType::IntegrationVerify, 17),
        stage("distill", StageType::Knowledge, 17),
    ]);

    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn each_oversized_stage_is_reported_once() {
    let out = findings(vec![
        stage("first", StageType::Standard, 17),
        stage("small", StageType::Standard, 3),
        stage("second", StageType::Standard, 20),
    ]);

    let ids: Vec<_> = out.iter().map(|f| f.stage_id.as_deref()).collect();
    assert_eq!(ids, [Some("first"), Some("second")], "{out:?}");
    assert!(
        out[1].message.contains("20 contracts"),
        "{}",
        out[1].message
    );
}
