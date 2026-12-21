//! Warnings for reasons on dependency edges.

use super::transitive_dependencies;
use crate::plan::schema::{detect_stage_type, StageDefinition, StageType};
use std::collections::{HashMap, HashSet};

/// One warning per edge from a standard stage to a standard stage that itself has a standard
/// stage among its dependencies, when the dependent stage's dependency_why holds no non-blank
/// reason for it; one warning per dependency_why key that is no dependency of its stage.
pub(super) fn check_dependency_reasons(stages: &[StageDefinition]) -> Vec<String> {
    let index_by_id: HashMap<&str, usize> = stages
        .iter()
        .enumerate()
        .map(|(i, stage)| (stage.id.as_str(), i))
        .collect();
    let standard: Vec<bool> = stages
        .iter()
        .map(|stage| matches!(detect_stage_type(stage), StageType::Standard))
        .collect();
    let has_ancestor: Vec<bool> = (0..stages.len())
        .map(|i| {
            transitive_dependencies(i, stages, &index_by_id)
                .iter()
                .any(|&j| standard[j])
        })
        .collect();
    let mut warnings = Vec::new();
    for (i, stage) in stages.iter().enumerate() {
        let mut seen = HashSet::new();
        if standard[i] {
            for dep in &stage.dependencies {
                if !seen.insert(dep) {
                    continue;
                }
                let Some(&j) = index_by_id.get(dep.as_str()) else {
                    continue;
                };
                if standard[j]
                    && has_ancestor[j]
                    && stage
                        .dependency_why
                        .get(dep)
                        .is_none_or(|s| s.trim().is_empty())
                {
                    warnings.push(missing_reason(&stage.id, dep));
                }
            }
        }
        for key in stage.dependency_why.keys() {
            if !stage.dependencies.contains(key) {
                warnings.push(stray_reason(&stage.id, key));
            }
        }
    }
    warnings
}

/// Stage `b` states no reason for its edge to stage `a`.
fn missing_reason(b: &str, a: &str) -> String {
    format!(
        "Stage '{b}': depends on stage '{a}', which itself depends on an implementation stage, \
         so this edge makes the plan deeper than two levels, and dependency_why has no reason \
         for it. State what '{b}' needs from the finished work of '{a}' (behaviour its tests \
         call, or output its text quotes) in dependency_why: {{ {a}: \"<one sentence>\" }}, or \
         move the shared file or type into the first stage and drop the dependency."
    )
}

/// Stage `b` gives a reason for `key`, which it does not depend on.
fn stray_reason(b: &str, key: &str) -> String {
    format!(
        "Stage '{b}': dependency_why names '{key}', which is not a dependency of '{b}'; remove \
         the entry or add the dependency."
    )
}
