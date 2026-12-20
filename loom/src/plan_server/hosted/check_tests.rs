//! Hosted startup checks using isolated configuration and runtime directories.

use std::{fs, path::Path};

use clap::Parser;
use tempfile::tempdir;

use super::check::check;
use super::config::HostedConfig;
use super::run::{acquire_ownership, runtime_paths};
use crate::cli::PlanServeArgs;
use crate::plan_server::tests::support::skip;
use crate::plan_server::{launch, lock, prereq::ReadOnly, AlreadyRunning};
use crate::planning::runtime::{create_runtime_dir, server_runtime_paths};
use crate::test_git::TestRepo;
use crate::user_config::redirect_user_config;

#[derive(Parser)]
struct Serve {
    #[command(flatten)]
    args: PlanServeArgs,
}

fn args(extra: &[&str]) -> PlanServeArgs {
    Serve::try_parse_from(
        ["loom-plan", "--hosted"]
            .into_iter()
            .chain(extra.iter().copied()),
    )
    .unwrap()
    .args
}

fn assert_problem(problems: &[String], name: &str) {
    assert!(
        problems.iter().any(|line| line.starts_with(name)),
        "{name} missing from {problems:?}"
    );
}

fn write_invalid_project_plan(repository: &Path) {
    let project = repository.join(".loom/work");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("config.toml"),
        r#"
[planning]
trusted_proxies = "10.0.0.0/33, proxy.example.com"
summaries_auto = "yes"
unknown = 1
repository = "/ignored"
"#,
    )
    .unwrap();
}

#[test]
fn test_check_reports_type_and_semantic_errors_across_tiers() {
    let repo = TestRepo::new();
    let user = tempdir().unwrap();
    let file = user.path().join("config.toml");
    let _redirect = redirect_user_config(file.clone());
    fs::write(
        &file,
        r#"
[plan]
provider = "authelia"
host = "host.example.com"
port = 65536
public_url = ""
key_source = "file:missing-keys"
web_fetch_hosts = "localhost"
superowners = false
[user]
ignored = true
"#,
    )
    .unwrap();
    write_invalid_project_plan(repo.path());
    let problems = check(
        &args(&["--public-url", "ftp://planner.example.com"]),
        repo.path(),
    )
    .unwrap_err();
    for name in [
        "plan.host:",
        "plan.port:",
        "--public-url:",
        "plan.key_source:",
        "plan.sign_out_url:",
        "plan.trusted_proxies:",
        "plan.web_fetch_hosts:",
        "plan.superowners:",
        "plan.summaries_auto:",
        "plan.unknown:",
        "plan.repository: read from the user file only",
    ] {
        assert_problem(&problems, name);
    }
    assert_eq!(problems.len(), 12, "{problems:?}");
}

#[test]
fn test_check_uses_defaults_when_string_settings_are_empty() {
    let repo = TestRepo::new();
    let user = tempdir().unwrap();
    let file = user.path().join("config.toml");
    let _redirect = redirect_user_config(file.clone());
    fs::write(file, "[plan]\npublic_url = \"\"\n").unwrap();
    let config = check(
        &args(&["--public-url", "https://planner.example.com"]),
        repo.path(),
    )
    .unwrap();
    assert_eq!(
        config.public_url.unwrap().as_str(),
        "https://planner.example.com/"
    );
    assert_eq!(config.listen.to_string(), "0.0.0.0:7272");
    assert!(!config.port_fixed);
    assert!(config.summaries_auto);
}

#[test]
#[serial_test::serial]
fn test_check_refuses_assertion_without_keys_and_entra_without_a_proxy() {
    let repo = TestRepo::new();
    let user = tempdir().unwrap();
    let _redirect = redirect_user_config(user.path().join("config.toml"));
    let problems = check(&args(&["--provider", "pomerium"]), repo.path()).unwrap_err();
    assert_problem(&problems, "plan.key_source:");
    let problems = check(&args(&["--provider", "entra-app-proxy"]), repo.path()).unwrap_err();
    assert_problem(&problems, "plan.trusted_proxies:");
}

#[test]
fn test_check_refuses_repository_inside_runtime_tree() {
    let runtime = tempdir().unwrap();
    let checkout = runtime.path().join("plan/checkout");
    fs::create_dir_all(&checkout).unwrap();
    TestRepo::builder().init_in(&checkout);
    let user = tempdir().unwrap();
    let file = user.path().join("config.toml");
    let _redirect = redirect_user_config(file.clone());
    fs::write(
        file,
        format!(
            "[plan]\nruntime_dir = {:?}\n",
            runtime.path().to_str().unwrap()
        ),
    )
    .unwrap();
    let problems = check(&args(&[]), &checkout).unwrap_err();
    assert!(
        problems
            .iter()
            .any(|line| { line.contains("plan.repository is inside the planning runtime") }),
        "{problems:?}"
    );
}

#[test]
fn test_check_reports_runtime_directory_that_is_a_file() {
    let repo = TestRepo::new();
    let user = tempdir().unwrap();
    let file = user.path().join("config.toml");
    let _redirect = redirect_user_config(file.clone());
    let volume = user.path().join("volume");
    fs::write(&volume, "").unwrap();
    fs::write(
        file,
        format!("[plan]\nruntime_dir = {:?}\n", volume.to_str().unwrap()),
    )
    .unwrap();
    let problems = check(&args(&[]), repo.path()).unwrap_err();
    assert_problem(&problems, "plan.runtime_dir:");
}

// `acquire_ownership` also locks the solo runtime under the ambient LOOM_HOME, which
// `#[serial]` tests repoint; run only while none of them is running.
#[test]
#[serial_test::parallel]
fn test_start_hosted_places_records_in_the_custom_runtime() {
    if skip("test_start_hosted_places_records_in_the_custom_runtime") {
        return;
    }
    let repo = TestRepo::new();
    let volume = tempdir().unwrap();
    let mut config = HostedConfig::for_tests(repo.path().to_path_buf());
    config.runtime_dir = Some(volume.path().to_path_buf());
    let runtime = runtime_paths(&config).unwrap();
    let dir = runtime.dir.clone();
    create_runtime_dir(&runtime).unwrap();
    let ownership = acquire_ownership(repo.path(), &runtime).unwrap();
    let server = launch::start_hosted(
        config.into(),
        runtime,
        ownership,
        Box::new(|| ReadOnly::from_problems(Vec::new())),
    )
    .unwrap();

    let records_exist =
        dir.starts_with(volume.path().join("plan")) && dir.join("records.sqlite").is_file();
    server.stop().unwrap();
    assert!(records_exist);
}

#[test]
#[serial_test::serial]
fn test_acquire_ownership_custom_runtime_excludes_solo_and_another_hosted_runtime() {
    let repo = tempdir().unwrap();
    let volume = tempdir().unwrap();
    let other_volume = tempdir().unwrap();
    let first = paths_in(volume.path(), repo.path());
    let other = paths_in(other_volume.path(), repo.path());
    let solo = server_runtime_paths(repo.path()).unwrap().0;
    let ownership = acquire_ownership(repo.path(), &first).unwrap();
    let url = "https://planner.example.com/";
    ownership.publish(url, None).unwrap();

    for path in [&first.lock, &solo.lock] {
        let lock::Acquired::Running(record) = lock::acquire(path).unwrap() else {
            panic!("expected {path:?} to be held");
        };
        assert_eq!(record.url.as_deref(), Some(url));
        assert_eq!(record.token, None);
    }
    assert!(
        matches!(acquire_ownership(repo.path(), &other), Err(error) if error.is::<AlreadyRunning>())
    );
    drop(ownership);
    assert!(acquire_ownership(repo.path(), &other).is_ok());
}

fn paths_in(volume: &Path, root: &Path) -> crate::planning::runtime::RuntimePaths {
    let paths = crate::planning::runtime::runtime_paths_under(volume, root).unwrap();
    create_runtime_dir(&paths).unwrap();
    paths
}
