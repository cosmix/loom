//! Integration tests for `loom plan verify`

use std::fs;
use std::process::Command;
use tempfile::TempDir;

use super::helpers::{loom_cmd, minimal_valid_plan};

// ── Fixtures ──────────────────────────────────────────────────────────────

/// Plan with version 3 (unsupported).
fn invalid_version_plan() -> &'static str {
    r#"# Bad Version Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 3
  stages:
    - id: stage-one
      name: "Stage One"
      working_dir: "."
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#
}

/// Plan where a stage depends on itself.
fn self_dependency_plan() -> &'static str {
    r#"# Self Dep Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      working_dir: "."
      acceptance:
        - "true"
      dependencies:
        - stage-one
```

<!-- END loom METADATA -->
"#
}

/// Two stages that depend on each other (cycle).
fn dag_cycle_plan() -> &'static str {
    r#"# Cycle Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-a
      name: "Stage A"
      working_dir: "."
      acceptance:
        - "true"
      dependencies:
        - stage-b
    - id: stage-b
      name: "Stage B"
      working_dir: "."
      acceptance:
        - "true"
      dependencies:
        - stage-a
```

<!-- END loom METADATA -->
"#
}

/// Plan that triggers a structural warning (redundant working_dir prefix).
fn structural_warning_plan() -> &'static str {
    r#"# Warning Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "loom"
      acceptance:
        - "loom/target/debug/loom --help"
```

<!-- END loom METADATA -->
"#
}

/// Plan whose stage `description` references a design brief that does not
/// exist under `doc/plans/briefs/`.
fn missing_brief_path_plan() -> &'static str {
    r#"# Missing Brief Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "."
      description: "See doc/plans/briefs/nonexistent.md for design context."
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#
}

/// Two independent stages (no `dependencies:` between them) whose `files:`
/// globs overlap.
fn overlapping_files_no_dependency_plan() -> &'static str {
    r#"# Overlapping Files Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-a
      name: "Stage A"
      stage_type: standard
      working_dir: "."
      files:
        - "src/a/**"
      acceptance:
        - "true"
    - id: stage-b
      name: "Stage B"
      stage_type: standard
      working_dir: "."
      files:
        - "src/a/config.rs"
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#
}

/// Plan with `working_dir: "."` and a cargo acceptance criterion that names
/// its manifest explicitly via `--manifest-path`, pointed at a nested
/// directory rather than the repo root.
fn manifest_selector_plan() -> &'static str {
    r#"# Manifest Selector Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "."
      acceptance:
        - "cargo test --manifest-path loom/Cargo.toml"
```

<!-- END loom METADATA -->
"#
}

/// Plan with malformed YAML inside the metadata block (triggers serde_saphyr::Error).
fn malformed_yaml_plan() -> &'static str {
    r#"# Malformed YAML Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages: [unbalanced
```

<!-- END loom METADATA -->
"#
}

/// Plan whose stage sets `permission_mode: bypass-permissions`. `loom init`
/// refuses this via `crate::sandbox::validate_config`; `plan verify` must
/// reject it too instead of reporting 0 errors on a plan `loom init` would
/// bounce.
fn bypass_permissions_plan() -> &'static str {
    r#"# Bypass Permissions Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "."
      acceptance:
        - "true"
      sandbox:
        permission_mode: bypass-permissions
```

<!-- END loom METADATA -->
"#
}

/// Plan whose stage lists `sandbox.excluded_commands`. Command-prefix
/// exclusions run outside the host sandbox and are rejected everywhere else
/// (schema `validate()` and `crate::sandbox::settings::policy::validate_emittable`);
/// `plan verify` must reject it too.
fn excluded_commands_plan() -> &'static str {
    r#"# Excluded Commands Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "."
      acceptance:
        - "true"
      sandbox:
        excluded_commands: ["git"]
```

<!-- END loom METADATA -->
"#
}

/// Plan that triggers a knowledge-recommendation warning (no knowledge-bootstrap stage).
/// Same shape as `minimal_valid_plan` — emits the "Consider adding a 'knowledge-bootstrap'
/// stage" warning under the knowledge category.
fn knowledge_warning_plan() -> &'static str {
    r#"# Knowledge Warning Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "."
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#
}

const SHAPE_PLAN_HEAD: &str = r#"# Shape Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
"#;

const KNOWLEDGE_BOOTSTRAP_STAGE: &str = r#"    - id: knowledge-bootstrap
      name: "Knowledge Bootstrap"
      summary: "Seed project knowledge."
      stage_type: knowledge
      working_dir: "."
      dependencies: []
      description: "Re-verify the knowledge topics the later stages are briefed from."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
"#;

const API_STAGE: &str = r#"    - id: api
      name: "API"
      summary: "Implement API endpoints."
      stage_type: standard
      working_dir: "."
      dependencies:
        - skeleton
      files:
        - "src/api/**"
      contracts:
        - id: api-handles-requests
          file: "tests/api.rs"
          test: "api_handles_requests"
          runner: cargo-test
          scenario: "a request reaches the handler"
          rejects: "a handler that drops the request"
      units:
        - id: w3-api
          owns: ["src/api/handlers.rs"]
          brief: "doc/plans/briefs/shape/api.md"
          lane: haiku
      acceptance:
        - "true"
"#;

const UI_STAGE: &str = r#"    - id: ui
      name: "UI"
      summary: "Implement UI components."
      stage_type: standard
      working_dir: "."
      dependencies:
        - skeleton
      files:
        - "src/ui/**"
      contracts:
        - id: ui-renders-view
          file: "tests/ui.rs"
          test: "ui_renders_view"
          runner: cargo-test
          scenario: "the view renders an item"
          rejects: "a view that skips the item"
      units:
        - id: w4-ui
          owns: ["src/ui/view.rs"]
          brief: "doc/plans/briefs/shape/ui.md"
          lane: haiku
      acceptance:
        - "true"
"#;

const INTEGRATION_VERIFY_STAGE: &str = r#"    - id: integration-verify
      name: "Integration Verify"
      summary: "Verify combined stages."
      stage_type: integration-verify
      working_dir: "."
      dependencies:
        - docs
        - ui
      units:
        - id: w6-verify
          owns: []
          brief: "doc/plans/briefs/shape/verify.md"
          lane: haiku
      acceptance:
        - "cargo test --all-targets"
"#;

const KNOWLEDGE_DISTILL_STAGE: &str = r#"    - id: knowledge-distill
      name: "Knowledge Distill"
      summary: "Record distilled knowledge."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies:
        - integration-verify
      description: "Curate the stage memories into knowledge."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
```

<!-- END loom METADATA -->
"#;

/// The skeleton stage; `lane` and `why` configure unit `w2`.
fn skeleton_stage(lane: &str, why: &str) -> String {
    format!(
        r#"    - id: skeleton
      name: "Skeleton"
      summary: "Stubs and shared types."
      stage_type: standard
      working_dir: "."
      dependencies:
        - knowledge-bootstrap
      files:
        - "src/lib.rs"
        - "src/api/mod.rs"
      contracts:
        - id: skeleton-registers-types
          file: "tests/skeleton.rs"
          test: "skeleton_registers_types"
          runner: cargo-test
          scenario: "the registry stores a type"
          rejects: "a registry that drops the type"
      units:
        - id: w1
          owns: ["src/lib.rs"]
          brief: "doc/plans/briefs/shape/w1.md"
          lane: haiku
          facts: {{settled: true, mechanical: false, risk: none}}
        - id: w2
          owns: ["src/api/mod.rs"]
          brief: "doc/plans/briefs/shape/w2.md"
          lane: "{lane}"
          why: "{why}"
          facts: {{settled: false, mechanical: false, risk: open-design}}
      acceptance:
        - "true"
"#
    )
}

/// The docs stage; `docs_why` is spliced as a line before its files when it is not empty.
fn docs_stage(docs_why: &str) -> String {
    let docs_why_line = if docs_why.is_empty() {
        String::new()
    } else {
        format!("      {docs_why}\n")
    };
    format!(
        r#"    - id: docs
      name: "Docs"
      summary: "Document the registry."
      stage_type: standard
      working_dir: "."
      dependencies:
        - api
{docs_why_line}      files:
        - "docs/**"
      contracts:
        - id: docs-lists-registry
          file: "tests/docs.rs"
          test: "docs_lists_registry"
          runner: cargo-test
          scenario: "the docs quote the registry"
          rejects: "docs that omit the registry"
      units:
        - id: w5-docs
          owns: ["docs/index.md"]
          brief: "doc/plans/briefs/shape/docs.md"
          lane: haiku
      acceptance:
        - "true"
"#
    )
}

/// The example plan for plan-shape verification; `lane` and `why` configure unit `w2` and
/// `docs_why` is spliced as a line into the `docs` stage.
fn shape_plan(lane: &str, why: &str, docs_why: &str) -> String {
    let mut plan = String::from(SHAPE_PLAN_HEAD);
    plan.push_str(KNOWLEDGE_BOOTSTRAP_STAGE);
    plan.push_str(&skeleton_stage(lane, why));
    plan.push_str(API_STAGE);
    plan.push_str(UI_STAGE);
    plan.push_str(&docs_stage(docs_why));
    plan.push_str(INTEGRATION_VERIFY_STAGE);
    plan.push_str(KNOWLEDGE_DISTILL_STAGE);
    plan
}

/// A version 2 plan with one standard stage and one unit on `lane` with `why`.
fn lane_plan(files: &str, owns: &str, check: &str, lane: &str, why: &str) -> String {
    let (runner, contract_file) = if check.starts_with("bun ") {
        ("bun-test", "web/src/store/load.test.ts")
    } else if check.starts_with("pytest") {
        ("pytest", "tests/store/test_load.py")
    } else {
        ("cargo-test", "tests/store.rs")
    };
    format!(
        "{SHAPE_PLAN_HEAD}{KNOWLEDGE_BOOTSTRAP_STAGE}    - id: build\n      name: \"Build\"\n      \
         summary: \"Builds the store.\"\n      stage_type: standard\n      working_dir: \".\"\n      \
         dependencies: [\"knowledge-bootstrap\"]\n      files: [\"{files}\"]\n      \
         contracts:\n        - id: loads-store\n          file: \"{contract_file}\"\n          \
         test: \"loads_store\"\n          runner: {runner}\n          \
         scenario: \"the store loads an entry\"\n          \
         rejects: \"a loader that drops the entry\"\n      \
         units:\n        - id: w1-store\n          owns: [\"{owns}\"]\n          \
         brief: \"doc/plans/briefs/lane/w1.md\"\n          lane: \"{lane}\"\n          \
         why: \"{why}\"\n          facts: {{settled: false, mechanical: false, risk: open-design}}\n          \
         check: [\"{check}\"]\n      acceptance:\n        - \"{check}\"\n    \
         - id: integration-verify\n      name: \"Integration Verify\"\n      \
         summary: \"Verify combined stages.\"\n      stage_type: integration-verify\n      \
         working_dir: \".\"\n      dependencies: [\"build\"]\n      \
         acceptance:\n        - \"cargo test --all-targets\"\n{KNOWLEDGE_DISTILL_STAGE}"
    )
}

// ── Helpers ───────────────────────────────────────────────────────────────

fn write_plan(dir: &std::path::Path, filename: &str, content: &str) -> std::path::PathBuf {
    let path = dir.join(filename);
    fs::write(&path, content).unwrap();
    path
}

fn run_verify(plan_path: &std::path::Path, extra_args: &[&str]) -> std::process::Output {
    loom_cmd()
        .args(["plan", "verify"])
        .arg(plan_path)
        .args(extra_args)
        .output()
        .expect("failed to run loom plan verify")
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[test]
fn test_valid_plan_exits_zero() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-test.md",
        &minimal_valid_plan("My Test Plan"),
    );
    let out = run_verify(&plan, &[]);
    assert!(
        out.status.success(),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("0 error(s)"), "stdout: {stdout}");
    assert!(stdout.contains("My Test Plan"), "stdout: {stdout}");
}

#[test]
fn test_invalid_version() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-bad.md", invalid_version_plan());
    let out = run_verify(&plan, &[]);
    assert!(!out.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.contains("Unsupported version: 3. Supported versions: 1, 2"),
        "combined output: {combined}"
    );
}

#[test]
fn test_self_dependency() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-self.md", self_dependency_plan());
    let out = run_verify(&plan, &[]);
    assert!(!out.status.success());
}

#[test]
fn test_dag_cycle() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-cycle.md", dag_cycle_plan());
    let out = run_verify(&plan, &[]);
    assert!(!out.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.to_lowercase().contains("circular") || combined.to_lowercase().contains("cycle"),
        "combined output: {combined}"
    );
}

#[test]
fn test_structural_warning_not_strict() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-warn.md", structural_warning_plan());
    let out = run_verify(&plan, &[]);
    // Exit 0 in non-strict mode even with warnings
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("redundant working_dir prefix"),
        "stdout: {stdout}"
    );
}

#[test]
fn test_structural_warning_strict() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-warn.md", structural_warning_plan());
    let out = run_verify(&plan, &["--strict"]);
    assert!(!out.status.success(), "expected exit 1 in strict mode");
}

#[test]
fn test_missing_brief_path_is_an_error() {
    let temp = TempDir::new().unwrap();
    // Input discovery only runs when `find_repo_root` finds a `.git` marker
    // walking up from the plan.
    fs::create_dir(temp.path().join(".git")).unwrap();
    let plan = write_plan(temp.path(), "PLAN-brief.md", missing_brief_path_plan());
    let out = run_verify(&plan, &[]);
    assert!(
        !out.status.success(),
        "a missing input makes loom run refuse, so verify must fail"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("doc/plans/briefs/nonexistent.md (referenced in"),
        "stdout: {stdout}"
    );
}

#[test]
fn test_overlapping_files_without_dependency_warns() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-overlap.md",
        overlapping_files_no_dependency_plan(),
    );
    let out = run_verify(&plan, &[]);
    assert!(
        out.status.success(),
        "expected exit 0 (advisory warning), stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("overlaps stage") && stdout.contains("no dependency relationship"),
        "stdout: {stdout}"
    );
}

#[test]
fn test_manifest_path_selector_no_false_positive() {
    let temp = TempDir::new().unwrap();
    fs::create_dir(temp.path().join(".git")).unwrap();
    fs::create_dir_all(temp.path().join("loom")).unwrap();
    fs::write(
        temp.path().join("loom/Cargo.toml"),
        "[package]\nname=\"x\"\n",
    )
    .unwrap();
    let plan = write_plan(temp.path(), "PLAN-manifest.md", manifest_selector_plan());
    let out = run_verify(&plan, &[]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("Cargo.toml not found"),
        "false positive not fixed, stdout: {stdout}"
    );
}

#[test]
fn test_json_valid() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-json.md",
        &minimal_valid_plan("JSON Plan"),
    );
    let out = run_verify(&plan, &["--json"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    assert_eq!(val["valid"], serde_json::Value::Bool(true));
    assert!(val["plan"]["id"].is_string(), "plan.id must be a string");
    assert!(val["errors"].as_array().unwrap().is_empty());
    assert!(val["levels"].is_array());
}

#[test]
fn test_json_missing_path() {
    let out = loom_cmd()
        .args(["plan", "verify", "--json", "/nonexistent/plan.md"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    assert_eq!(val["valid"], serde_json::Value::Bool(false));
    assert!(!val["errors"].as_array().unwrap().is_empty());
    assert!(val["plan"]["id"].is_null(), "plan.id should be null");
    assert!(val["plan"]["name"].is_null(), "plan.name should be null");
}

#[test]
fn test_json_oversized_plan() {
    let temp = TempDir::new().unwrap();
    let oversized = temp.path().join("PLAN-big.md");
    // 1 MiB + 1 byte
    let data = vec![b'x'; 1_048_577];
    fs::write(&oversized, &data).unwrap();

    // Human mode
    let out_human = run_verify(&oversized, &[]);
    assert!(!out_human.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out_human.stdout),
        String::from_utf8_lossy(&out_human.stderr)
    );
    assert!(
        combined.contains("too large") || combined.contains("limit"),
        "human output: {combined}"
    );

    // JSON mode
    let out_json = run_verify(&oversized, &["--json"]);
    assert!(!out_json.status.success());
    let stdout = String::from_utf8_lossy(&out_json.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("JSON must be valid");
    assert_eq!(val["valid"], serde_json::Value::Bool(false));
    let err_msg = val["errors"][0]["message"].as_str().unwrap_or("");
    assert!(
        err_msg.contains("too large") || err_msg.contains("limit"),
        "error message: {err_msg}"
    );
}

#[test]
fn test_human_missing_path() {
    let out = loom_cmd()
        .args(["plan", "verify", "/nonexistent/plan.md"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("not found") || stderr.contains("Plan file"),
        "stderr: {stderr}"
    );
}

#[test]
fn test_no_color_strips_ansi() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-color.md",
        &minimal_valid_plan("Color Test"),
    );

    // (a) CLICOLOR_FORCE=1 without --no-color: stdout should contain ANSI codes
    let out_colored = loom_cmd()
        .args(["plan", "verify"])
        .arg(&plan)
        .env("CLICOLOR_FORCE", "1")
        .output()
        .unwrap();
    let stdout_colored = String::from_utf8_lossy(&out_colored.stdout);
    assert!(
        stdout_colored.contains('\x1b'),
        "CLICOLOR_FORCE=1 should produce ANSI codes, got: {stdout_colored:?}"
    );

    // (b) CLICOLOR_FORCE=1 WITH --no-color: stdout must contain no ANSI codes
    let out_plain = loom_cmd()
        .args(["plan", "verify", "--no-color"])
        .arg(&plan)
        .env("CLICOLOR_FORCE", "1")
        .output()
        .unwrap();
    let stdout_plain = String::from_utf8_lossy(&out_plain.stdout);
    assert!(
        !stdout_plain.contains('\x1b'),
        "--no-color should strip ANSI codes, got: {stdout_plain:?}"
    );
}

#[test]
fn test_no_side_effects_on_target_repo() {
    use std::collections::BTreeSet;

    // Set up the plan's git repo in its own TempDir
    let plan_repo = TempDir::new().unwrap();
    let plan_root = plan_repo.path();

    // Init git repo
    Command::new("git")
        .args(["init", "-q"])
        .current_dir(plan_root)
        .status()
        .unwrap();

    // Write a valid plan into the repo
    let plan_path = plan_root.join("PLAN-side.md");
    fs::write(&plan_path, minimal_valid_plan("Side Effect Test")).unwrap();

    // Snapshot before
    let before: BTreeSet<String> = snapshot_dir(plan_root);

    // Use a separate cwd to prove we don't pollute the caller's dir
    let caller_cwd = TempDir::new().unwrap();

    loom_cmd()
        .args(["plan", "verify"])
        .arg(&plan_path)
        .current_dir(caller_cwd.path())
        .output()
        .unwrap();

    // Snapshot after
    let after: BTreeSet<String> = snapshot_dir(plan_root);

    assert_eq!(before, after, "plan repo must be unchanged after verify");

    // No state dir, in either spelling, in caller's cwd
    assert!(
        !caller_cwd.path().join(".loom").join("work").exists(),
        ".loom/work/ must not be created in caller's cwd"
    );
    assert!(
        !caller_cwd.path().join(".work").exists(),
        ".work/ must not be created in caller's cwd"
    );
}

/// Recursive directory listing relative to root, sorted.
fn snapshot_dir(root: &std::path::Path) -> std::collections::BTreeSet<String> {
    let mut entries = std::collections::BTreeSet::new();
    collect_entries(root, root, &mut entries);
    entries
}

fn collect_entries(
    base: &std::path::Path,
    dir: &std::path::Path,
    out: &mut std::collections::BTreeSet<String>,
) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        // Skip .git internals to avoid flakiness
        if rel.starts_with(".git") {
            continue;
        }
        out.insert(rel);
        if path.is_dir() {
            collect_entries(base, &path, out);
        }
    }
}

#[test]
fn test_malformed_yaml_in_metadata_block() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-bad-yaml.md", malformed_yaml_plan());

    // Human mode: exit 1 with a YAML parse message on stderr
    let out = run_verify(&plan, &[]);
    assert!(!out.status.success(), "expected exit 1 for malformed YAML");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.contains("YAML parse error") || combined.to_lowercase().contains("yaml"),
        "expected yaml parse error in output, got: {combined}"
    );

    // JSON mode: well-formed JSON envelope with plan.id null and at least one error
    let out_json = run_verify(&plan, &["--json"]);
    assert!(!out_json.status.success());
    let stdout = String::from_utf8_lossy(&out_json.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    assert_eq!(val["valid"], serde_json::Value::Bool(false));
    assert!(
        val["plan"]["id"].is_null(),
        "plan.id should be null on yaml-parse failure"
    );
    let errs = val["errors"].as_array().expect("errors must be an array");
    assert!(!errs.is_empty(), "errors must be non-empty");
    let first_msg = errs[0]["message"].as_str().unwrap_or("");
    assert!(
        first_msg.contains("YAML") || first_msg.to_lowercase().contains("yaml"),
        "first error should mention YAML, got: {first_msg}"
    );
}

#[test]
fn test_json_schema_completeness_and_levels() {
    // Pin the JSON key names and types used by consumers.
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-schema.md",
        &minimal_valid_plan("Schema Plan"),
    );
    let out = run_verify(&plan, &["--json"]);
    assert!(out.status.success(), "expected exit 0");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");

    // Top-level keys
    assert_eq!(val["valid"], serde_json::Value::Bool(true));
    assert!(val["errors"].is_array());
    assert!(val["plan"].is_object());
    assert!(val["warnings"].is_object());
    assert!(val["levels"].is_array());

    // plan.{id,name,source} all present and typed
    assert!(val["plan"]["id"].is_string(), "plan.id must be a string");
    assert!(
        val["plan"]["name"].is_string(),
        "plan.name must be a string"
    );
    assert!(
        val["plan"]["source"].is_string(),
        "plan.source must be a string"
    );
    assert_eq!(val["plan"]["id"], "PLAN-schema");
    assert_eq!(val["plan"]["name"], "Schema Plan");

    // warnings.{structural,knowledge,sandbox,consumers} are all arrays (may be empty)
    assert!(val["warnings"]["structural"].is_array());
    assert!(val["warnings"]["knowledge"].is_array());
    assert!(val["warnings"]["sandbox"].is_array());
    assert!(val["warnings"]["consumers"].is_array());

    // levels is non-empty and the lone stage lands at level 0 with the correct shape
    let levels = val["levels"].as_array().unwrap();
    assert!(!levels.is_empty(), "levels must contain at least one tier");
    let level0 = levels[0].as_array().expect("level 0 must be an array");
    assert_eq!(
        level0.len(),
        1,
        "minimal plan should yield one stage at level 0"
    );
    let stage = &level0[0];
    assert_eq!(stage["id"], "stage-one");
    assert_eq!(stage["name"], "Stage One");
    assert_eq!(stage["stage_type"], "standard");
    assert!(stage["dependencies"].is_array());
    assert!(stage["dependencies"].as_array().unwrap().is_empty());
}

#[test]
fn test_json_strict_with_warnings_exits_one_but_valid_true() {
    // The JSON contract: `valid` reflects schema correctness (no errors), while
    // exit code reflects strictness. A plan with warnings under --strict must
    // exit 1 yet keep valid=true so consumers can tell warnings from errors.
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-strict-json.md",
        structural_warning_plan(),
    );
    let out = run_verify(&plan, &["--json", "--strict"]);
    assert!(
        !out.status.success(),
        "strict mode must exit 1 with warnings"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    assert_eq!(
        val["valid"],
        serde_json::Value::Bool(true),
        "valid must remain true: warnings are not schema errors"
    );
    assert!(val["errors"].as_array().unwrap().is_empty());
    assert!(
        !val["warnings"]["structural"].as_array().unwrap().is_empty(),
        "structural warnings must be reported"
    );
}

#[test]
fn test_knowledge_warning_category_populated() {
    let temp = TempDir::new().unwrap();
    fs::create_dir(temp.path().join(".git")).unwrap(); // a repository root with no knowledge tree
    let plan = write_plan(temp.path(), "PLAN-knowledge.md", knowledge_warning_plan());
    let out = run_verify(&plan, &["--json"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    let knowledge = val["warnings"]["knowledge"]
        .as_array()
        .expect("knowledge category must be an array");
    assert!(
        !knowledge.is_empty(),
        "knowledge category must contain at least one warning"
    );
    let joined: String = knowledge
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains("knowledge-bootstrap"),
        "knowledge warning must mention 'knowledge-bootstrap', got: {joined}"
    );
}

#[test]
fn test_sandbox_warning_category_populated() {
    // `allow_unsandboxed_escape: true` used to trigger this, but
    // `validate_config` now refuses it as a hard error. A redundant
    // `deny_write: [".loom/work/**"]` stays warning-only instead.
    let plan_content = r#"# Sandbox Plan

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  sandbox:
    filesystem:
      deny_write: [".loom/work/**"]
  stages:
    - id: stage-one
      name: "Stage One"
      stage_type: standard
      working_dir: "."
      acceptance:
        - "true"
```

<!-- END loom METADATA -->
"#;
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-sandbox.md", plan_content);
    let out = run_verify(&plan, &["--json"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    let sandbox = val["warnings"]["sandbox"]
        .as_array()
        .expect("sandbox category must be an array");
    assert!(
        !sandbox.is_empty(),
        "redundant .loom/work/** deny_write must warn"
    );
    let joined: String = sandbox
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains(".loom/work"),
        ".loom/work missing: {joined}"
    );
}

#[test]
fn test_bypass_permissions_rejected_as_hard_error() {
    // `loom init` refuses this plan via `crate::sandbox::validate_config`;
    // `plan verify` must exit non-zero and report it as an error, not stay
    // silent about a policy that spawn will refuse.
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-bypass.md", bypass_permissions_plan());
    let out = run_verify(&plan, &["--json"]);
    assert!(
        !out.status.success(),
        "expected exit 1 for bypass-permissions"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    assert_eq!(val["valid"], serde_json::Value::Bool(false));
    let errs = val["errors"].as_array().expect("errors must be an array");
    assert!(!errs.is_empty(), "errors must be non-empty");
    let joined: String = errs
        .iter()
        .filter_map(|e| e["message"].as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains("bypass-permissions"),
        "expected a bypass-permissions error, got: {joined}"
    );
}

#[test]
fn test_excluded_commands_rejected_as_hard_error() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(temp.path(), "PLAN-excluded.md", excluded_commands_plan());
    let out = run_verify(&plan, &["--json"]);
    assert!(
        !out.status.success(),
        "expected exit 1 for sandbox.excluded_commands"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("stdout must be valid JSON");
    assert_eq!(val["valid"], serde_json::Value::Bool(false));
    let errs = val["errors"].as_array().expect("errors must be an array");
    assert!(!errs.is_empty(), "errors must be non-empty");
    let joined: String = errs
        .iter()
        .filter_map(|e| e["message"].as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains("excluded_commands"),
        "expected an excluded_commands error, got: {joined}"
    );
}

#[test]
fn test_json_non_utf8_file_emits_envelope() {
    // A file that passes the size check but is not valid UTF-8 must still
    // produce a well-formed JSON envelope under --json (not raw anyhow text
    // on stderr that would corrupt machine-readable consumers).
    let temp = TempDir::new().unwrap();
    let plan = temp.path().join("PLAN-binary.md");
    // Invalid UTF-8: a lone continuation byte.
    fs::write(&plan, [0xC3, 0x28, b'\n']).unwrap();

    let out = run_verify(&plan, &["--json"]);
    assert!(!out.status.success(), "expected exit 1 on read failure");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout)
        .expect("stdout must be valid JSON even when the input isn't UTF-8");
    assert_eq!(val["valid"], serde_json::Value::Bool(false));
    assert!(val["plan"]["id"].is_null());
    let errs = val["errors"].as_array().expect("errors must be array");
    assert!(!errs.is_empty(), "errors must report the read failure");
    let msg = errs[0]["message"].as_str().unwrap_or("");
    assert!(
        msg.contains("Failed to read") || msg.to_lowercase().contains("utf-8"),
        "expected read-failure message, got: {msg}"
    );
}

// ── Completion backend (proves shell completion is wired end-to-end) ──────

#[test]
fn test_complete_returns_plan_at_top_level() {
    // The dynamic backend powers the generated zsh script. Verify `loom`
    // appears as a completion target for `plan`.
    let temp = TempDir::new().unwrap();
    let out = loom_cmd()
        .args(["complete", "zsh"])
        .arg(temp.path())
        .args(["loom ", "", "loom"])
        .output()
        .expect("failed to run loom complete");
    assert!(
        out.status.success(),
        "loom complete failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines.contains(&"plan"),
        "expected 'plan' among completions, got: {stdout:?}"
    );
}

#[test]
fn test_complete_returns_verify_under_plan() {
    // Same backend, one level deeper: `loom plan ` must offer `verify`.
    let temp = TempDir::new().unwrap();
    let out = loom_cmd()
        .args(["complete", "zsh"])
        .arg(temp.path())
        .args(["loom plan ", "", "plan"])
        .output()
        .expect("failed to run loom complete");
    assert!(
        out.status.success(),
        "loom complete failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines.contains(&"verify"),
        "expected 'verify' as a subcommand, got: {stdout:?}"
    );
}

#[test]
fn test_no_metadata_block() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-nometa.md",
        "# No Metadata Plan\n\nJust a markdown file with no loom metadata block.\n",
    );

    // Human mode: exit 1
    let out = run_verify(&plan, &[]);
    assert!(!out.status.success());

    // JSON mode: plan.id is null, errors describe the missing block
    let out_json = run_verify(&plan, &["--json"]);
    assert!(!out_json.status.success());
    let stdout = String::from_utf8_lossy(&out_json.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("JSON must be valid");
    assert!(val["plan"]["id"].is_null(), "plan.id should be null");
    assert!(!val["errors"].as_array().unwrap().is_empty());
}

const DOCS_WHY_LINE: &str =
    r#"dependency_why: { api: "the docs build reads the registry the api fills" }"#;

#[test]
fn test_verify_prints_the_plan_shape() {
    let temp = TempDir::new().unwrap();
    let plan = write_plan(
        temp.path(),
        "PLAN-shape.md",
        &shape_plan("sonnet", "the registry order is undecided", DOCS_WHY_LINE),
    );
    let out = run_verify(&plan, &["--no-color"]);
    assert!(
        out.status.success(),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let expected = "\
Plan shape
  Implementation stages: 4
  Depth: 3
  Width by level: 1, 2, 1
  loom run -p 2 runs the widest level at once (default: 6)
  Edges between implementation stages:
    api depends on skeleton: shares src/api/** ~ src/api/mod.rs
    ui depends on skeleton: shares no files
    docs depends on api: shares no files (why: the docs build reads the registry the api fills)
  Workers: 5 on a floor lane, 1 above it";
    assert!(
        stdout.contains(expected),
        "expected block:\n{expected}\n\nactual stdout:\n{stdout}"
    );
}

fn assert_lane_why_rule(dir: &std::path::Path, label: &str, build: impl Fn(&str, &str) -> String) {
    let missing = write_plan(
        dir,
        &format!("PLAN-{label}-missing.md"),
        &build("sonnet", ""),
    );
    let out = run_verify(&missing, &[]);
    assert!(
        out.status.success(),
        "{label}: expected exit 0 without --strict, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("above the floor lanes"),
        "{label} stdout: {stdout}"
    );
    let strict = run_verify(&missing, &["--strict"]);
    assert!(
        !strict.status.success(),
        "{label}: expected non-zero with --strict"
    );

    let explained = write_plan(
        dir,
        &format!("PLAN-{label}-ok.md"),
        &build("sonnet", "the registry order is undecided"),
    );
    let ok = run_verify(&explained, &[]);
    assert!(ok.status.success(), "{label}: expected exit 0 with why");
    let ok_stdout = String::from_utf8_lossy(&ok.stdout);
    assert!(
        !ok_stdout.contains("above the floor lanes"),
        "{label} stdout: {ok_stdout}"
    );

    let floor = write_plan(dir, &format!("PLAN-{label}-floor.md"), &build("haiku", ""));
    let floor_out = run_verify(&floor, &[]);
    assert!(
        floor_out.status.success(),
        "{label}: expected exit 0 on floor"
    );
    let floor_stdout = String::from_utf8_lossy(&floor_out.stdout);
    assert!(
        !floor_stdout.contains("above the floor lanes"),
        "{label} stdout: {floor_stdout}"
    );
}

#[test]
fn test_tier_above_the_floor_needs_a_reason() {
    let temp = TempDir::new().unwrap();
    assert_lane_why_rule(temp.path(), "rust", |lane, why| {
        shape_plan(lane, why, DOCS_WHY_LINE)
    });
    assert_lane_why_rule(temp.path(), "ts", |lane, why| {
        lane_plan(
            "web/src/store/**",
            "web/src/store/load.ts",
            "bun test web/src/store",
            lane,
            why,
        )
    });
    assert_lane_why_rule(temp.path(), "py", |lane, why| {
        lane_plan(
            "src/store/**",
            "src/store/load.py",
            "pytest tests/store",
            lane,
            why,
        )
    });
}

#[test]
fn test_dependency_reason_is_required_past_depth_two() {
    let temp = TempDir::new().unwrap();
    let missing = write_plan(
        temp.path(),
        "PLAN-why-missing.md",
        &shape_plan("haiku", "", ""),
    );
    let out = run_verify(&missing, &[]);
    assert!(
        out.status.success(),
        "expected exit 0 without --strict, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("dependency_why") && stdout.contains("docs") && stdout.contains("api"),
        "stdout: {stdout}"
    );

    let strict = run_verify(&missing, &["--strict"]);
    assert!(!strict.status.success(), "expected non-zero with --strict");

    let explained = write_plan(
        temp.path(),
        "PLAN-why-ok.md",
        &shape_plan("haiku", "", DOCS_WHY_LINE),
    );
    let ok = run_verify(&explained, &["--no-color"]);
    let ok_stdout = String::from_utf8_lossy(&ok.stdout);
    assert!(!ok_stdout.contains("dependency_why"), "stdout: {ok_stdout}");
    assert!(
        ok_stdout.contains(
            "docs depends on api: shares no files (why: the docs build reads the registry the api fills)"
        ),
        "stdout: {ok_stdout}"
    );
}
