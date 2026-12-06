use super::*;

/// A synthetic list with multi-member families; the real [`CODEX_MODELS`] has
/// one member per family.
const SYNTHETIC: &[&str] = &[
    "gpt-8-vega",
    "gpt-7.1-vega",
    "gpt-7-vega",
    "gpt-6-vega",
    "gpt-6.1-terra",
    "gpt-6-luna",
];

#[test]
fn candidates_in_newest_member_falls_back_to_older_members_descending() {
    assert_eq!(
        candidates_in(SYNTHETIC, "gpt-8-vega"),
        ["gpt-8-vega", "gpt-7.1-vega", "gpt-7-vega", "gpt-6-vega"]
    );
}

#[test]
fn candidates_in_middle_member_tries_nearest_newer_then_nearest_older() {
    assert_eq!(
        candidates_in(SYNTHETIC, "gpt-7-vega"),
        ["gpt-7-vega", "gpt-7.1-vega", "gpt-8-vega", "gpt-6-vega"]
    );
}

#[test]
fn candidates_in_oldest_member_tries_newer_members_ascending() {
    assert_eq!(
        candidates_in(SYNTHETIC, "gpt-6-vega"),
        ["gpt-6-vega", "gpt-7-vega", "gpt-7.1-vega", "gpt-8-vega"]
    );
}

#[test]
fn candidates_in_never_mixes_tiers() {
    for model in ["gpt-6.1-terra", "gpt-6-luna"] {
        assert_eq!(candidates_in(SYNTHETIC, model), [model]);
    }
}

#[test]
fn candidates_in_unknown_id_is_returned_alone() {
    // Parseable and in the vega family, but absent from the list.
    assert_eq!(candidates_in(SYNTHETIC, "gpt-9-vega"), ["gpt-9-vega"]);
    assert_eq!(candidates_in(SYNTHETIC, "o3"), ["o3"]);
    assert_eq!(candidates_in(SYNTHETIC, ""), [""]);
}

#[test]
fn codex_model_candidates_every_real_family_has_one_member() {
    let mut families = std::collections::HashSet::new();
    for model in CODEX_MODELS {
        let (_, family) = parse_codex_model(model).expect("listed ids parse");
        assert!(families.insert(family), "family {family} listed twice");
        assert_eq!(codex_model_candidates(model), [*model]);
    }
}

#[test]
fn codex_model_candidates_unknown_id_is_returned_alone() {
    assert_eq!(codex_model_candidates("gpt-6.3-sol"), ["gpt-6.3-sol"]);
    assert_eq!(codex_model_candidates("o3"), ["o3"]);
    assert_eq!(codex_model_candidates(""), [""]);
}

#[test]
fn codex_model_candidates_default_is_the_newest_sol() {
    assert_eq!(
        codex_model_candidates(DEFAULT_PRESSURE_CODEX_MODEL)[0],
        DEFAULT_PRESSURE_CODEX_MODEL
    );
    assert!(CODEX_MODELS.contains(&DEFAULT_PRESSURE_CODEX_MODEL));
}

#[test]
fn codex_model_candidates_version_compare_pads_missing_segments() {
    use std::cmp::Ordering;
    assert_eq!(compare_versions(&[6], &[6, 1]), Ordering::Less);
    assert_eq!(compare_versions(&[5, 6], &[6]), Ordering::Less);
    assert_eq!(compare_versions(&[6], &[6, 0]), Ordering::Equal);
    assert_eq!(compare_versions(&[6, 1], &[6]), Ordering::Greater);
}

#[test]
fn codex_model_candidates_parse_rejects_ids_outside_the_shape() {
    assert_eq!(
        parse_codex_model("gpt-6.1-terra"),
        Some((vec![6, 1], "terra"))
    );
    assert_eq!(parse_codex_model("gpt-sol"), None);
    assert_eq!(parse_codex_model("gpt-6-"), None);
    assert_eq!(parse_codex_model("gpt-6.x-sol"), None);
    assert_eq!(parse_codex_model("claude-6-sol"), None);
    assert_eq!(parse_codex_model("gpt-6.2-sol"), Some((vec![6, 2], "sol")));
}

#[test]
fn lane_requires_the_cli_and_a_qualified_boundary() {
    use super::backend::lane_from;
    assert_eq!(
        lane_from(false, false),
        CodexLane::Unavailable(CODEX_CLI_MISSING.into())
    );
    assert_eq!(
        lane_from(false, true),
        CodexLane::Unavailable(CODEX_CLI_MISSING.into())
    );
    assert!(matches!(lane_from(true, false), CodexLane::Unavailable(_)));
    assert_eq!(lane_from(true, true), CodexLane::Native);
}
