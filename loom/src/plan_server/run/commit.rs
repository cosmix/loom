//! Commit exactly the selected documentation changes, with the user's hooks and signing.

use std::fmt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;

use anyhow::{ensure, Context, Result};

use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::git::revision::head_commit;
use crate::git::user_git::{self, literal, untracked, user_git, IndexBefore};
use crate::git::worktree::WorktreeGit;
use crate::plan_server::context::PlanContext;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::run::{ChangedPath, CommitRequest, OutputStream, RunJob};

use super::child;

fn valid_paths(paths: &[String], current: &[ChangedPath], root: &DocsRoot) -> bool {
    // An empty pathspec would give commit access to unrelated staged changes.
    !paths.is_empty()
        && paths.iter().all(|path| {
            valid_path(path, root) && current.iter().any(|changed| changed.path == *path)
        })
}

pub(crate) fn valid_path(path: &str, root: &DocsRoot) -> bool {
    path.starts_with(&root.prefix())
        && !Path::new(path).is_absolute()
        && !path.contains('\0')
        && !path.contains("..")
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

pub(crate) fn valid_message(message: &str) -> bool {
    // A NUL cannot pass through argv: git commit would fail to spawn after git add staged.
    !message.is_empty() && message.len() <= 2_000 && !message.contains('\0')
}

/// Validate before touching the index or HEAD, and stream both commands' output.
pub fn commit_doc_changes(
    root: &Path,
    paths: &[String],
    message: &str,
    current: &[ChangedPath],
    on_line: &mut dyn FnMut(&str),
) -> anyhow::Result<i32> {
    ensure!(
        valid_paths(paths, current, &docs_root_for(root)?),
        "invalid documentation paths"
    );
    ensure!(valid_message(message), "invalid commit message");
    run_sequence(root, paths, message, |_, _, line| on_line(line))
}

fn run_sequence(
    root: &Path,
    paths: &[String],
    message: &str,
    on_line: impl FnMut(&str, OutputStream, &str),
) -> Result<i32> {
    Ok(run_sequence_as(root, paths, message, None, on_line)?.code)
}

pub(crate) fn commit_doc_changes_as(
    root: &Path,
    paths: &[String],
    message: &str,
    current: &[ChangedPath],
    author: &str,
    on_line: &mut dyn FnMut(&str),
) -> Result<CommitRun> {
    ensure!(
        valid_paths(paths, current, &docs_root_for(root)?),
        "invalid documentation paths"
    );
    ensure!(valid_message(message), "invalid commit message");
    run_sequence_as(root, paths, message, Some(author), |_, _, line| {
        on_line(line)
    })
}

pub(crate) struct CommitRun {
    code: i32,
    pub commit: Option<String>,
}

pub(crate) fn run_sequence_as(
    root: &Path,
    paths: &[String],
    message: &str,
    author: Option<&str>,
    mut on_line: impl FnMut(&str, OutputStream, &str),
) -> Result<CommitRun> {
    let index = IndexBefore::read(root).context("reading the index before the commit")?;
    if author.is_some() {
        require_committer(root)?;
    }
    let added = untracked_files(root, paths, author.is_some())?;
    // Built before `git add`, so a routing failure leaves nothing staged.
    let commit = commit_command(root, paths, message, author)?;
    if !added.is_empty() {
        let mut add = user_git(root)?;
        add.args(["-c", "core.quotepath=off", "add", "--"])
            .args(literal(&added));
        let ran = run_step(add, "git add", &mut on_line);
        if !matches!(ran, Ok(0)) {
            unstage_added(root, &added, &mut on_line);
            return ran.map(|code| CommitRun { code, commit: None });
        }
    }
    let ran = run_step(commit, "git commit", &mut on_line);
    // HEAD, not the exit status, says whether git made the commit (a `post-commit` hook runs
    // after it exists); HEAD that cannot be read counts as moved. The commit stands whatever the
    // reset does, so what it leaves to know is more lines of output.
    let after = head_commit(&WorktreeGit::discovered(root));
    let moved = after
        .as_ref()
        .map_or(true, |head| head.as_deref() != index.head());
    if moved {
        for note in index.reset(root, paths, "HEAD").notes() {
            on_line("git reset", OutputStream::Stderr, &note);
        }
    } else {
        unstage_added(root, &added, &mut on_line);
    }
    let code = ran?;
    let commit = if author.is_some() && moved && code == 0 {
        after?
    } else {
        None
    };
    Ok(CommitRun { code, commit })
}

fn commit_command(
    root: &Path,
    paths: &[String],
    message: &str,
    author: Option<&str>,
) -> Result<Command> {
    let mut commit = user_git(root)?;
    commit.args(["commit", "-m", message]);
    if let Some(author) = author {
        commit.args(["--author", author]);
    }
    // Explicit pathspecs give --only semantics, preserving everything else staged.
    commit.arg("--").args(literal(paths));
    Ok(commit)
}

fn untracked_files(root: &Path, paths: &[String], authored: bool) -> Result<Vec<String>> {
    // A literal directory pathspec can match its descendants. Hosted commits select files.
    if authored {
        ensure!(
            paths.iter().all(|path| !root.join(path).is_dir()),
            "a selected document is now a directory"
        );
    }
    // A staged deletion or rename source stays on the commit pathspec only.
    let path_strs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let added = untracked(root, &path_strs)?;
    if authored {
        ensure!(
            added.iter().all(|path| paths.contains(path)),
            "a selected document is now a directory"
        );
    }
    Ok(added)
}

#[derive(Debug)]
pub(crate) struct MissingCommitter;

impl fmt::Display for MissingCommitter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not committed: the planner's git has no committer identity")
    }
}

impl std::error::Error for MissingCommitter {}

pub(crate) fn require_committer(root: &Path) -> Result<()> {
    let output = user_git(root)?
        .args(["var", "GIT_COMMITTER_IDENT"])
        .output()
        .context("checking the planner's git committer identity")?;
    ensure!(output.status.success(), MissingCommitter);
    Ok(())
}

fn unstage_added(
    root: &Path,
    added: &[String],
    on_line: &mut impl FnMut(&str, OutputStream, &str),
) {
    if let Err(why) = user_git::unstage(root, added) {
        on_line("git rm --cached", OutputStream::Stderr, &why);
    }
}

/// Run `cmd`, streaming its lines as step `name`; its exit code, -1 for a signal.
fn run_step(
    cmd: std::process::Command,
    name: &str,
    on_line: &mut impl FnMut(&str, OutputStream, &str),
) -> Result<i32> {
    let status = child::run_streamed(cmd, |stream, line| on_line(name, stream, line))
        .with_context(|| format!("running {name}"))?;
    Ok(status.code().unwrap_or(-1))
}

pub(super) fn post_commit(req: &ApiRequest<'_>) -> ApiResponse {
    if req.ctx.read_only().is_read_only() {
        return ApiResponse::error(403, "read_only", "the server is read-only");
    }
    let body: CommitRequest = match req.json() {
        Ok(body) => body,
        Err(error) => return error,
    };
    if !valid_message(&body.message) {
        return ApiResponse::error(
            400,
            "invalid_message",
            "use a message of 1 to 2,000 bytes with no NUL byte",
        );
    }
    let (current, _) = match super::changes::split_changes(req.ctx.root()) {
        Ok(changes) => changes,
        Err(error) => {
            tracing::warn!("commit could not read current changes: {error:#}");
            return ApiResponse::error(500, "internal", "current changes could not be read");
        }
    };
    let docs_root = match req.ctx.docs_root_or_respond() {
        Ok(docs_root) => docs_root,
        Err(response) => return response,
    };
    if !valid_paths(&body.paths, &current, &docs_root) {
        let message = format!("select current changes under {}", docs_root.prefix());
        return ApiResponse::error(400, "invalid_paths", &message);
    }
    let Some(guard) = req.ctx.services().run_jobs().begin(RunJob::Commit) else {
        return ApiResponse::error(409, "busy", "another run job is active");
    };
    spawn_commit(Arc::clone(req.ctx), body, guard)
}

fn spawn_commit(ctx: Arc<PlanContext>, body: CommitRequest, guard: child::JobGuard) -> ApiResponse {
    let worker_ctx = Arc::clone(&ctx);
    let spawned = thread::Builder::new()
        .name("loom-plan-commit".into())
        .spawn(move || {
            let _guard = guard;
            commit_worker(&worker_ctx, body);
        });
    match spawned {
        Ok(worker) => {
            ctx.own_worker("commit", worker, None);
            ApiResponse::json(202, &serde_json::json!({ "accepted": true }))
        }
        Err(error) => {
            tracing::warn!("commit worker could not start: {error}");
            ApiResponse::error(500, "internal", "the commit worker could not start")
        }
    }
}

/// The job's single step label: `commit_doc_changes` streams lines without naming a step.
const COMMIT_STEP: &str = "git commit";

fn commit_worker(ctx: &PlanContext, body: CommitRequest) {
    let root = ctx.root();
    // Recompute the allowlist now: the browser's list may predate other edits.
    let result = super::changes::split_changes(root).and_then(|(current, _)| {
        commit_doc_changes(root, &body.paths, &body.message, &current, &mut |line| {
            child::emit_line(ctx, RunJob::Commit, COMMIT_STEP, OutputStream::Stdout, line);
        })
    });
    let code = match result {
        Ok(code) => code,
        Err(error) => {
            child::emit_line(
                ctx,
                RunJob::Commit,
                COMMIT_STEP,
                OutputStream::Stderr,
                &format!("{error:#}"),
            );
            -1
        }
    };
    child::emit_done(ctx, RunJob::Commit, COMMIT_STEP, code);
}

#[cfg(test)]
mod index_contract_tests;
#[cfg(test)]
mod tests;
