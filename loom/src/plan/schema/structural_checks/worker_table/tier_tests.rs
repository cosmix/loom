use super::{check_worker_tiers, worker_tier_counts};
use crate::plan::schema::{tests::make_stage, StageDefinition, StageType};

fn stage(id: &str, tiers: &[&str]) -> StageDefinition {
    let mut stage = make_stage(id, id);
    let mut table = String::from("| Worker | Role | Tier | Files owned | Shared context | Brief path |\n| --- | --- | --- | --- | --- | --- |\n");
    for (i, tier) in tiers.iter().enumerate() {
        table.push_str(&format!("| worker{i} | role | {tier} | | | |\n"));
    }
    stage.description = Some(table);
    stage
}

#[test]
fn floor_tiers_in_every_spelling_are_silent() {
    let s = stage(
        "floor",
        &[
            "haiku",
            "Haiku",
            "`haiku`",
            "codex terra",
            "Terra",
            "gpt-6.1-terra",
            "codex luna",
            "gpt-6-luna",
            "agy helium",
            "haiku (why: kept)",
        ],
    );
    assert!(check_worker_tiers(std::slice::from_ref(&s)).is_empty());
    assert_eq!(worker_tier_counts(&[s]), (10, 0));
}

#[test]
fn an_effort_note_or_agent_name_does_not_move_a_floor_row() {
    let s = stage(
        "floor",
        &[
            "haiku (effort high)",
            "codex terra (effort medium)",
            "haiku (loom-software-developer)",
        ],
    );
    assert!(check_worker_tiers(&[s]).is_empty());
}

#[test]
fn above_the_floor_without_a_reason_warns_once_per_row() {
    let s = stage(
        "high",
        &[
            "sonnet",
            "opus",
            "opus/xhigh",
            "lead (opus)",
            "opus (loom-senior-software-engineer)",
            "codex sol",
            "Sol",
            "codex astra (gpt-6.2-astra, effort high)",
            "agy neon",
            "",
        ],
    );
    let warnings = check_worker_tiers(&[s]);
    assert_eq!(warnings.len(), 10);
    for (i, warning) in warnings.iter().enumerate() {
        assert!(
            warning.contains("high")
                && warning.contains(&format!("worker{i}"))
                && warning.contains("above the floor lanes")
        );
    }
}

#[test]
fn an_empty_or_unclosed_reason_is_no_reason() {
    let s = stage(
        "empty",
        &["sonnet (why: )", "sonnet (why:)", "sonnet (why: still open"],
    );
    assert_eq!(check_worker_tiers(&[s]).len(), 3);
}

#[test]
fn a_reason_silences_the_warning() {
    let s = stage(
        "reason",
        &[
            "sonnet (why: the retry budget against streaming callers is open)",
            "lead (opus) (why: the store layout is undecided)",
            "sonnet (effort high) (why: x)",
            "sonnet (WHY: kept (nested))",
        ],
    );
    assert!(check_worker_tiers(&[s]).is_empty());
}

#[test]
fn a_non_ascii_tier_cell_never_panics() {
    let s = stage(
        "unicode",
        &["İstanbul (why: the locale suite is open)", "İstanbul"],
    );
    let warnings = check_worker_tiers(&[s]);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("İstanbul"));
}

#[test]
fn a_table_without_a_tier_column_is_silent_and_uncounted() {
    let mut s = stage("missing", &[]);
    s.description = Some("| Worker | Files owned |\n| --- | --- |\n| sonnet | x |".into());
    assert!(check_worker_tiers(std::slice::from_ref(&s)).is_empty());
    assert_eq!(worker_tier_counts(&[s]), (0, 0));
}

#[test]
fn a_duplicate_tier_column_counts_as_no_tier_column() {
    let mut s = stage("duplicate", &[]);
    s.description = Some("| Worker | Tier | Tier | Files owned |\n| --- | --- | --- | --- |\n| x | sonnet | sonnet | x |".into());
    assert!(check_worker_tiers(std::slice::from_ref(&s)).is_empty());
    assert_eq!(worker_tier_counts(&[s]), (0, 0));
}

#[test]
fn a_malformed_table_claims_no_tier() {
    let mut s = stage("bad", &["sonnet"]);
    s.description
        .as_mut()
        .unwrap()
        .push_str("| x | y | z | a | b |\n");
    assert!(check_worker_tiers(std::slice::from_ref(&s)).is_empty());
    assert_eq!(worker_tier_counts(&[s]), (0, 0));
}

#[test]
fn a_table_inside_a_code_block_is_ignored() {
    let mut s = stage("code", &["sonnet"]);
    s.description = Some(format!("```\n{}```", s.description.unwrap()));
    assert!(check_worker_tiers(&[s]).is_empty());
}

#[test]
fn counts_cover_every_row_of_every_stage() {
    let mut a = stage("a", &["haiku", "sonnet"]);
    a.description
        .as_mut()
        .unwrap()
        .push_str("| | role | opus | x | | |\n");
    let mut b = stage("b", &[]);
    b.stage_type = Some(StageType::IntegrationVerify);
    b.description = Some("| Worker | Role | Tier | Files owned | Shared context | Brief path |\n| --- | --- | --- | --- | --- | --- |\n| a | r | haiku | x | | |\n| b | r | opus | x, y, z | | |\n".into());
    assert_eq!(worker_tier_counts(&[a, b]), (2, 2));
}

#[test]
fn the_tier_warning_reaches_the_structural_preflight() {
    let s = stage("preflight", &["sonnet"]);
    let warnings = crate::plan::schema::validate_structural_preflight(&[s], None);
    assert!(warnings.iter().any(|w| w.contains("above the floor lanes")));
    let s = stage("preflight", &["sonnet (why: x)"]);
    let warnings = crate::plan::schema::validate_structural_preflight(&[s], None);
    assert!(!warnings.iter().any(|w| w.contains("above the floor lanes")));
}

#[test]
fn a_blank_or_stray_reason_with_a_trailing_note_is_no_reason() {
    let s = stage(
        "stray",
        &["sonnet (why: ) (effort high)", "sonnet (why: ))"],
    );
    assert_eq!(check_worker_tiers(&[s]).len(), 2);
}

#[test]
fn a_note_must_be_exactly_effort_level_or_an_agent_name() {
    let s = stage("note", &["HAIKU (effortless, really opus)"]);
    assert_eq!(check_worker_tiers(&[s]).len(), 1);
}
