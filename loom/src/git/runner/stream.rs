//! Checked Git output consumed incrementally, with the shared child lifecycle.
use super::{git_command, git_label, git_timeout, global_args};
use anyhow::{bail, Context, Result};
use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Instant;

/// Consume stdout without retaining the whole command output. The consumer must
/// drain its reader to EOF. Errors and timeouts always retire the process group.
/// Callers route through [`crate::git::worktree::WorktreeGit::run_stream`].
pub(in crate::git) fn run_git_unrouted_stream_with_env<T: Send + 'static>(
    args: &[&str],
    root: &Path,
    env: &[(&str, &OsStr)],
    consume: impl FnOnce(Box<dyn Read + Send>) -> Result<T> + Send + 'static,
) -> Result<T> {
    let mut command = git_command("git", &global_args(args), env, root);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = crate::process::OwnedProcess::new(command.spawn().context("spawn git stream")?);
    let stdout = child.child().stdout.take().context("git stdout missing")?;
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("git-source-reader".into())
        .spawn(move || {
            let _ = send.send(consume(Box::new(stdout)));
        })
        .context("spawn git stream reader")?;
    let status = child.wait(git_timeout(args))?;
    let deadline = child.retire();
    let Some(status) = status else {
        bail!("{} timed out", git_label(args));
    };
    if !status.success() {
        bail!("{} failed in {}: {status}", git_label(args), root.display());
    }
    receive
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .context("git source reader did not finish before cleanup deadline")?
}

#[cfg(test)]
mod tests {
    use crate::git::runner::CatFileBatch;
    use crate::git::worktree::{host_route, WorktreeGit};

    #[test]
    fn streams_and_batches_propagate_routing_errors_before_spawn() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("missing");
        let expected = host_route(&root).unwrap_err().to_string();
        let error = WorktreeGit::discovered(&root)
            .run_stream(&["show", "HEAD"], |_| Ok(()))
            .unwrap_err();
        assert!(error.to_string().contains(&expected), "{error:#}");
        let error = CatFileBatch::start(&root, 10).map(|_| ()).unwrap_err();
        assert!(error.to_string().contains(&expected), "{error:#}");
    }
}
