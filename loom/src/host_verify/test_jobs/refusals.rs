//! What the daemon refuses to run as a test job. The request comes from an
//! agent, so nothing its command line tool checked counts here.

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};

use super::dir::printable;
use super::wire::{check_dir, MAX_REQUEST_BYTES};
use super::{RefusalKind, TestRefusal, TestRequest};
use crate::fs::stage_store::is_sole_standard;
use crate::fs::work_dir::WorkDir;
use crate::git::worktree::stage_worktree_path;
use crate::models::stage::{CommandConfinement, Stage, StageType};
use crate::plan::schema::full_suite_runner;
use crate::plan::schema::validation::acceptance_command::check_timeout_secs;
use crate::utils::truncate_for_display;
use crate::verify::criteria::{plan_confinement, resolve_confinement};

pub(crate) const UNCONFINED_REASON: &str = "this stage's commands run unconfined (command_confinement: inherit); loom test runs only confined commands";
const SHOWN_COMMAND_CHARS: usize = 80;

/// Every reason refuses the same request again, so each is `Permanent`.
pub(super) fn check(
    work_dir: &Path,
    stage: &Stage,
    request: &TestRequest,
) -> Result<(), TestRefusal> {
    if unconfined(confinement(stage, work_dir)) {
        return Err(permanent(UNCONFINED_REASON));
    }
    check_command(&request.command).map_err(|reason| permanent(&reason))?;
    check_timeout_secs(Some(request.timeout_secs)).map_err(|reason| permanent(&reason))?;
    check_dir(&request.dir).map_err(|reason| permanent(&reason))?;
    let dir = working_dir(work_dir, stage, &request.dir)
        .map_err(|error| permanent(&format!("{error:#}")))?;
    if stage.stage_type == StageType::Standard {
        refuse_full_run(&request.command, &dir, is_sole_standard(work_dir, stage))?;
    }
    Ok(())
}

pub(super) fn permanent(reason: &str) -> TestRefusal {
    TestRefusal {
        kind: RefusalKind::Permanent,
        reason: printable(reason),
    }
}

fn check_command(command: &str) -> Result<(), String> {
    if command.trim().is_empty() {
        return Err("the request names no command".to_string());
    }
    if command.len() > MAX_REQUEST_BYTES {
        return Err(format!("the command exceeds {MAX_REQUEST_BYTES} bytes"));
    }
    if command.contains('\0') {
        return Err("the command holds a NUL".to_string());
    }
    Ok(())
}

/// `dir` in the stage's worktree, with every link resolved.
fn working_dir(work_dir: &Path, stage: &Stage, dir: &Path) -> Result<PathBuf> {
    let repo_root = WorkDir::new(work_dir)?
        .main_project_root()
        .context("the repository of the state root is unavailable")?;
    resolve_working_dir(&stage_worktree_path(stage, &repo_root)?, dir)
}

/// The directory `dir` of `worktree`, resolved now. Admission and the job child both ask: a
/// component may have become a link out of the tree while the job was queued.
pub(crate) fn resolve_working_dir(worktree: &Path, dir: &Path) -> Result<PathBuf> {
    let worktree = worktree
        .canonicalize()
        .context("the stage has no worktree")?;
    let resolved = worktree
        .join(dir)
        .canonicalize()
        .with_context(|| format!("no working directory {} in the worktree", dir.display()))?;
    ensure!(
        resolved.starts_with(&worktree),
        "the working directory {} is outside the worktree",
        dir.display()
    );
    ensure!(
        resolved.is_dir(),
        "the working directory {} is not a directory",
        dir.display()
    );
    Ok(resolved)
}

/// A budget rule and no boundary: a wrapper script evades it and gains one
/// check slot for as long as the command runs.
fn refuse_full_run(command: &str, dir: &Path, sole: bool) -> Result<(), TestRefusal> {
    let Some(adapter) = full_suite_runner(command, dir) else {
        return Ok(());
    };
    let full_run = if sole {
        "at this stage's gate (loom stage complete)"
    } else {
        "in integration-verify"
    };
    Err(permanent(&format!(
        "`{}` runs the whole {} suite; the full suite runs {full_run}. Name the tests or the package to run, for example `{}`",
        truncate_for_display(command, SHOWN_COMMAND_CHARS),
        adapter.name(),
        adapter.single_test_command("<file>", "<test>", dir)
    )))
}

/// The confinement the stage's commands run under now. The setting can change while a job is
/// queued, so admission and the job child each resolve it, once, and act on that one value.
pub(crate) fn confinement(stage: &Stage, work_dir: &Path) -> CommandConfinement {
    resolve_confinement(
        stage.sandbox.command_confinement,
        plan_confinement(work_dir),
    )
}

/// Whether `level` would run a command on the host with the daemon's environment.
pub(crate) fn unconfined(level: CommandConfinement) -> bool {
    #[cfg(test)]
    if test_guard::held() {
        return false;
    }
    level == CommandConfinement::Inherit
}

#[cfg(test)]
pub(crate) use test_guard::allow_unconfined;

#[cfg(test)]
mod test_guard {
    use std::cell::Cell;
    use std::marker::PhantomData;

    thread_local! {
        static HELD: Cell<usize> = const { Cell::new(0) };
    }

    /// Not `Send`: it must drop on the thread whose count it raised.
    pub(crate) struct UnconfinedGuard(PhantomData<*const ()>);

    /// Until the guard drops, [`super::unconfined`] answers false on this
    /// thread, for tests that run a command where no nested sandbox starts.
    pub(crate) fn allow_unconfined() -> UnconfinedGuard {
        HELD.set(HELD.get() + 1);
        UnconfinedGuard(PhantomData)
    }

    pub(super) fn held() -> bool {
        HELD.get() > 0
    }

    impl Drop for UnconfinedGuard {
        fn drop(&mut self) {
            HELD.set(HELD.get() - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sole_stage_refusal_names_the_gate() {
        for (command, manifest, content) in [
            ("cargo test", "Cargo.toml", "[workspace]\n"),
            ("pytest", "pyproject.toml", "[tool.pytest.ini_options]\n"),
            ("go test ./...", "go.mod", "module example.com/feature\n"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join(manifest), content).unwrap();

            let sole = refuse_full_run(command, dir.path(), true).unwrap_err();
            assert!(sole.reason.contains("this stage's gate"), "{}", sole.reason);
            assert!(
                !sole.reason.contains("integration-verify"),
                "{}",
                sole.reason
            );

            let standard = refuse_full_run(command, dir.path(), false).unwrap_err();
            assert!(
                standard.reason.contains("integration-verify"),
                "{}",
                standard.reason
            );
        }
    }
}
