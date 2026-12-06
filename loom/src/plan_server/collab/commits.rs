//! Commits requested by signed-in planners use the person's author identity.

use std::path::Path;
use std::sync::Mutex;

use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;

use crate::fs::docs_root::docs_root_for;
use crate::models::dispute::truncate_to_byte_limit;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, RouteAccess, TargetFrom};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::hosted::oplog::{self, OpEvent};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::run::commit::{
    run_sequence_as, valid_message, valid_path, CommitRun, MissingCommitter,
};

mod feature;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;

// Keep hosted requests from interleaving their index snapshots, staging and cleanup.
static COMMIT_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn lock_commits() -> std::sync::MutexGuard<'static, ()> {
    COMMIT_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn routes() -> Vec<RouteSpec> {
    vec![
        RouteSpec {
            method: Method::Get,
            path: "/api/feature/changes",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Feature {
                action: Action::CommitChanges,
                from: TargetFrom::Query("feature"),
            },
            handler: feature::get_changes,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/feature/commit",
            body: BodyKind::JsonUpTo { max: 64 * 1024 },
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: feature::post_commit,
        },
    ]
}

#[derive(Clone, Debug)]
pub struct CommitAuthor {
    name: String,
    email: String,
}

impl CommitAuthor {
    pub fn of(person: &Person, host: &str) -> Self {
        Self {
            name: person.display_name.clone(),
            email: person
                .email
                .clone()
                .unwrap_or_else(|| format!("{}@{host}", person.id.0)),
        }
    }

    pub fn for_context(ctx: &PlanContext, person: &Person) -> Self {
        let host = ctx
            .hosted()
            .and_then(|hosted| hosted.config.public_url.as_ref())
            .and_then(url::Url::host_str)
            .unwrap_or("loom.invalid");
        Self::of(person, host)
    }

    pub fn as_arg(&self) -> Result<String> {
        ensure!(
            [&self.name, &self.email].iter().all(|field| {
                !field.trim().is_empty() && !field.contains(['<', '>', '\n', '\r', '\0'])
            }),
            "invalid commit author name or email"
        );
        Ok(format!("{} <{}>", self.name, self.email))
    }
}

/// Commit the named documents, which may include unchanged files in a settle's brief bundle.
pub fn commit_as(
    root: &Path,
    paths: &[&Path],
    author: &CommitAuthor,
    message: &str,
) -> Result<String> {
    let docs_root = docs_root_for(root)?;
    let paths = paths
        .iter()
        .map(|path| {
            path.to_str()
                .map(str::to_owned)
                .context("commit path is not UTF-8")
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        !paths.is_empty() && paths.iter().all(|path| valid_path(path, &docs_root)),
        "invalid documentation paths"
    );
    ensure!(valid_message(message), "invalid commit message");
    let author = author.as_arg()?;
    let _guard = lock_commits();
    let CommitReply { commit, output, .. } = capture_commit(|on_line| {
        run_sequence_as(root, &paths, message, Some(&author), |_, _, line| {
            on_line(line)
        })
    });
    match commit {
        Some(id) => Ok(id),
        None => bail!("{output}"),
    }
}

#[derive(Serialize)]
struct CommitReply {
    ok: bool,
    commit: Option<String>,
    output: String,
}

impl CommitReply {
    fn refused(output: impl Into<String>) -> Self {
        Self {
            ok: false,
            commit: None,
            output: output.into(),
        }
    }
}

fn capture_commit(run: impl FnOnce(&mut dyn FnMut(&str)) -> Result<CommitRun>) -> CommitReply {
    const OUTPUT_LIMIT: usize = 32 * 1024;
    let mut output = String::new();
    let result = run(&mut |line| {
        let available = OUTPUT_LIMIT.saturating_sub(output.len());
        if available > 1 {
            output.push_str(&truncate_to_byte_limit(line, available - 1));
            output.push('\n');
        }
    });
    if let Err(error) = &result {
        if error.is::<MissingCommitter>() {
            let message = error.to_string();
            oplog::emit(&OpEvent::Warning {
                message: message.clone(),
            });
            return CommitReply::refused(message);
        }
        output.push_str(&format!("{error:#}"));
    }
    let commit = result.ok().and_then(|run| run.commit);
    if commit.is_none() && output.is_empty() {
        output.push_str("git did not make a commit");
    }
    CommitReply {
        ok: commit.is_some(),
        commit,
        output,
    }
}
