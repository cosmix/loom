//! Warnings for broad wiring patterns and missing wiring coverage.

use std::collections::HashMap;

use super::super::detect::detect_stage_type;
use super::super::types::{StageDefinition, StageType};

/// Check wiring pattern quality and return a warning if the pattern is weak.
///
/// Returns Some(warning_message) if the pattern is:
/// - Too short (< 5 characters)
/// - Too generic (".*" or single character)
/// - A common keyword that will match too broadly
pub(crate) fn check_wiring_pattern_quality(pattern: &str) -> Option<String> {
    // List of common keywords that are too generic
    const GENERIC_KEYWORDS: &[&str] = &[
        "use", "import", "require", "from", "const", "let", "var", "fn", "func", "def", "class",
        "struct", "enum", "type", "pub", "mod", "crate",
    ];

    // Pattern is just ".*" - matches everything
    if pattern == ".*" {
        return Some("Pattern '.*' matches everything - use a more specific pattern".to_string());
    }

    // Pattern is a single character (not useful)
    if pattern.len() == 1 {
        return Some("Single character patterns are too generic".to_string());
    }

    // Pattern is too short (less than 5 chars, excluding regex metacharacters)
    let non_meta: String = pattern
        .chars()
        .filter(|c| {
            !matches!(
                *c,
                '.' | '*' | '+' | '?' | '^' | '$' | '[' | ']' | '(' | ')' | '{' | '}' | '|' | '\\'
            )
        })
        .collect();

    if non_meta.len() < 5 {
        return Some(format!(
            "Pattern has only {} significant characters - consider a more specific pattern",
            non_meta.len()
        ));
    }

    // Pattern is just a common keyword
    let pattern_lower = pattern.to_lowercase();
    for keyword in GENERIC_KEYWORDS {
        if pattern_lower == *keyword || pattern == format!("^{}$", keyword) {
            return Some(format!(
                "Pattern '{}' is a common keyword and may match too broadly",
                pattern
            ));
        }
    }

    None
}

/// Check that artifact-producing stages are covered by wiring verification somewhere in the DAG.
///
/// For each Standard stage that declares artifacts, this function checks whether:
/// - The stage itself has wiring checks, OR
/// - Any of its direct dependents have wiring checks, OR
/// - Any integration-verify stage in the plan has wiring checks.
///
/// If none of the above hold, the artifacts risk going unverified.
pub fn check_cross_stage_wiring_coverage(stages: &[StageDefinition]) -> Vec<String> {
    let mut warnings = Vec::new();

    let forward_deps = forward_dependents(stages);
    let any_iv_has_wiring = any_integration_verify_stage_wires(stages);

    for stage in stages {
        if !matches!(detect_stage_type(stage), StageType::Standard) {
            continue;
        }
        if stage.artifacts.is_empty() {
            continue;
        }

        // Stage itself has wiring: covered
        if stage.has_wiring_coverage() || stage.consumer_deferred.is_some() {
            continue;
        }

        // Any integration-verify stage has wiring: covered
        if any_iv_has_wiring {
            continue;
        }

        // Check direct dependents
        let dependents = forward_deps
            .get(stage.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let dependent_has_wiring = dependents.iter().any(|dep_id| {
            stages
                .iter()
                .any(|s| s.id == *dep_id && (!s.wiring.is_empty() || !s.wiring_tests.is_empty()))
        });

        if !dependent_has_wiring {
            warnings.push(format!(
                "Stage '{}': artifacts are not covered by wiring checks in the stage itself, \
                 its dependents, or any integration-verify stage. \
                 Add wiring checks or `reachable`, or declare `consumer_deferred` for a later plan.",
                stage.id
            ));
        }
    }

    warnings
}

pub(super) fn any_integration_verify_stage_wires(stages: &[StageDefinition]) -> bool {
    stages.iter().any(|stage| {
        detect_stage_type(stage) == StageType::IntegrationVerify
            && (!stage.wiring.is_empty() || !stage.wiring_tests.is_empty())
    })
}

fn forward_dependents(stages: &[StageDefinition]) -> HashMap<&str, Vec<&str>> {
    let mut forward_deps = HashMap::<&str, Vec<&str>>::new();
    for stage in stages {
        // Ensure every stage has an entry even if no one depends on it
        forward_deps.entry(stage.id.as_str()).or_default();
        for dep in &stage.dependencies {
            forward_deps
                .entry(dep.as_str())
                .or_default()
                .push(stage.id.as_str());
        }
    }
    forward_deps
}
