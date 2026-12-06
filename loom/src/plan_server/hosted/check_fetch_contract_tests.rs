//! Contract `hosted-check-reports-unknown-fetch-mode`: the hosted check reads every web fetch
//! mode, `only` included, and reports an unknown one instead of falling back to `ask`.

use std::fs;
use std::path::Path;

use clap::Parser;
use tempfile::tempdir;

use super::check::check;
use super::config::HostedConfig;
use crate::cli::PlanServeArgs;
use crate::plan_session::web_fetch::FetchMode;
use crate::test_git::TestRepo;
use crate::user_config::redirect_user_config;

#[derive(Parser)]
struct Serve {
    #[command(flatten)]
    args: PlanServeArgs,
}

/// The hosted check of `repository` with `plan.web_fetch_mode = <mode>` in its project file.
fn check_with_mode(repository: &Path, mode: &str) -> Result<HostedConfig, Vec<String>> {
    let project = repository.join(".loom/work");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("config.toml"),
        format!("[planning]\nweb_fetch_mode = \"{mode}\"\nweb_fetch_hosts = \"docs.rs\"\n"),
    )
    .unwrap();
    let flags = [
        "loom-plan",
        "--hosted",
        "--public-url",
        "https://planner.example.com",
    ];
    check(&Serve::try_parse_from(flags).unwrap().args, repository)
}

#[test]
fn hosted_check_reads_only_and_reports_an_unknown_fetch_mode() {
    let repo = TestRepo::new();
    let user = tempdir().unwrap();
    let file = user.path().join("config.toml");
    let _redirect = redirect_user_config(file.clone());
    fs::write(&file, "[plan]\n").unwrap();

    let config = check_with_mode(repo.path(), "only").expect("only is a fetch mode");
    assert_eq!(config.web_fetch.mode, FetchMode::Only);
    assert_eq!(config.web_fetch.domains, ["docs.rs"]);

    let problems = check_with_mode(repo.path(), "sometimes").unwrap_err();
    assert!(
        problems
            .iter()
            .any(|line| line.contains("plan.web_fetch_mode") && line.contains("sometimes")),
        "{problems:?}"
    );
}
