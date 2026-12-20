use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{print_launch, AGY_ENV};
use crate::agy::home::{RunHome, TOKEN_FILE};
use crate::agy::print::PrintRequest;
use crate::process::sandbox_probe::require_directory_owners;
use crate::test_private_dirs::private_tempdir;

/// A run home under `root/agy`, cut from a login home holding fake token text.
fn run_home(root: &Path) -> RunHome {
    let cli = root.join("agy/home/.gemini/antigravity-cli");
    crate::test_private_dirs::create_dirs(&cli).expect("a login cli directory");
    std::fs::write(cli.join(TOKEN_FILE), "fake-token").expect("a fake token");
    let id = crate::native_worker::ids::mint_invocation_id().expect("an invocation id");
    RunHome::create(&root.join("agy/home"), &id, None).expect("a run home")
}

fn request(model: &str, effort: &str, extra_env: Vec<(String, String)>) -> PrintRequest {
    PrintRequest {
        prompt: "hello".to_string(),
        model: model.to_string(),
        effort: effort.to_string(),
        cwd: PathBuf::from("/"),
        writable: false,
        extra_env,
        timeout: Duration::from_secs(5),
    }
}

fn refusal(run: &RunHome, request: &PrintRequest) -> String {
    let error = print_launch(PathBuf::from("/usr/bin/agy"), run, request)
        .expect_err("the launch is refused");
    format!("{error:#}")
}

#[test]
fn a_request_may_not_override_the_token_storage() {
    require_directory_owners!("a_request_may_not_override_the_token_storage");
    let dir = private_tempdir();
    let run = run_home(&dir.path().canonicalize().expect("a canonical dir"));
    for (name, _) in AGY_ENV {
        let env = vec![(name.to_string(), "0".to_string())];
        let text = refusal(&run, &request("gemini-helium", "low", env));
        assert!(text.contains(name), "the refusal names {name}: {text}");
    }
    let allowed = vec![("CARGO_TARGET_DIR".to_string(), "/tmp/t".to_string())];
    let launch = print_launch(
        PathBuf::from("/usr/bin/agy"),
        &run,
        &request("gemini-helium", "low", allowed.clone()),
    )
    .expect("another variable is passed on");
    let fixed: Vec<(String, String)> = AGY_ENV
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    assert_eq!(launch.extra_env, [fixed, allowed].concat(), "AGY_ENV first");
}

#[test]
fn unknown_model_or_effort_is_refused() {
    require_directory_owners!("unknown_model_or_effort_is_refused");
    let dir = private_tempdir();
    let run = run_home(&dir.path().canonicalize().expect("a canonical dir"));
    for (model, effort) in [
        ("gemini-4", "high"),
        ("gemini-4-carbon", "xhigh"),
        ("gemini-helium", "max"),
    ] {
        let text = refusal(&run, &request(model, effort, Vec::new()));
        assert!(
            text.contains(&format!("unknown agy model or effort: {model} {effort}")),
            "{model} {effort}: {text}"
        );
    }
}

#[test]
fn a_request_may_not_set_a_boundary_variable_or_a_malformed_name() {
    require_directory_owners!("a_request_may_not_set_a_boundary_variable_or_a_malformed_name");
    let dir = private_tempdir();
    let run = run_home(&dir.path().canonicalize().expect("a canonical dir"));
    let owned = [
        "HOME",
        "PATH",
        "TMPDIR",
        "CARGO_HOME",
        "LOOM_NATIVE_BOUNDARY",
        "HTTPS_PROXY",
        "no_proxy",
    ];
    for name in owned {
        let env = vec![(name.to_string(), "/x".to_string())];
        let text = refusal(&run, &request("gemini-helium", "low", env));
        assert!(text.contains("may not set"), "{name}: {text}");
    }
    let malformed = [("", "v"), ("A=B", "v"), ("A\0B", "v"), ("OK_NAME", "a\0b")];
    for (name, value) in malformed {
        let env = vec![(name.to_string(), value.to_string())];
        let text = refusal(&run, &request("gemini-helium", "low", env));
        assert!(
            text.contains("not a valid environment entry"),
            "{name:?}: {text}"
        );
    }
}
