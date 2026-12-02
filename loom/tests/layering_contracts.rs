//! Layering contracts: which modules may import which, and that moved items
//! keep exactly one importable path.
//!
//! The scans read the text of `src/` through `CARGO_MANIFEST_DIR`. A
//! production file is a `.rs` file under `src/` that is not a test path: no
//! path component equal to `tests`, and a file stem that is not `tests`, does
//! not start with `tests_` or `test_`, and does not end with `_tests` or
//! `_test`. Lines whose first non-blank characters are `//` are ignored.

use std::path::{Path, PathBuf};

use anyhow::Result;
use loom::models::stage::{Stage, StageStatus};

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn is_test_path(rel: &Path) -> bool {
    let dir_is_tests = rel
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|c| c.as_os_str() == "tests");
    let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    dir_is_tests
        || stem == "tests"
        || stem.starts_with("tests_")
        || stem.starts_with("test_")
        || stem.ends_with("_tests")
        || stem.ends_with("_test")
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Production files under `src/<sub>` (or all of `src/` for an empty `sub`),
/// as paths relative to `src/`, each with its comment lines removed.
fn production_files(sub: &str) -> Vec<(PathBuf, String)> {
    let root = src_root();
    let mut paths = Vec::new();
    walk(&root.join(sub), &mut paths);
    let mut files: Vec<(PathBuf, String)> = paths
        .into_iter()
        .filter_map(|p| {
            let rel = p.strip_prefix(&root).ok()?.to_path_buf();
            if is_test_path(&rel) {
                return None;
            }
            let text = std::fs::read_to_string(&p).ok()?;
            Some((rel, strip_comment_lines(&text)))
        })
        .collect();
    files.sort();
    files
}

fn strip_comment_lines(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Byte offsets of every `use` keyword (whole word, followed by whitespace).
fn use_keyword_offsets(text: &str) -> Vec<usize> {
    text.match_indices("use")
        .filter(|(i, _)| {
            let before = text[..*i].chars().next_back();
            let after = text[i + 3..].chars().next();
            !before.is_some_and(is_ident) && after.is_some_and(char::is_whitespace)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Every use statement: (visibility prefix before `use`, body after `use` up to `;`).
fn use_statements(text: &str) -> Vec<(String, String)> {
    use_keyword_offsets(text)
        .into_iter()
        .filter_map(|i| {
            let body_start = i + 3;
            let end = text[body_start..].find(';')? + body_start;
            let line_start = text[..i].rfind('\n').map_or(0, |n| n + 1);
            let prefix = text[line_start..i].trim().to_string();
            Some((prefix, text[body_start..end].trim().to_string()))
        })
        .collect()
}

/// Names at depth one of a `crate::{...}` group body.
fn group_items(body: &str) -> Vec<String> {
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(inner) = compact.strip_prefix("crate::{") else {
        return Vec::new();
    };
    let (mut depth, mut items, mut current, mut at_start) = (1, Vec::new(), String::new(), true);
    for c in inner.chars() {
        if depth == 1 && at_start && is_ident(c) {
            current.push(c);
            continue;
        }
        if !current.is_empty() {
            items.push(std::mem::take(&mut current));
            at_start = false;
        }
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 1 => at_start = true,
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    items
}

fn references_module(text: &str, module: &str) -> bool {
    if text.contains(&format!("crate::{module}::")) || text.contains(&format!("crate::{module};")) {
        return true;
    }
    use_statements(text)
        .iter()
        .any(|(_, body)| group_items(body).iter().any(|item| item == module))
}

fn importers(subs: &[&str], module: &str) -> Vec<String> {
    subs.iter()
        .flat_map(|sub| production_files(sub))
        .filter(|(_, text)| references_module(text, module))
        .map(|(rel, _)| rel.display().to_string())
        .collect()
}

fn contains_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

#[test]
fn only_cli_and_commands_import_commands() {
    let allowed = |rel: &Path| {
        let first = rel.components().next().map(|c| c.as_os_str().to_owned());
        matches!(
            first.as_ref().and_then(|f| f.to_str()),
            Some("commands" | "cli" | "commands.rs" | "cli.rs" | "main.rs" | "lib.rs")
        )
    };
    let offenders: Vec<String> = production_files("")
        .into_iter()
        .filter(|(rel, text)| !allowed(rel) && references_module(text, "commands"))
        .map(|(rel, _)| rel.display().to_string())
        .collect();
    assert!(
        offenders.is_empty(),
        "production files outside src/commands, src/cli, src/main.rs and src/lib.rs reference crate::commands:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn models_fs_git_do_not_import_verify() {
    let offenders = importers(&["models", "fs", "git"], "verify");
    assert!(
        offenders.is_empty(),
        "production files under src/models, src/fs or src/git reference crate::verify:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn testrun_does_not_import_plan() {
    let offenders = importers(&["testrun"], "plan");
    assert!(
        offenders.is_empty(),
        "production files under src/testrun reference crate::plan:\n{}",
        offenders.join("\n")
    );
}

const PERSISTENCE_WORDS: [&str; 6] = [
    "transitions",
    "stage_store",
    "stage_state",
    "load_stage",
    "save_stage",
    "list_all_stages",
];

fn verify_mod_persistence_lines() -> Vec<String> {
    let text =
        std::fs::read_to_string(src_root().join("verify/mod.rs")).expect("read src/verify/mod.rs");
    text.lines()
        .filter(|line| PERSISTENCE_WORDS.iter().any(|w| line.contains(w)))
        .map(str::to_string)
        .collect()
}

type Modify = fn(&mut Stage) -> Result<()>;

#[test]
fn stage_persistence_lives_in_fs() {
    let _load: fn(&str, &Path) -> Result<Stage> = loom::fs::stage_store::load_stage;
    let _save: fn(&Stage, &Path) -> Result<()> = loom::fs::stage_store::save_stage;
    let _list: fn(&Path) -> Result<Vec<Stage>> = loom::fs::stage_store::list_all_stages;
    let _update: fn(&str, &Path, Modify) -> Result<Stage> =
        loom::fs::stage_store::update_stage::<Modify>;
    let _transition: fn(&str, StageStatus, &Path) -> Result<Stage> =
        loom::stage_state::transition_stage;

    let transitions = src_root().join("verify/transitions");
    assert!(
        !transitions.exists(),
        "{} still exists",
        transitions.display()
    );
    let lines = verify_mod_persistence_lines();
    assert!(
        lines.is_empty(),
        "src/verify/mod.rs still names stage persistence:\n{}",
        lines.join("\n")
    );
}

const SHIM_PATHS: [&str; 16] = [
    "commands/subagents/ledger.rs",
    "commands/subagents/resolve.rs",
    "commands/usage/codex_discovery.rs",
    "fs/stage_request/types.rs",
    "commands/stage/criterion_output.rs",
    "commands/status/data.rs",
    "commands/status/render/attention_model.rs",
    "commands/stage/contracts/freeze/prepared.rs",
    "commands/run/graph_loader.rs",
    "verify/criteria/environment.rs",
    "commands/stage/complete_verification_v2.rs",
    "status/merge_status.rs",
    "daemon/server/contracts.rs",
    "daemon/server/control_block.rs",
    "daemon/server/dispute.rs",
    "daemon/server/dispute_kinds.rs",
];

const MOVED_FILES: [&str; 2] = [
    "verify/tool_artifacts.rs",
    "plan/schema/validation/shell_lex.rs",
];

#[test]
fn re_export_shims_are_gone() {
    let root = src_root();
    let remaining: Vec<&str> = SHIM_PATHS
        .iter()
        .chain(MOVED_FILES.iter())
        .copied()
        .filter(|rel| root.join(rel).exists())
        .collect();
    assert!(
        remaining.is_empty(),
        "shim files still exist under src/:\n{}",
        remaining.join("\n")
    );
}

const MOVED_ITEMS: [&str; 10] = [
    "FailureKind",
    "ImpactFailure",
    "IntegrityEvent",
    "EventKind",
    "Finding",
    "OpenFinding",
    "RulingKind",
    "StageRequest",
    "tool_artifacts",
    "shell_lex",
];

fn is_public_prefix(prefix: &str) -> bool {
    let compact: String = prefix.chars().filter(|c| !c.is_whitespace()).collect();
    compact.ends_with("pub") || compact.ends_with("pub(crate)") || compact.ends_with("pub(super)")
}

#[test]
fn moved_items_have_one_home() {
    let mut aliases = Vec::new();
    // `verify/impact_tests.rs` is the `impact_tests` module file, not a test,
    // though its stem ends in `_tests`; it is the file that re-exports
    // `FailureKind` and `ImpactFailure` today, so the scan reads it by name.
    let impact_module = PathBuf::from("verify/impact_tests.rs");
    let impact_text = std::fs::read_to_string(src_root().join(&impact_module))
        .map(|t| strip_comment_lines(&t))
        .unwrap_or_default();
    for (rel, text) in ["verify", "commands", "daemon"]
        .iter()
        .flat_map(|s| production_files(s))
        .chain(std::iter::once((impact_module, impact_text)))
    {
        for (prefix, body) in use_statements(&text) {
            if is_public_prefix(&prefix)
                && MOVED_ITEMS.iter().any(|item| contains_word(&body, item))
            {
                aliases.push(format!("{}: {prefix} use {body};", rel.display()));
            }
        }
    }
    aliases.extend(
        verify_mod_persistence_lines()
            .into_iter()
            .map(|l| format!("verify/mod.rs: {l}")),
    );
    assert!(
        aliases.is_empty(),
        "moved items keep a second importable path:\n{}",
        aliases.join("\n")
    );
}
