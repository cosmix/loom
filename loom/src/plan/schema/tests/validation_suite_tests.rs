//! Tests for the full-suite `cargo test` detection and warning.

use super::{fixture_unit, make_stage};
use crate::plan::schema::types::{
    AcceptanceCriterion, CodeReviewConfig, StageDefinition, StageType, TruthCheck, UnitSpec,
};
use crate::plan::schema::validation::validate_structural_preflight;
use crate::plan::schema::validation_suite::is_full_suite_run;

const FULL_SUITE_COMMANDS: &[&str] = &[
    "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast -- --skip a --skip b",
    "cargo test --all-targets",
    "cargo test",
    "cargo test --workspace",
    "cargo test --all-targets -- --skip a",
    "cargo nextest run",
];

const SCOPED_COMMANDS: &[&str] = &[
    r#"cargo test --manifest-path loom/Cargo.toml --all-targets global_config_tier 2>&1 | rg -q "test result: ok""#,
    "cargo test --lib user_config",
    "cargo test --test integration hooks_read_guard",
    "cargo test --manifest-path loom/Cargo.toml -p loom-map",
    "cargo build --all-targets",
    "cargo test -- --ignored",
    "cargo test -- --exact my::test",
    "cargo test --all-targets --no-run",
    "cargo nextest run -E 'test(foo)'",
    "cargo nextest run --lib",
];

#[test]
fn test_is_full_suite_run_detects_unfiltered_runs() {
    for command in FULL_SUITE_COMMANDS {
        assert!(
            is_full_suite_run(command),
            "expected full-suite run for: {command}"
        );
    }
}

#[test]
fn test_is_full_suite_run_ignores_scoped_runs() {
    for command in SCOPED_COMMANDS {
        assert!(
            !is_full_suite_run(command),
            "expected scoped (non-full-suite) run for: {command}"
        );
    }
}

const FULL_AND_FILTERED: &[(&str, &str)] = &[
    ("cargo test", "cargo test --lib foo::"),
    ("bunx vitest run", "bunx vitest run src/a.test.ts"),
    ("uv run pytest", "uv run pytest tests/test_a.py"),
    ("bunx jest", "bunx jest src/a.test.ts"),
    ("go test ./...", "go test ./pkg/a"),
];

#[test]
fn test_is_full_suite_run_covers_other_runners() {
    for (full, filtered) in FULL_AND_FILTERED {
        assert!(is_full_suite_run(full), "expected full run for: {full}");
        assert!(
            !is_full_suite_run(filtered),
            "expected filtered run for: {filtered}"
        );
    }
}

fn subsumed_warnings(stage_type: Option<StageType>, commands: &[&str]) -> Vec<String> {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.stage_type = stage_type;
    stage.acceptance = commands
        .iter()
        .map(|c| AcceptanceCriterion::Simple((*c).to_string()))
        .collect();
    stage.artifacts = vec!["README.md".to_string()];
    validate_structural_preflight(&[stage], None)
        .into_iter()
        .filter(|w| w.contains("already covers"))
        .collect()
}

#[test]
fn test_subsumed_filtered_run_warns_in_integration_verify() {
    for (full, filtered) in FULL_AND_FILTERED {
        let warnings = subsumed_warnings(Some(StageType::IntegrationVerify), &[full, filtered]);
        assert_eq!(warnings.len(), 1, "{full} + {filtered}: {warnings:?}");
        assert!(warnings[0].contains("criterion #2 is a filtered"));
        assert!(warnings[0].contains("criterion #1 already covers"));
    }
}

#[test]
fn test_subsumed_filtered_run_ignored_outside_integration_verify_and_across_runners() {
    let commands = ["cargo test", "cargo test --lib foo::"];
    assert!(subsumed_warnings(None, &commands).is_empty());
    let mixed = ["cargo test", "bunx vitest run src/a.test.ts"];
    assert!(subsumed_warnings(Some(StageType::IntegrationVerify), &mixed).is_empty());
}

#[test]
fn test_skip_or_build_config_difference_defeats_subsumption() {
    let cases = [
        ("cargo test -- --skip net_fetch", "cargo test net_fetch"),
        ("cargo test --skip net_fetch", "cargo test net_fetch"),
        ("cargo test", "cargo test --features tls x"),
        ("cargo test", "cargo test --features=tls x"),
        ("cargo test", "cargo test -Ftls x"),
        ("cargo test", "cargo test -pfoo x"),
        ("cargo test", "cargo test --release x"),
        ("cargo test --features a", "cargo test --features b x"),
    ];
    for (full, filtered) in cases {
        let warnings = subsumed_warnings(Some(StageType::IntegrationVerify), &[full, filtered]);
        assert!(warnings.is_empty(), "{full} + {filtered}: {warnings:?}");
    }
    let same = ["cargo test --features tls", "cargo test --features=tls x"];
    let warnings = subsumed_warnings(Some(StageType::IntegrationVerify), &same);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let plain = ["cargo test", "cargo test --lib foo::"];
    let warnings = subsumed_warnings(Some(StageType::IntegrationVerify), &plain);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn test_filtered_runs_the_full_suite_does_not_execute_are_not_subsumed() {
    let exempt = [
        "cargo test --doc --workspace --all-features -- --test-threads=1",
        "cargo test --test signal_replay -- --ignored",
        "cargo test --lib foo:: -- --include-ignored",
        "LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --lib tests_capsule_denies::bwrap::",
        "uv run pytest -m slow",
    ];
    for filtered in exempt {
        let full = if filtered.starts_with("uv") {
            "uv run pytest"
        } else {
            "cargo test --all-targets"
        };
        let warnings = subsumed_warnings(Some(StageType::IntegrationVerify), &[full, filtered]);
        assert!(warnings.is_empty(), "{filtered} warned: {warnings:?}");
    }
}

#[test]
fn test_preflight_warns_on_full_suite_run_for_standard_stage() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![AcceptanceCriterion::Simple(
        FULL_SUITE_COMMANDS[0].to_string(),
    )];
    stage.artifacts = vec!["README.md".to_string()];

    let warnings = validate_structural_preflight(&[stage], None);
    assert!(warnings.iter().any(|w| {
        w.contains("Stage 'stage-1'")
            && w.contains("Acceptance criterion #1")
            && w.contains("runs the whole test suite")
    }));
}

/// A long command is shown within 80 characters, the ellipsis included.
#[test]
fn a_long_full_suite_command_is_cut_with_an_ellipsis_in_the_warning() {
    let mut stage = make_stage("stage-1", "Stage One");
    let command = format!("cargo test --manifest-path {}/Cargo.toml", "d".repeat(100));
    stage.acceptance = vec![AcceptanceCriterion::Simple(command.clone())];
    stage.artifacts = vec!["README.md".to_string()];

    let warnings = validate_structural_preflight(&[stage], None);

    let warning = warnings
        .iter()
        .find(|w| w.contains("runs the whole test suite"))
        .expect("the full-suite warning");
    let shown = format!("{}…", &command[..79]);
    assert!(warning.contains(&format!("('{shown}')")), "{warning}");
}

#[test]
fn go_benchmarks_warn_on_standard_stages() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![AcceptanceCriterion::Simple(
        "go test ./... -bench . -benchtime 1s".to_string(),
    )];
    stage.artifacts = vec!["README.md".to_string()];
    let warnings = validate_structural_preflight(&[stage], None);
    assert!(warnings
        .iter()
        .any(|w| w.contains("runs the whole test suite")));
}

#[test]
fn test_preflight_no_warning_for_full_suite_run_on_integration_verify_stage() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.stage_type = Some(StageType::IntegrationVerify);
    stage.acceptance = vec![AcceptanceCriterion::Simple(
        FULL_SUITE_COMMANDS[0].to_string(),
    )];
    stage.artifacts = vec!["README.md".to_string()];

    let warnings = validate_structural_preflight(&[stage], None);
    assert!(warnings
        .iter()
        .all(|w| !w.contains("runs the whole test suite")));
}

#[test]
fn test_preflight_no_warning_for_filtered_run_on_standard_stage() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![AcceptanceCriterion::Simple(
        "cargo test --lib user_config".to_string(),
    )];
    stage.artifacts = vec!["README.md".to_string()];

    let warnings = validate_structural_preflight(&[stage], None);
    assert!(warnings
        .iter()
        .all(|w| !w.contains("runs the whole test suite")));
}

const INTEGRATION_VERIFY: Option<StageType> = Some(StageType::IntegrationVerify);

/// A filtered run that configures the run differently, or builds targets the
/// full run leaves out, covers what the full run does not.
#[test]
fn test_configuration_a_full_run_lacks_defeats_subsumption() {
    let cases = [
        (
            "go test ./...",
            "go test -tags integration ./internal/db/...",
        ),
        ("go test ./...", "go test -race ./pkg"),
        ("go test -tags a ./...", "go test -tags b ./pkg"),
        (
            "uv run pytest",
            "uv run pytest -c other.ini tests/test_a.py",
        ),
        (
            "bunx vitest run",
            "bunx vitest run --config e2e.ts tests/e2e",
        ),
        ("cargo test", "cargo test --benches"),
        ("cargo test", "cargo test --example demo"),
    ];
    for (full, filtered) in cases {
        let warnings = subsumed_warnings(INTEGRATION_VERIFY, &[full, filtered]);
        assert!(warnings.is_empty(), "{full} + {filtered}: {warnings:?}");
    }
}

/// Selection flags and operands filter without configuring: the full run
/// already executes what they select.
#[test]
fn test_selection_flags_and_operands_stay_subsumed() {
    let cases = [
        ("go test ./...", "go test -run TestX ./..."),
        ("uv run pytest", "uv run pytest -k foo"),
        ("go test -race ./...", "go test -race ./pkg"),
        ("go test -tags a ./...", "go test -tags a ./pkg"),
        ("cargo test --all-targets", "cargo test --benches"),
        ("cargo test --all-targets", "cargo test --example demo"),
        ("cargo test --all-targets", "cargo test --all-targets foo::"),
    ];
    for (full, filtered) in cases {
        let warnings = subsumed_warnings(INTEGRATION_VERIFY, &[full, filtered]);
        assert_eq!(warnings.len(), 1, "{full} + {filtered}: {warnings:?}");
    }
}

#[test]
fn test_attached_package_scoping_is_not_a_full_suite_run() {
    for command in ["cargo test -pfoo", "cargo test -p foo", "cargo test -p=foo"] {
        assert!(!is_full_suite_run(command), "{command} scopes a package");
    }
}

const THREE_SUITES: [&str; 3] = ["cargo test", "pytest", "go test ./..."];
const THREE_SCOPED: [&str; 3] = [
    "cargo test --lib x::",
    "pytest tests/test_x.py",
    "go test ./pkg/x",
];

fn exclusive_criterion(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Extended(TruthCheck {
        command: command.to_string(),
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
        exclusive: true,
    })
}

fn with_dimensions(mut stage: StageDefinition) -> StageDefinition {
    stage.code_review = Some(CodeReviewConfig {
        dimensions: vec!["correctness".to_string()],
        require_all: true,
    });
    stage
}

fn unit_u1(check: &str) -> UnitSpec {
    let mut unit = fixture_unit("u1");
    unit.id = "u1".to_string();
    unit.check = vec![AcceptanceCriterion::Simple(check.to_string())];
    unit
}

#[test]
fn the_sole_stage_with_dimensions_draws_no_whole_suite_warning() {
    for command in THREE_SUITES {
        let mut stage = with_dimensions(make_stage("stage-1", "Stage One"));
        stage.acceptance = vec![exclusive_criterion(command)];
        let warnings = validate_structural_preflight(&[stage], None);
        assert!(
            warnings
                .iter()
                .all(|w| !w.contains("runs the whole test suite")),
            "{command}: {warnings:?}"
        );
    }
}

#[test]
fn a_sole_stage_without_dimensions_keeps_the_warning() {
    for command in THREE_SUITES {
        let mut stage = make_stage("stage-1", "Stage One");
        stage.acceptance = vec![exclusive_criterion(command)];
        let warnings = validate_structural_preflight(&[stage], None);
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("runs the whole test suite")),
            "{command}: {warnings:?}"
        );
    }
}

#[test]
fn a_unit_check_that_is_a_whole_suite_command_warns_in_a_standard_stage() {
    for command in THREE_SUITES {
        let mut first = with_dimensions(make_stage("stage-a", "Stage A"));
        first.units = vec![unit_u1(command)];
        let second = with_dimensions(make_stage("stage-b", "Stage B"));
        let warnings = validate_structural_preflight(&[first, second], None);
        assert!(
            warnings.iter().any(|w| {
                w.contains("Stage 'stage-a'")
                    && w.contains("Unit 'u1' check #1 runs the whole test suite")
                    && w.contains("the integration-verify stage")
            }),
            "{command}: {warnings:?}"
        );
    }
}

#[test]
fn a_unit_check_in_the_sole_stage_warns_too() {
    for command in ["pytest", "cargo test", "go test ./..."] {
        let mut stage = with_dimensions(make_stage("sole", "Sole Stage"));
        stage.units = vec![unit_u1(command)];
        let warnings = validate_structural_preflight(&[stage], None);
        assert!(
            warnings.iter().any(|w| {
                w.contains("Stage 'sole'")
                    && w.contains("Unit 'u1' check #1 runs the whole test suite")
                    && w.contains("this stage's gate")
            }),
            "{command}: {warnings:?}"
        );
    }
}

#[test]
fn the_sole_stage_suite_must_be_exclusive() {
    for (suite, scoped) in THREE_SUITES.into_iter().zip(THREE_SCOPED) {
        let mut bare = with_dimensions(make_stage("sole", "Sole Stage"));
        bare.acceptance = vec![AcceptanceCriterion::Simple(suite.to_string())];
        let bare_warnings: Vec<_> = validate_structural_preflight(&[bare], None)
            .into_iter()
            .filter(|w| w.contains("mark it exclusive: true"))
            .collect();
        assert_eq!(bare_warnings.len(), 1, "{suite}: {bare_warnings:?}");

        let mut marked = with_dimensions(make_stage("sole", "Sole Stage"));
        marked.acceptance = vec![exclusive_criterion(suite)];
        let marked_warnings = validate_structural_preflight(&[marked], None);
        assert!(
            marked_warnings
                .iter()
                .all(|w| !w.contains("mark it exclusive: true")),
            "{suite}: {marked_warnings:?}"
        );

        let mut filtered = with_dimensions(make_stage("sole", "Sole Stage"));
        filtered.acceptance = vec![AcceptanceCriterion::Simple(scoped.to_string())];
        let filtered_warnings = validate_structural_preflight(&[filtered], None);
        assert!(
            filtered_warnings
                .iter()
                .all(|w| !w.contains("mark it exclusive: true")),
            "{scoped}: {filtered_warnings:?}"
        );
    }
}

#[test]
fn a_unit_check_draws_the_command_lints() {
    let mut prefix_unit = make_stage("web-stage", "Web Stage");
    prefix_unit.working_dir = "web".to_string();
    prefix_unit.units = vec![unit_u1("bunx vitest run web/src/a.test.ts")];
    let prefix_warnings = validate_structural_preflight(&[prefix_unit], None);
    assert!(
        prefix_warnings
            .iter()
            .any(|w| w.contains("Unit 'u1' check #1 may have redundant working_dir prefix 'web'")),
        "{prefix_warnings:?}"
    );

    let mut docker_unit = make_stage("ops-stage", "Ops Stage");
    docker_unit.units = vec![unit_u1("docker ps")];
    let docker_warnings = validate_structural_preflight(&[docker_unit], None);
    assert!(
        docker_warnings
            .iter()
            .any(|w| w.contains("Unit 'u1' check #1 invokes 'docker'")),
        "{docker_warnings:?}"
    );

    let mut acc_stage = make_stage("acc-stage", "Acc Stage");
    acc_stage.working_dir = "web".to_string();
    acc_stage.acceptance = vec![
        AcceptanceCriterion::Simple("bunx vitest run web/src/a.test.ts".to_string()),
        AcceptanceCriterion::Simple("docker ps".to_string()),
    ];
    let acc_warnings = validate_structural_preflight(&[acc_stage], None);
    assert!(
        acc_warnings.iter().any(|w| {
            w.contains("Acceptance criterion #1 may have redundant working_dir prefix 'web'")
        }),
        "{acc_warnings:?}"
    );
    assert!(
        acc_warnings
            .iter()
            .any(|w| w.contains("Acceptance criterion #2 invokes 'docker'")),
        "{acc_warnings:?}"
    );
}

#[test]
fn a_unit_check_draws_the_command_hazard_warnings() {
    let mut stage = make_stage("web-stage", "Web Stage");
    stage.units = vec![unit_u1("bunx vitest run src/a.test.ts -t sorts")];
    let warnings = validate_structural_preflight(&[stage], None);
    assert!(
        warnings.iter().any(|w| w.contains(
            "Stage 'web-stage': Unit 'u1' check #1 `bunx vitest run src/a.test.ts -t sorts` \
             filters vitest with -t"
        )),
        "{warnings:?}"
    );
}

#[test]
fn every_suite_the_sole_stage_lint_accepts_warns_without_exclusive() {
    let repo = tempfile::tempdir().expect("temp repo");
    std::fs::create_dir(repo.path().join("web")).expect("create web");
    std::fs::write(
        repo.path().join("web/package.json"),
        r#"{"scripts":{"test":"vitest run"}}"#,
    )
    .expect("write package.json");
    for (working_dir, command) in [
        ("web", "bun run test"),
        (".", "cargo test -p x"),
        (".", "true && cargo test"),
    ] {
        let mut stage = with_dimensions(make_stage("stage-1", "Stage One"));
        stage.working_dir = working_dir.to_string();
        stage.acceptance = vec![AcceptanceCriterion::Simple(command.to_string())];
        let warnings = validate_structural_preflight(&[stage], Some(repo.path()));
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("mark it exclusive: true")),
            "{command}: {warnings:?}"
        );
    }
}

#[test]
fn a_unit_check_in_integration_verify_draws_no_unit_warning() {
    for command in THREE_SUITES {
        let mut stage = make_stage("integration-verify", "Integration Verify");
        stage.stage_type = Some(StageType::IntegrationVerify);
        stage.units = vec![unit_u1(command)];
        let warnings = validate_structural_preflight(&[stage], None);
        assert!(
            warnings.iter().all(|w| !w.contains("Unit 'u1'")),
            "{command}: {warnings:?}"
        );
    }
}

#[test]
fn the_whole_suite_warning_names_scoped_commands_of_three_ecosystems() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![AcceptanceCriterion::Simple("pytest".to_string())];
    let warnings = validate_structural_preflight(&[stage], None);
    let warning = warnings
        .iter()
        .find(|w| w.contains("runs the whole test suite"))
        .expect("the full-suite warning");
    for scoped in [
        "cargo test --lib store::load",
        "pytest tests/store/test_load.py",
        "go test ./store/...",
    ] {
        assert!(warning.contains(scoped), "{warning}");
    }
    assert!(!warning.contains("integration-verify stage"), "{warning}");
}

#[test]
fn the_only_standard_stage_is_not_told_to_leave_its_unit_suite_elsewhere() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.units = vec![unit_u1("go test ./...")];
    let warnings = validate_structural_preflight(&[stage], None);
    let warning = warnings
        .iter()
        .find(|w| w.contains("Unit 'u1' check #1"))
        .expect("the unit warning");
    assert!(!warning.contains("integration-verify stage"), "{warning}");
}

#[test]
fn a_unit_check_is_read_in_the_stage_working_dir() {
    let repo = tempfile::tempdir().expect("temp repo");
    std::fs::create_dir(repo.path().join("web")).expect("create web");
    std::fs::write(
        repo.path().join("web/package.json"),
        r#"{"scripts":{"test":"vitest run"}}"#,
    )
    .expect("write package.json");
    let mut stage = make_stage("stage-1", "Stage One");
    stage.working_dir = "web".to_string();
    stage.units = vec![unit_u1("bun run test")];
    let warnings = validate_structural_preflight(&[stage], Some(repo.path()));
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("Unit 'u1' check #1 runs the whole test suite")),
        "{warnings:?}"
    );
}
