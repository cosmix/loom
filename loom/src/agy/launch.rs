//! The boundary launch descriptions of agy: the ACP worker, the one-shot
//! print run and the quota read. Every launch runs the agy executable alone
//! in its private run home, with file token storage forced and the
//! self-updater off, and keeps the agent configuration directories of the
//! worktree read-only.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::home::RunHome;
use super::print::PrintRequest;
use crate::native_worker::boundary::quiescence_scan::BOUNDARY_MARKER_VAR;
use crate::native_worker::boundary::{HomeKind, PackageKind, ProviderLaunch};

/// The environment every agy launch carries.
pub const AGY_ENV: [(&str, &str); 2] = [
    ("AGY_CLI_FORCE_FILE_TOKEN_STORAGE", "1"),
    ("AGY_CLI_DISABLE_AUTO_UPDATE", "1"),
];

/// Worktree entries that stay read-only inside an agy boundary.
pub const AGY_PROTECTED: [&str; 4] = [".claude", ".codex", ".agents", ".gemini"];

/// `agy acp` for a worker, on a writable worktree.
pub fn worker_launch(program: PathBuf, run: &RunHome) -> ProviderLaunch {
    let args = ["acp", "--dangerously-skip-permissions"].map(OsString::from);
    launch(program, run, args.into(), &[], true)
}

/// One-shot `agy -p` with the prompt on stdin (never in argv), on the model
/// id of `request.model` and `request.effort`. Refuses an unknown model or
/// effort and a request variable `refuse_variable` refuses.
pub fn print_launch(
    program: PathBuf,
    run: &RunHome,
    request: &PrintRequest,
) -> Result<ProviderLaunch> {
    let Some(model) = super::agy_model_id(&request.model, &request.effort) else {
        bail!(
            "unknown agy model or effort: {} {}",
            request.model,
            request.effort
        );
    };
    for (name, value) in &request.extra_env {
        refuse_variable(name, value)?;
    }
    let args = [
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--model",
        model.as_str(),
        "--dangerously-skip-permissions",
        "-p",
        "",
    ]
    .map(OsString::from);
    Ok(launch(
        program,
        run,
        args.into(),
        &request.extra_env,
        request.writable,
    ))
}

/// Variables the boundary environment sets itself
/// (`native_worker::boundary::environment`), beside the marker, the temp and
/// Git variables of `fixed_tool_env` and the bridge's proxy variables.
const BOUNDARY_ENV: [&str; 9] = [
    "HOME",
    "PATH",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "CODEX_HOME",
    "LOOM_BIN",
    "LANG",
    "TERM",
    "LOOM_CODEX_FORWARD",
];

/// Refuses a request variable that is not a valid name or value, or that
/// names a variable loom sets for every agy launch: the launch's variables
/// are appended last, so one would override [`AGY_ENV`], the run home, the
/// temp directory, the boundary marker or the proxy.
fn refuse_variable(name: &str, value: &str) -> Result<()> {
    if name.is_empty() || name.contains(['=', '\0']) || value.contains('\0') {
        bail!("an agy request variable {name:?} is not a valid environment entry");
    }
    let tool = crate::os_confine::env::fixed_tool_env(Path::new("/"));
    let proxy = crate::native_worker::bridge::proxy_environment(0);
    let mut owned = AGY_ENV
        .iter()
        .map(|(fixed, _)| *fixed)
        .chain(BOUNDARY_ENV)
        .chain([BOUNDARY_MARKER_VAR])
        .chain(tool.iter().map(|(fixed, _)| *fixed))
        .chain(proxy.iter().map(|(fixed, _)| *fixed));
    if owned.any(|fixed| fixed == name) {
        bail!("an agy request may not set {name}: loom sets it for every agy launch");
    }
    Ok(())
}

/// `agy usage --json`, on a read-only worktree.
pub fn usage_launch(program: PathBuf, run: &RunHome) -> ProviderLaunch {
    let args = ["usage", "--json"].map(OsString::from);
    launch(program, run, args.into(), &[], false)
}

/// The one builder of an agy launch, so the shared fields cannot drift.
fn launch(
    program: PathBuf,
    run: &RunHome,
    args: Vec<OsString>,
    extra_env: &[(String, String)],
    worktree_writable: bool,
) -> ProviderLaunch {
    let fixed = AGY_ENV.map(|(name, value)| (name.to_string(), value.to_string()));
    ProviderLaunch {
        program,
        args,
        package: PackageKind::Executable,
        home: HomeKind::Agy {
            run_dir: run.root().to_path_buf(),
        },
        extra_env: fixed.into_iter().chain(extra_env.iter().cloned()).collect(),
        protected: AGY_PROTECTED.map(String::from).into(),
        worktree_writable,
    }
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
