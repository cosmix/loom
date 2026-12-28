//! Tests for the network-domain hint `loom init` prints.

use super::{names_network_domains, network_hint, network_hint_for};
use crate::plan::parser::{parse_plan, ParsedPlan};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

/// A plan whose `loom:` mapping holds `loom_extra` (at two spaces) and whose one
/// stage holds `stage_extra` (at six spaces).
fn plan_text(loom_extra: &str, stage_extra: &str) -> String {
    format!(
        "# Test Plan\n\n<!-- loom METADATA -->\n```yaml\nloom:\n  version: 1\n{loom_extra}  stages:\n    - id: test-stage\n      name: Test Stage\n      working_dir: \".\"\n      acceptance:\n        - \"echo ok\"\n{stage_extra}```\n<!-- END loom METADATA -->\n"
    )
}

fn parse(loom_extra: &str, stage_extra: &str) -> ParsedPlan {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("PLAN-test.md");
    fs::write(&path, plan_text(loom_extra, stage_extra)).unwrap();
    parse_plan(&path).unwrap()
}

/// The YAML lines of a hint, each at two spaces, ready to sit under `loom:`.
fn yaml_under_loom(hint: &str) -> String {
    hint.lines()
        .skip_while(|line| !line.ends_with("(extend `sandbox:` if the plan already has one):"))
        .skip(1)
        .skip_while(|line| line.is_empty())
        .take_while(|line| !line.is_empty())
        .map(|line| {
            format!(
                "  {}\n",
                line.strip_prefix("       ").expect("seven-space YAML line")
            )
        })
        .collect()
}

/// A project directory with a Cargo manifest, so the registry domains are suggested.
fn rust_project() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    dir
}

#[test]
fn hint_names_the_plan_path_the_domains_and_the_rerun_command() {
    let hint = network_hint(
        Path::new("doc/plans/PLAN-x.md"),
        &strings(&["github.com", "crates.io"]),
    );
    assert!(hint.contains("add this under `loom:` in doc/plans/PLAN-x.md"));
    assert!(hint.contains("             - \"github.com\"\n"));
    assert!(hint.contains("             - \"crates.io\"\n"));
    assert!(hint.contains("Then run: loom init doc/plans/PLAN-x.md --clean\n"));
}

#[test]
fn the_printed_yaml_parses_back_to_the_suggested_domains() {
    let domains = strings(&["github.com", "api.github.com", "crates.io"]);
    let hint = network_hint(Path::new("doc/plans/PLAN-x.md"), &domains);
    let plan = parse(&yaml_under_loom(&hint), "");
    assert_eq!(plan.metadata.loom.sandbox.network.allowed_domains, domains);
}

#[test]
fn no_hint_when_the_plan_or_a_stage_names_domains() {
    assert!(!names_network_domains(&parse("", "")));
    assert!(!names_network_domains(&parse(
        "",
        "      sandbox:\n        network:\n          allowed_domains: []\n"
    )));
    let plan_allowed = "  sandbox:\n    network:\n      allowed_domains: [\"example.com\"]\n";
    assert!(names_network_domains(&parse(plan_allowed, "")));
    let plan_additional = "  sandbox:\n    network:\n      additional_domains: [\"example.com\"]\n";
    assert!(names_network_domains(&parse(plan_additional, "")));
    let stage_allowed =
        "      sandbox:\n        network:\n          allowed_domains: [\"example.com\"]\n";
    assert!(names_network_domains(&parse("", stage_allowed)));
}

#[test]
fn hint_uses_the_plan_path_relative_to_the_repo_and_none_without_suggestions() {
    let dir = rust_project();
    let plan = parse("", "");
    let inside = dir.path().join("doc/plans/PLAN-x.md");
    let hint = network_hint_for(&plan, &inside, dir.path()).expect("hint for a Rust project");
    assert!(hint.contains("in doc/plans/PLAN-x.md\n"));
    assert!(network_hint_for(&parse(&yaml_under_loom(&hint), ""), &inside, dir.path()).is_none());
    let bare = TempDir::new().unwrap();
    assert!(network_hint_for(&plan, &inside, bare.path()).is_none());
}
