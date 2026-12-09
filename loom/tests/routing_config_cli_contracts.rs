//! Binary-level contract: `loom config --list` reports the routing keys, their
//! built-in defaults, and the inherited standard-stage reviewer model.

use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

#[path = "test_support/mod.rs"]
mod test_support;

use test_support::git_repo::TestRepo;

/// `loom config --list` in `project` with every inherited `LOOM_*` variable
/// removed and `LOOM_HOME` an empty directory; asserts exit 0.
fn config_list(project: &Path, home: &Path) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            command.env_remove(key);
        }
    }
    let output = command
        .current_dir(project)
        .env("LOOM_HOME", home)
        .args(["config", "--list"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The value and origin columns of `key`'s row.
fn row(listing: &str, key: &str) -> (String, String) {
    let line = listing
        .lines()
        .find(|line| line.split_whitespace().next() == Some(key))
        .unwrap_or_else(|| panic!("no row for {key} in:\n{listing}"));
    let mut fields = line.split_whitespace().skip(1);
    let value = fields.next().unwrap_or_default().to_string();
    let origin = fields.collect::<Vec<_>>().join(" ");
    (value, origin)
}

fn write_models(project: &Path, body: &str) {
    std::fs::write(
        project.join(".loom/work/config.toml"),
        format!("[models]\n{body}"),
    )
    .unwrap();
}

fn assert_defaults(listing: &str) {
    let defaults = [
        ("models.adjudication_model", "opus"),
        ("models.adjudication_effort", "high"),
        ("models.adjudication_edit_model", "sonnet"),
        ("models.adjudication_edit_effort", "medium"),
        ("models.merge_model", "sonnet"),
        ("models.merge_effort", "medium"),
        ("models.integration_verify_model", "sonnet"),
        ("models.integration_verify_effort", "high"),
        ("models.standard_code_reviewer_model", "opus"),
    ];
    for (key, value) in defaults {
        assert_eq!(row(listing, key).0, value, "{key}");
    }
    assert_eq!(
        row(listing, "models.standard_code_reviewer_model").1,
        "default"
    );
}

#[test]
fn config_list_reports_routing_defaults() {
    let repo = TestRepo::new();
    let project = repo.path();
    std::fs::create_dir_all(project.join(".loom/work")).unwrap();
    let home = TempDir::new().unwrap();
    let standard = "models.standard_code_reviewer_model";

    assert_defaults(&config_list(project, home.path()));

    write_models(project, "code_reviewer_model = \"sonnet\"\n");
    let (value, origin) = row(&config_list(project, home.path()), standard);
    assert_eq!(
        value, "sonnet",
        "an unset standard key inherits code_reviewer_model"
    );
    assert!(origin.starts_with("project"), "origin {origin}");

    write_models(
        project,
        "code_reviewer_model = \"sonnet\"\nstandard_code_reviewer_model = \"haiku\"\n",
    );
    assert_eq!(row(&config_list(project, home.path()), standard).0, "haiku");

    write_models(project, "code_reviewer_model = \"sonnet\"\n");
    assert_eq!(
        row(&config_list(project, home.path()), standard).0,
        "sonnet",
        "clearing the standard override inherits code_reviewer_model again"
    );
}
