//! Contracts for the file-shape stage: the size ledger keeps no production row,
//! the single-caller fragments are merged away, and no `too_many_arguments`
//! allow or threshold override remains.

use std::path::{Component, Path, PathBuf};

const FRAGMENTS: &[&str] = &[
    "src/commands/stage/complete_cache.rs",
    "src/commands/stage/complete_impact.rs",
    "src/commands/stage/complete_resolved.rs",
    "src/commands/stage/complete_verification.rs",
    "src/commands/stage/skip_retry_report.rs",
    "src/commands/usage/forward_join_native.rs",
    "src/commands/subagents/render_forward.rs",
    "src/cli/types_target.rs",
    "src/cli/types_project.rs",
    "src/cli/types_status_web.rs",
    "src/cli/types_stage_review.rs",
    "src/cli/types_stage_contracts.rs",
    "src/native_worker/supervisor/teardown_mac.rs",
    "src/relay/payload_native.rs",
    "src/orchestrator/core/loop_recovery/child_disposition.rs",
    "src/fs/memory/export_suggestions.rs",
    "src/fs/knowledge/catalog/prose_walk.rs",
];

/// Modules whose names look like test code but hold production code; the
/// maintainability scanner exempts the same three.
const PRODUCTION_NAMED_LIKE_TESTS: &[&str] = &["impact_tests", "wiring_tests", "zero_tests"];

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The scanner's rule: some path component, extension removed, is `tests`,
/// starts with `tests_` or `test_`, or ends with `_tests`, and is not one of
/// the production modules named like tests.
fn is_test_path(relative: &Path) -> bool {
    relative.components().any(|component| match component {
        Component::Normal(part) => Path::new(part)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|name| {
                let shaped = name == "tests"
                    || name.starts_with("tests_")
                    || name.starts_with("test_")
                    || name.ends_with("_tests");
                shaped && !PRODUCTION_NAMED_LIKE_TESTS.contains(&name)
            }),
        _ => false,
    })
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read directory {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn production_ledger_rows_are_retired() {
    let ledger_path = crate_root().join("maintainability-baseline.txt");
    let ledger = std::fs::read_to_string(&ledger_path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", ledger_path.display()));
    let production_rows: Vec<&str> = ledger
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|line| {
            let path = line
                .split_whitespace()
                .nth(1)
                .unwrap_or_else(|| panic!("ledger row without a path: {line}"));
            !is_test_path(Path::new(path))
        })
        .collect();
    assert!(
        production_rows.is_empty(),
        "the size ledger still names production paths:\n{}",
        production_rows.join("\n")
    );
}

#[test]
fn single_caller_fragments_are_merged() {
    let root = crate_root();
    let remaining: Vec<&str> = FRAGMENTS
        .iter()
        .copied()
        .filter(|fragment| root.join(fragment).exists())
        .collect();
    assert!(
        remaining.is_empty(),
        "single-caller fragments still exist:\n{}",
        remaining.join("\n")
    );
}

#[test]
fn no_too_many_arguments_allow() {
    let root = crate_root();
    let mut sources = Vec::new();
    rust_files(&root.join("src"), &mut sources);
    let mut offenders: Vec<String> = sources
        .iter()
        .filter(|path| {
            std::fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
                .contains("clippy::too_many_arguments")
        })
        .map(|path| path.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    offenders.sort();
    for config in ["Cargo.toml", "clippy.toml", ".clippy.toml"] {
        let Ok(text) = std::fs::read_to_string(root.join(config)) else {
            continue;
        };
        if text.contains("too_many_arguments") || text.contains("too-many-arguments-threshold") {
            offenders.push(config.to_string());
        }
    }
    assert!(
        offenders.is_empty(),
        "too_many_arguments is still allowed or configured in:\n{}",
        offenders.join("\n")
    );
}
