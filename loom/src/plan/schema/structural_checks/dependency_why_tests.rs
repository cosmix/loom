//! Tests for dependency reason warnings.
use super::dependency_why::check_dependency_reasons as check;
use crate::plan::schema::tests::make_stage;
use crate::plan::schema::{LoomMetadata, StageDefinition, StageType};

fn stage(id: &str, deps: &[&str], why: &[(&str, &str)], kind: StageType) -> StageDefinition {
    let mut s = make_stage(id, id);
    s.stage_type = Some(kind);
    s.dependencies = deps.iter().map(|s| s.to_string()).collect();
    s.dependency_why = why
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    s
}
fn standard(id: &str, deps: &[&str], why: &[(&str, &str)]) -> StageDefinition {
    stage(id, deps, why, StageType::Standard)
}
fn chain(reason: &[(&str, &str)]) -> Vec<StageDefinition> {
    vec![
        standard("skeleton", &[], &[]),
        standard("api", &["skeleton"], &[]),
        standard("docs", &["api"], reason),
    ]
}
#[test]
fn a_second_level_edge_without_a_reason_warns_once() {
    let warnings = check(&chain(&[]));
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("'docs'") && warnings[0].contains("'api'"));
}
#[test]
fn a_reason_silences_the_edge() {
    assert!(check(&chain(&[(
        "api",
        "the docs build reads the registry the api fills"
    )]))
    .is_empty());
}
#[test]
fn a_first_level_edge_needs_no_reason() {
    assert!(check(&chain(&[])[..2]).is_empty());
}
#[test]
fn a_dependency_behind_a_knowledge_stage_counts_as_second_level() {
    let stages = vec![
        standard("skeleton", &[], &[]),
        stage("checkpoint", &["skeleton"], &[], StageType::Knowledge),
        standard("api", &["checkpoint"], &[]),
        standard("docs", &["api"], &[]),
    ];
    let warnings = check(&stages);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("'docs'") && warnings[0].contains("'api'"));
}
#[test]
fn a_fan_in_of_two_first_level_stages_needs_no_reason() {
    assert!(check(&[
        standard("alpha", &[], &[]),
        standard("beta", &[], &[]),
        standard("join", &["alpha", "beta"], &[])
    ])
    .is_empty());
}
#[test]
fn a_blank_reason_is_no_reason() {
    assert_eq!(check(&chain(&[("api", "  ")])).len(), 1);
}
#[test]
fn a_reason_for_a_non_dependency_warns() {
    for kind in [StageType::Standard, StageType::Knowledge] {
        let warnings = check(&[stage("owner", &[], &[("missing", "reason")], kind)]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("'owner'") && warnings[0].contains("'missing'"));
    }
}
#[test]
fn non_standard_stages_are_never_asked() {
    let mut stages = chain(&[("api", "reason")]);
    stages.push(stage(
        "verify",
        &["docs"],
        &[],
        StageType::IntegrationVerify,
    ));
    stages.push(stage("checkpoint", &["docs"], &[], StageType::Knowledge));
    assert!(check(&stages).is_empty());
}
#[test]
fn the_warning_names_the_edge_and_both_remedies() {
    let warning = check(&chain(&[]))[0].to_lowercase();
    for text in [
        "'docs'",
        "'api'",
        "dependency_why",
        "state what 'docs' needs from the finished work of 'api'",
        "output its text quotes",
        "move the shared file or type into the first stage",
    ] {
        assert!(warning.contains(text), "missing {text}");
    }
}
#[test]
fn a_stage_definition_reads_dependency_why() {
    let yaml = "loom:\n  version: 1\n  stages:\n    - id: docs\n      name: Docs\n      working_dir: .\n      acceptance: [\"true\"]\n      dependency_why: { api: 'the docs build reads the registry the api fills' }\n";
    let parsed: LoomMetadata = crate::yaml::from_str(yaml).unwrap();
    assert_eq!(
        parsed.loom.stages[0].dependency_why["api"],
        "the docs build reads the registry the api fills"
    );
    assert!(
        crate::yaml::from_str::<LoomMetadata>(&format!("{yaml}      unknown_key: value\n"))
            .is_err()
    );
}
#[test]
fn a_stage_without_the_key_serialises_without_it() {
    let yaml = crate::yaml::to_string(&standard("one", &[], &[])).unwrap();
    assert!(!yaml.contains("dependency_why"));
    let parsed: StageDefinition = crate::yaml::from_str(&yaml).unwrap();
    assert!(parsed.dependency_why.is_empty());
}
