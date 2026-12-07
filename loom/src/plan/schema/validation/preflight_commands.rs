//! Repository path warnings for acceptance commands and stage files.

use std::path::{Path, PathBuf};

use super::super::types::StageDefinition;
use super::v2_lints::visit_argvs;
use crate::parser::shell_lex::Word;

const TOOLS: &[(&str, &str)] = &[
    ("cargo", "Cargo.toml"),
    ("npm", "package.json"),
    ("bun", "package.json"),
    ("yarn", "package.json"),
    ("go", "go.mod"),
    ("pytest", "pyproject.toml"),
    ("uv", "pyproject.toml"),
];

fn selector<'a>(argv: &'a [&Word], flag: &str) -> Option<&'a str> {
    for (idx, word) in argv.iter().enumerate() {
        if word.value == "--" {
            break;
        }
        if word.value == flag {
            return argv
                .get(idx + 1)
                .filter(|value| !value.expands)
                .map(|value| value.value.as_str());
        }
        if !word.expands {
            if let Some(value) = word
                .value
                .strip_prefix(flag)
                .and_then(|rest| rest.strip_prefix('='))
            {
                return Some(value);
            }
        }
    }
    None
}

fn config_path(argv: &[&Word], tool: &str, config: &str, cwd: &Path) -> PathBuf {
    let selected = match tool {
        "cargo" => selector(argv, "--manifest-path").map(|value| cwd.join(value)),
        "bun" => selector(argv, "--cwd").map(|value| cwd.join(value).join(config)),
        "go" => selector(argv, "-C").map(|value| cwd.join(value).join(config)),
        _ => None,
    };
    selected.unwrap_or_else(|| cwd.join(config))
}

/// Whether `argv` is `bun <file>`: bun runs a script file without a manifest.
fn bun_runs_file(argv: &[&Word]) -> bool {
    argv.get(1)
        .is_some_and(|word| !word.value.starts_with('-') && word.value.contains(['/', '.']))
}

fn warn(stage: &str, command: &str, root: &Path, warnings: &mut Vec<String>) {
    // A leading `cd <dir>` moves every later command of the criterion; this is
    // a warning lint, so `cd` inside a subshell is treated the same way.
    let mut cwd = root.to_path_buf();
    visit_argvs(command, 0, &mut |argv| {
        let executable = argv[0];
        if argv.iter().any(|word| word.expands) {
            return;
        }
        if executable.value == "cd" {
            if let Some(dir) = argv.get(1) {
                cwd = cwd.join(&dir.value);
            }
            return;
        }
        if executable.command_name() == "bun" && bun_runs_file(argv) {
            return;
        }
        let cwd = cwd.as_path();
        let Some(&(tool, config)) = TOOLS
            .iter()
            .find(|(tool, _)| *tool == executable.command_name())
        else {
            return;
        };
        let path = config_path(argv, tool, config, cwd);
        if !path.exists() {
            warnings.push(format!("Stage '{stage}': Acceptance criterion '{command}' uses '{tool}' but {config} not found at {}", path.display()));
        }
    });
}

fn has_working_dir_prefix(path: &str, working_dir: &str) -> bool {
    Path::new(path).starts_with(Path::new(working_dir))
}

pub(super) fn warn_repo_paths(stage: &StageDefinition, root: &Path, warnings: &mut Vec<String>) {
    let has_working_dir = !stage.working_dir.is_empty() && stage.working_dir != ".";
    let working_dir = if has_working_dir {
        root.join(&stage.working_dir)
    } else {
        root.to_path_buf()
    };

    for criterion in &stage.acceptance {
        warn(&stage.id, criterion.command(), &working_dir, warnings);
    }

    if has_working_dir {
        warn_prefixed_artifacts(stage, warnings);
        warn_prefixed_wiring_sources(stage, warnings);
        warn_prefixed_regression_file(stage, warnings);
    }
}

fn warn_prefixed_artifacts(stage: &StageDefinition, warnings: &mut Vec<String>) {
    for (idx, artifact) in stage.artifacts.iter().enumerate() {
        if has_working_dir_prefix(artifact, &stage.working_dir) {
            warnings.push(format!(
                "Stage '{}': Artifact #{} '{}' may have redundant working_dir prefix '{}'. \
                 Artifact paths are relative to working_dir.",
                stage.id,
                idx + 1,
                artifact,
                stage.working_dir
            ));
        }
    }
}

fn warn_prefixed_wiring_sources(stage: &StageDefinition, warnings: &mut Vec<String>) {
    for (idx, wiring) in stage.wiring.iter().enumerate() {
        if has_working_dir_prefix(&wiring.source, &stage.working_dir) {
            warnings.push(format!(
                "Stage '{}': Wiring #{} source '{}' may have redundant working_dir prefix '{}'. \
                 Wiring paths are relative to working_dir.",
                stage.id,
                idx + 1,
                wiring.source,
                stage.working_dir
            ));
        }
    }
}

fn warn_prefixed_regression_file(stage: &StageDefinition, warnings: &mut Vec<String>) {
    if let Some(ref rt) = stage.regression_test {
        if has_working_dir_prefix(&rt.file, &stage.working_dir) {
            warnings.push(format!(
                "Stage '{}': regression_test.file '{}' may have redundant working_dir prefix '{}'. \
                 Regression test paths are relative to working_dir.",
                stage.id,
                rt.file,
                stage.working_dir
            ));
        }
    }
}

#[cfg(test)]
#[path = "preflight_commands_tests.rs"]
mod tests;
