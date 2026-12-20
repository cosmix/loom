//! Contracts: the terminal's dry run tells the truth about a missing Codex, and the claude argv
//! registers the marker hook through one shell-safe `--settings` value.

use std::path::{Path, PathBuf};

use super::*;
use crate::pressure::availability::CodexAvailability;

fn models() -> PressureModels {
    PressureModels::resolve(
        crate::cli::types_pressure::PressureModelFlags::default(),
        &crate::fs::work_dir::PressureConfig::default(),
        &crate::user_config::UserConfig::default(),
    )
}

fn dry_run(codex: &CodexAvailability) -> String {
    let models = models();
    render_dry_run(&DryRun {
        rounds: 1,
        invocation: "doc/plans/PLAN-foo.md",
        report: Path::new("/repo/doc/plans/codex-PLAN-foo.md"),
        repo_root: Path::new("/repo"),
        marker: Path::new("/repo/.loom/work/pressure/claude-1.done"),
        codex_log: Path::new("/repo/.loom/work/pressure/codex-1.log"),
        models: &models,
        codex,
        loom_bin: Path::new("/usr/local/bin/loom"),
        agy_report: Path::new("/repo/doc/plans/agy-PLAN-foo.md"),
        agy: &agy::AgyPlan::Unavailable,
    })
}

#[test]
fn the_dry_run_says_codex_is_missing() {
    let missing = dry_run(&CodexAvailability::from_parts(None, false));
    for expected in [
        "The codex CLI is not installed.",
        "Claude review only",
        "/pressure",
    ] {
        assert!(
            missing.contains(expected),
            "{expected:?} absent:\n{missing}"
        );
    }
    for refused in ["$pressure", "/address", "Codex report"] {
        assert!(!missing.contains(refused), "{refused:?} shown:\n{missing}");
    }

    let ready = dry_run(&CodexAvailability::from_parts(
        Some(PathBuf::from("/usr/bin/codex")),
        true,
    ));
    assert!(ready.contains("$pressure"), "{ready}");
    assert!(ready.contains("/address"), "{ready}");
}

#[test]
fn the_claude_argv_registers_the_marker_hook() {
    let slash = "/pressure doc/plans/PLAN-a.md";
    let marker = Path::new("/w with space/it's/claude-1.done");
    let loom_bin = Path::new("/opt/my tools/loom");

    let args = super::spawn::claude_args(slash, marker, "opus", "high", loom_bin);

    let flags: Vec<usize> = (0..args.len())
        .filter(|&i| args[i] == "--settings")
        .collect();
    assert_eq!(flags.len(), 1, "{args:?}");
    let value: serde_json::Value = serde_json::from_str(&args[flags[0] + 1]).unwrap();
    let entries = value["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{value}");
    assert_eq!(entries[0]["matcher"], "Bash", "{value}");
    let hooks = entries[0]["hooks"].as_array().unwrap();
    assert_eq!(hooks.len(), 1, "{value}");
    assert_eq!(hooks[0]["type"], "command", "{value}");
    let expected = format!(
        "{} hook pressure-marker {}",
        shell_escape::escape(loom_bin.to_string_lossy()),
        shell_escape::escape(marker.to_string_lossy())
    );
    assert_eq!(hooks[0]["command"], expected.as_str(), "{value}");
    assert_eq!(args.last().map(String::as_str), Some(slash));
}
