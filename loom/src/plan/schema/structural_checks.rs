//! Structural preflight checks used by plan validation. The checks below feed
//! into the same `Vec<String>` `validate_structural_preflight_with` returns -
//! advisory warnings, same severity as its other checks, never hard errors.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::fs::docs_root::DocsRoot;
use crate::models::dispute::strip_control;
use crate::planning::kinds::is_feature_name;

use self::glob_scope::{counted_files, file_entries_overlap};
use super::types::StageDefinition;
use super::types_v2::RegeneratedPath;

pub(super) mod declared_skills;
pub(super) mod dependency_why;
#[cfg(test)]
mod dependency_why_tests;
pub(crate) mod glob_scope;
pub(super) mod shape;
#[cfg(test)]
mod shape_tests;

/// Warn once per stage without a `summary` (absent or blank).
///
/// The dashboard shows `summary` in place of the agent-facing `description`;
/// without it a stage is listed by name only. Applies to every stage type.
pub(super) fn check_missing_summaries(stages: &[StageDefinition]) -> Vec<String> {
    stages
        .iter()
        .filter(|stage| stage.summary.as_deref().is_none_or(|s| s.trim().is_empty()))
        .map(|stage| {
            format!(
                "Stage '{}': no summary; the dashboard shows only the stage name. \
                 Add summary: with 1-3 sentences saying what the stage delivers.",
                stage.id
            )
        })
        .collect()
}

/// Extract standalone and feature brief path-like tokens from free-form text.
///
/// A plain substring/token scan, not a markdown-link parser: split on
/// whitespace and common delimiters, trim surrounding punctuation, and keep
/// tokens under `<root>/plans/briefs/` or `<root>/plans/<feature>/briefs/` with a valid
/// feature name. Templates such as
/// `<root>/plans/briefs/<plan>/<stage-id>/` name a layout, not a file, and are
/// skipped.
pub(crate) fn extract_brief_paths(text: &str, root: &DocsRoot) -> Vec<String> {
    let plans = format!("{}/", root.plans().display());
    extract_prefixed_paths(text, &plans)
        .into_iter()
        .filter(|path| {
            let rest = path.strip_prefix(plans.as_str()).unwrap_or_default();
            let Some((home, rest)) = rest.split_once('/') else {
                return false;
            };
            if home == "briefs" {
                return !rest.is_empty();
            }
            is_feature_name(home)
                && rest
                    .strip_prefix("briefs/")
                    .is_some_and(|suffix| !suffix.is_empty())
        })
        .collect()
}

/// Extract path-like tokens containing `prefix`, skipping placeholder paths.
pub(crate) fn extract_prefixed_paths(text: &str, prefix: &str) -> Vec<String> {
    let mut paths = Vec::new();

    // Skip patterns in `|`-joined words, but keep Markdown link targets inside them.
    // Words without `|` retain the usual token extraction rules.
    let words = text.split_whitespace().flat_map(|word| {
        if word.contains('|') {
            word.split("](")
                .skip(1)
                .filter_map(|link| link.split_once(')').map(|(target, _)| target))
                .collect::<Vec<_>>()
        } else {
            vec![word]
        }
    });
    for token in words.flat_map(|word| word.split(['(', ')', '[', ']', '"', '\'', ',', ';'])) {
        let trimmed = token.trim_matches(|c: char| matches!(c, '.' | ',' | ':' | '`'));
        if let Some(idx) = trimmed.find(prefix) {
            // A backtick closes a code span, so markdown after it (`dir/`.** in
            // bold) is not part of the path and must not reach the glob expander.
            let path = trimmed[idx..].split(['#', '`']).next().unwrap_or_default();
            if path.len() > prefix.len() && !path.contains(['<', '>']) {
                paths.push(path.to_string());
            }
        }
    }

    paths
}

/// Warn when two stages with no dependency relationship (in either
/// direction, transitively) declare overlapping `files:` globs. Two stages
/// with no dependency path between them can execute concurrently, and
/// concurrent writes to the same files are a lost-work hazard.
///
/// Overlap is judged on the glob patterns themselves - a string comparison
/// on each pattern's literal (non-wildcard) prefix, never filesystem
/// expansion - so the check is deterministic and cheap.
pub(super) fn check_overlapping_files_without_dependency(
    stages: &[StageDefinition],
    regenerated: &[RegeneratedPath],
) -> Vec<String> {
    let mut warnings = Vec::new();
    if stages.len() < 2 {
        return warnings;
    }

    let index_by_id: HashMap<&str, usize> = stages
        .iter()
        .enumerate()
        .map(|(idx, stage)| (stage.id.as_str(), idx))
        .collect();

    let closures: Vec<HashSet<usize>> = (0..stages.len())
        .map(|idx| transitive_dependencies(idx, stages, &index_by_id))
        .collect();
    let files: Vec<_> = stages
        .iter()
        .map(|stage| counted_files(stage, regenerated))
        .collect();

    for i in 0..stages.len() {
        for j in (i + 1)..stages.len() {
            // A dependency path in either direction means the two stages
            // cannot run concurrently regardless of file overlap.
            if closures[i].contains(&j) || closures[j].contains(&i) {
                continue;
            }

            for p1 in &files[i] {
                for p2 in &files[j] {
                    if file_entries_overlap(p1, p2, &stages[i].working_dir, &stages[j].working_dir)
                    {
                        warnings.push(overlap_warning(&stages[i].id, p1, &stages[j].id, p2));
                    }
                }
            }
        }
    }

    warnings
}

/// The overlap warning, with control characters stripped from the plan's ids and patterns.
fn overlap_warning(stage: &str, pattern: &str, other: &str, other_pattern: &str) -> String {
    let [stage, pattern, other, other_pattern] =
        [stage, pattern, other, other_pattern].map(|text| strip_control(text, &[]));
    format!(
        "Stage '{stage}': files pattern '{pattern}' overlaps stage '{other}' files pattern \
         '{other_pattern}' with no dependency relationship between them — two stages \
         that can run concurrently must not both write the same files"
    )
}

/// Collect file-ownership warnings that are safe to report before workers run.
///
/// Stage-level glob overlap is the source of DAG concurrency warnings, and the
/// reason each deep dependency edge states is checked.
pub(super) fn check_file_ownership(
    stages: &[StageDefinition],
    regenerated: &[RegeneratedPath],
) -> Vec<String> {
    let mut warnings = check_overlapping_files_without_dependency(stages, regenerated);
    warnings.extend(check_missing_summaries(stages));
    warnings.extend(dependency_why::check_dependency_reasons(stages));
    warnings
}

/// BFS over `dependencies` to compute the set of stage indices `start`
/// transitively depends on.
///
/// `pub(crate)` so the plan rules under `plan::schema` can reuse the same BFS instead of writing a second one.
pub(crate) fn transitive_dependencies(
    start: usize,
    stages: &[StageDefinition],
    index_by_id: &HashMap<&str, usize>,
) -> HashSet<usize> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);

    while let Some(current) = queue.pop_front() {
        for dep in &stages[current].dependencies {
            if let Some(&dep_idx) = index_by_id.get(dep.as_str()) {
                if visited.insert(dep_idx) {
                    queue.push_back(dep_idx);
                }
            }
        }
    }

    visited
}

#[cfg(test)]
mod brief_paths_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(
        id: &str,
        deps: &[&str],
        files: &[&str],
        description: Option<&str>,
    ) -> StageDefinition {
        let mut s = crate::plan::schema::tests::make_stage(id, id);
        s.dependencies = deps.iter().map(|d| d.to_string()).collect();
        s.files = files.iter().map(|f| f.to_string()).collect();
        s.description = description.map(|d| d.to_string());
        s
    }

    #[test]
    fn overlapping_globs_without_dependency_warn() {
        let stages = vec![
            stage("a", &[], &["src/a/**"], None),
            stage("b", &[], &["src/a/config.rs"], None),
        ];
        let warnings = check_overlapping_files_without_dependency(&stages, &[]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("src/a/**"));
        assert!(warnings[0].contains("src/a/config.rs"));
    }

    #[test]
    fn empty_prefix_glob_overlaps_rooted_pattern() {
        let stages = vec![
            stage("a", &[], &["**/*.rs"], None),
            stage("b", &[], &["loom/src/plan/**"], None),
        ];
        let warnings = check_overlapping_files_without_dependency(&stages, &[]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("**/*.rs"));
        assert!(warnings[0].contains("loom/src/plan/**"));
    }

    #[test]
    fn overlap_warnings_strip_control_characters() {
        let stages = vec![
            stage("a\u{1b}[2J", &[], &["src/a/**\u{7}"], None),
            stage("b\r", &[], &["src/a/config\n.rs"], None),
        ];
        let warnings = check_overlapping_files_without_dependency(&stages, &[]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(!warnings[0].contains(char::is_control), "{warnings:?}");
        assert!(warnings[0].contains("src/a/config.rs"), "{warnings:?}");
    }

    #[test]
    fn disjoint_globs_do_not_warn() {
        let stages = vec![
            stage("a", &[], &["src/a/**"], None),
            stage("b", &[], &["src/b/**"], None),
        ];
        assert!(check_overlapping_files_without_dependency(&stages, &[]).is_empty());
    }

    #[test]
    fn overlapping_globs_with_dependency_do_not_warn() {
        let stages = vec![
            stage("a", &[], &["src/a/**"], None),
            stage("b", &["a"], &["src/a/config.rs"], None),
        ];
        assert!(check_overlapping_files_without_dependency(&stages, &[]).is_empty());
    }

    #[test]
    fn transitive_dependency_suppresses_warning() {
        let stages = vec![
            stage("a", &[], &["src/a/**"], None),
            stage("b", &["a"], &[], None),
            stage("c", &["b"], &["src/a/config.rs"], None),
        ];
        assert!(check_overlapping_files_without_dependency(&stages, &[]).is_empty());
    }

    #[test]
    fn regenerated_overlap_is_silent_but_a_real_overlap_still_warns() {
        for (generated, generated_entry, source, file, command) in [
            (
                "web/dist/**",
                "web/dist/**",
                "web/src/**",
                "web/src/app.ts",
                "bun run build",
            ),
            (
                "static/**",
                "static/build/app.js",
                "pkg/store/**",
                "pkg/store/app.py",
                "uv run build-assets",
            ),
        ] {
            let stages = [
                stage("a", &[], &[generated, source], None),
                stage("b", &[], &[generated_entry, file], None),
            ];
            let unfiltered = check_overlapping_files_without_dependency(&stages, &[]);
            assert_eq!(unfiltered.len(), 2, "{unfiltered:?}");
            assert!(unfiltered[0].contains(generated), "{unfiltered:?}");

            let regenerated = [RegeneratedPath {
                paths: vec![generated.to_string()],
                command: command.to_string(),
                working_dir: ".".to_string(),
            }];
            let warnings = check_overlapping_files_without_dependency(&stages, &regenerated);
            assert_eq!(warnings, unfiltered[1..]);
            assert!(warnings[0].contains(source), "{warnings:?}");
            assert!(warnings[0].contains(file), "{warnings:?}");
            assert!(!warnings[0].contains(generated), "{warnings:?}");
        }
    }

    #[test]
    fn missing_and_blank_summaries_each_warn() {
        let mut absent = crate::plan::schema::tests::make_stage("a", "A");
        absent.summary = None;
        let mut blank = crate::plan::schema::tests::make_stage("b", "B");
        blank.summary = Some("  \n ".to_string());

        let warnings = check_missing_summaries(&[absent, blank]);

        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].starts_with("Stage 'a': no summary;"));
        assert!(warnings[1].starts_with("Stage 'b': no summary;"));
    }

    #[test]
    fn present_summary_is_silent() {
        let mut s = crate::plan::schema::tests::make_stage("a", "A");
        s.summary = Some("Ships the thing.".to_string());
        assert!(check_missing_summaries(&[s]).is_empty());
    }
}
