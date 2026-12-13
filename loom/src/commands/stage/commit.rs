//! Relay or apply a staged stage commit.

use std::fs::File;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use tempfile::NamedTempFile;

use crate::git::revision::{require_head_commit, toplevel};
use crate::git::runner::run_git_checked;
use crate::git::stage_commit::{
    commit_staged, validate_commit_message, CommitRequest, CommitScope,
};
use crate::git::user_git::{with_user_git, CommitCaller};
use crate::git::worktree::WorktreeGit;
use crate::process::run_bounded_output;
use crate::relay::emit::{mode, EnvSnapshot, RelayContext, RelayMode, RelaySink, StdSink};
use crate::relay::{CommitPayload, RequestKind};

mod operator_proof;

/// Submit a staged commit for a stage session.
pub fn execute(stage_id: String, message: String) -> Result<()> {
    let env = EnvSnapshot::from_process_env();
    let relay_mode = mode(&env);
    let cwd = std::env::current_dir().context("Failed to get current directory")?;
    let mut sink = StdSink::default();
    commit_with(
        &stage_id,
        &message,
        env.stage_id.as_deref(),
        relay_mode,
        &cwd,
        &mut sink,
    )
}

fn commit_with(
    stage_id: &str,
    message: &str,
    session_stage: Option<&str>,
    relay_mode: RelayMode,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    validate_message(message)?;
    if let Some(session_stage) = session_stage {
        if session_stage != stage_id {
            bail!("stage commit is only allowed for session stage '{session_stage}'");
        }
    }

    let relay = admit(stage_id, relay_mode, cwd)?;
    crate::native_worker::gate::ensure_no_native_workers(
        &crate::fs::state_dir::resolve_state_dir(cwd),
        stage_id,
    )?;
    match relay {
        Some(context) => relay_commit(stage_id, message, &context, cwd, sink),
        None => commit_in_process(stage_id, message, cwd, sink),
    }
}

/// The relay context a commit goes through, or `None` for the operator's
/// in-process commit. A session without scratch is refused, and the
/// in-process path needs the operator's credential, before any hook runs.
fn admit(stage_id: &str, relay_mode: RelayMode, cwd: &Path) -> Result<Option<RelayContext>> {
    match relay_mode {
        RelayMode::Relay(context) => Ok(Some(context)),
        RelayMode::NoScratch => bail!(
            "This session cannot relay a commit (no LOOM_SCRATCH_DIR), and a session never \
             commits in-process. Run loom stage commit {stage_id} from a shell that keeps the \
             session's environment, or from the operator shell; loom stage retry {stage_id} \
             starts a session that can. Nothing was committed."
        ),
        RelayMode::Operator => {
            operator_proof::require_operator_token(cwd)?;
            Ok(None)
        }
    }
}

fn relay_commit(
    stage_id: &str,
    message: &str,
    context: &RelayContext,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    context.check(RequestKind::Commit, Some(stage_id), cwd, uid)?;
    let message = run_hooks(CommitCaller::Session, cwd, message)?;
    let (expected_head, expected_tree) = staged_state(cwd)?;
    let payload = CommitPayload {
        message,
        expected_head,
        expected_tree,
    };
    let line = context.emit(
        RequestKind::Commit,
        serde_json::to_value(&payload)?,
        "stage commit",
        false,
        sink,
    )?;
    writeln!(
        sink.stderr(),
        "Wait for it in your NEXT Bash call: loom request status {} --wait 90",
        line.id
    )
    .context("failed to write stage commit confirmation")?;
    sink.stderr()
        .flush()
        .context("failed to flush stage commit confirmation")
}

fn commit_in_process(
    stage_id: &str,
    message: &str,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    let message = run_hooks(CommitCaller::Operator, cwd, message)?;
    let (expected_head, expected_tree) = staged_state(cwd)?;
    let top = toplevel(cwd)?;
    let request = CommitRequest {
        message,
        expected_head,
        expected_tree,
    };
    let commit = commit_staged(
        &top,
        &CommitScope::StageBranch {
            stage_id: stage_id.to_string(),
        },
        &request,
    )
    .map_err(|refusal| anyhow::anyhow!("{refusal}"))?;
    writeln!(sink.stdout(), "committed {commit}").context("failed to write commit result")?;
    sink.stdout()
        .flush()
        .context("failed to flush commit result")
}

fn validate_message(message: &str) -> Result<()> {
    validate_commit_message(message).map_err(anyhow::Error::msg)
}

/// The pre-commit and commit-msg hooks through `with_user_git`: not runner calls, which disable
/// hooks, and running them is the point here.
fn run_hooks(caller: CommitCaller, cwd: &Path, message: &str) -> Result<String> {
    let pre_commit = ["hook", "run", "--ignore-missing", "pre-commit"];
    with_user_git(caller, cwd, &pre_commit, |mut git| {
        run_checked(&mut git, "pre-commit")
    })?;

    let mut message_file = NamedTempFile::new().context("failed to create commit message file")?;
    message_file
        .write_all(message.as_bytes())
        .context("failed to write commit message file")?;
    message_file
        .flush()
        .context("failed to flush commit message file")?;
    let path = message_file.path();
    let commit_msg = ["hook", "run", "--ignore-missing", "commit-msg", "--"];
    with_user_git(caller, cwd, &commit_msg, |mut git| {
        run_checked(git.arg(path), "commit-msg")
    })?;

    let output = with_user_git(caller, cwd, &["stripspace"], |mut git| {
        let file = File::open(path).context("failed to open commit message file")?;
        run_checked(git.stdin(Stdio::from(file)), "stripspace")
    })?;
    let message =
        String::from_utf8(output.stdout).context("stripspace emitted a non-UTF-8 message")?;
    validate_message(&message)?;
    Ok(message)
}

fn staged_state(cwd: &Path) -> Result<(String, String)> {
    let head = require_head_commit(&WorktreeGit::discovered(cwd))?;
    let tree = run_git_checked(&["write-tree"], cwd)?;
    Ok((head, tree))
}

fn run_checked(command: &mut Command, label: &str) -> Result<Output> {
    let output = run_bounded_output(command, Duration::from_secs(600), label)?;
    if !output.status.success() {
        let failure = format!(
            "{label} failed:\nstderr:\n{}\nstdout:\n{}",
            last_lines(&output.stderr),
            last_lines(&output.stdout)
        );
        if matches!(label, "pre-commit" | "commit-msg") {
            bail!("{failure}\n\n{}", hook_refusal_route(label));
        }
        bail!("{failure}");
    }
    Ok(output)
}

/// What a session does after the repository's own hook refused its commit.
fn hook_refusal_route(label: &str) -> String {
    format!(
        "The repository's {label} hook refused this commit. Fix what it names and run the \
         commit again: the hook outranks a plan instruction, and lowering or removing a \
         ratchet-file entry is always allowed. A refused commit does not stop a dispute or \
         `loom stage block`."
    )
}

fn last_lines(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<_> = text.lines().rev().take(20).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hook_refusal_tests {
    use super::*;

    #[test]
    fn hook_refusal_route_names_the_hook_and_the_exits() {
        for label in ["pre-commit", "commit-msg", "stripspace"] {
            let mut command = Command::new("sh");
            command.args(["-c", "echo diagnostic >&2; echo detail; exit 1"]);
            // A concurrent test can delete the process's working directory, and sh then
            // prints a getcwd warning into the stderr under test.
            command.current_dir(std::env::temp_dir());
            let error = run_checked(&mut command, label).unwrap_err().to_string();
            let diagnostics = format!("{label} failed:\nstderr:\ndiagnostic\nstdout:\ndetail");
            if label == "stripspace" {
                assert_eq!(error, diagnostics);
            } else {
                let route = error.strip_prefix(&format!("{diagnostics}\n\n")).unwrap();
                assert!(route.starts_with(&format!(
                    "The repository's {label} hook refused this commit. Fix what it names and run the commit again:"
                )));
                assert!(route.contains("the hook outranks a plan instruction"));
                assert!(
                    route.contains("lowering or removing a ratchet-file entry is always allowed")
                );
                assert!(route
                    .contains("A refused commit does not stop a dispute or `loom stage block`."));
            }
        }
    }
}

#[cfg(test)]
mod native_gate_tests {
    use super::tests::{init_repo, install_hook, write_token};
    use super::*;

    /// The refusal of `mode` in a repository with an active native worker and
    /// a pre-commit hook, after asserting the hook did not run.
    fn refusal(cwd: &Path, mode: RelayMode) -> String {
        let error = commit_with(
            "s1",
            "test: change",
            None,
            mode,
            cwd,
            &mut StdSink::default(),
        )
        .unwrap_err();
        assert!(!cwd.join("hook-ran").exists(), "a hook ran: {error:#}");
        format!("{error:#}")
    }

    fn repo_with_worker() -> tempfile::TempDir {
        let temp = tempfile::TempDir::new().unwrap();
        init_repo(temp.path());
        install_hook(temp.path(), "pre-commit", "#!/bin/sh\ntouch hook-ran\n");
        let work = crate::fs::state_dir::resolve_state_dir(temp.path());
        crate::native_worker::gate::tests::seed_active_worker(&work, "s1", "unit");
        temp
    }

    #[test]
    fn cli_commit_refuses_before_hooks_in_both_modes() {
        let temp = repo_with_worker();
        for (mode, text) in [
            (RelayMode::Operator, "user.token"),
            (RelayMode::NoScratch, "LOOM_SCRATCH_DIR"),
        ] {
            let error = refusal(temp.path(), mode);
            assert!(error.contains(text), "{error}");
            assert!(!error.contains("native Codex workers"), "{error}");
        }
    }

    #[test]
    fn operator_commit_with_a_token_still_meets_the_native_worker_gate() {
        let temp = repo_with_worker();
        write_token(temp.path());
        let error = refusal(temp.path(), RelayMode::Operator);
        assert!(error.contains("running native Codex workers"), "{error}");
    }
}
