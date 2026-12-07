mod branch;
mod recovery;
mod refs;

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use tempfile::TempDir;

use super::{Author, EditCause, PersonId, Scope, VersionId, VersionKind};
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::git::runner::run_git_with_env;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::planning::paths::check_relpath_syntax;

pub(super) use branch::{branch_commits, owns_branch_commit};
pub(super) use recovery::RecoveryReader;

pub(super) use refs::{keep_scope_tip, ref_for, scope_from_ref};

/// Root of the hidden `features/`, `plans/`, and `keep/` ref namespaces.
pub(super) const REF_ROOT: &str = "refs/loom/versions/";

/// `update-ref`'s old value that requires the ref to be absent, in either object format.
const ABSENT: &str = "";
const MESSAGE_PREFIX: &str = "loom document version 1\n\n";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct VersionMeta {
    pub path: PathBuf,
    pub kind: VersionKind,
    #[serde(with = "StoredAuthor")]
    pub author: Author,
    pub made_at: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Author")]
enum StoredAuthor {
    Person(PersonId),
    Claude {
        chat: String,
        turn: String,
        asker: Option<PersonId>,
    },
    Suggestion {
        suggester: PersonId,
        accepted_by: PersonId,
        thread: String,
    },
    Repository,
}

fn path_in_tree(root: &Path, rel: &Path) -> Result<String> {
    path_in_docs(&docs_root_for(root)?, rel)
}

fn path_in_docs(docs: &DocsRoot, rel: &Path) -> Result<String> {
    let path = check_relpath_syntax(rel.to_str().context("non-UTF-8 document path")?, docs)?;
    Ok(path.to_str().context("non-UTF-8 document path")?.to_owned())
}

fn message(meta: &VersionMeta) -> Result<String> {
    Ok(format!("{MESSAGE_PREFIX}{}", serde_json::to_string(meta)?))
}

fn parse_message(docs: &DocsRoot, text: &str) -> Result<VersionMeta> {
    let json = text
        .strip_prefix(MESSAGE_PREFIX)
        .context("unknown version commit format")?;
    let meta: VersionMeta = serde_json::from_str(json)?;
    path_in_docs(docs, &meta.path)?;
    Ok(meta)
}

/// A full lowercase object id: 40 hex digits for SHA-1, 64 for SHA-256 repositories.
pub(super) fn is_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn oid(value: &str) -> Result<&str> {
    ensure!(is_object_id(value), "invalid Git object id");
    Ok(value)
}

fn success(out: Output) -> Result<String> {
    ensure!(
        out.status.success(),
        "git failed: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8(out.stdout)?)
}

fn read(root: &Path, args: &[&str]) -> Result<String> {
    success(run_git_with_env(args, &[], root)?)
}

fn tip(root: &Path, name: &str) -> Result<Option<VersionId>> {
    let text = read(
        root,
        &[
            "for-each-ref",
            "--count=1",
            "--format=%(refname) %(objectname)",
            name,
        ],
    )?;
    match text.trim_end().split_once(' ') {
        Some((found, id)) if found == name => Ok(Some(VersionId(oid(id)?.to_owned()))),
        _ => Ok(None),
    }
}

pub(super) struct Publisher<'a> {
    root: &'a Path,
    index: PathBuf,
    name: String,
    path: String,
    blob: String,
    removed: bool,
    message: PathBuf,
}

impl Publisher<'_> {
    fn run(&self, args: &[&str]) -> Result<Output> {
        let env: &[(&str, &OsStr)] = &[
            ("GIT_INDEX_FILE", self.index.as_os_str()),
            ("GIT_AUTHOR_NAME", "loom planner".as_ref()),
            ("GIT_COMMITTER_NAME", "loom planner".as_ref()),
            ("GIT_AUTHOR_EMAIL", "planner@loom.invalid".as_ref()),
            ("GIT_COMMITTER_EMAIL", "planner@loom.invalid".as_ref()),
            ("GIT_LITERAL_PATHSPECS", "1".as_ref()),
        ];
        run_git_with_env(args, env, self.root)
    }

    fn build(&self, parent: Option<&VersionId>) -> Result<VersionId> {
        if let Some(id) = parent {
            success(self.run(&["read-tree", oid(&id.0)?])?)?;
        } else {
            success(self.run(&["read-tree", "--empty"])?)?;
        }
        let recovery = removed_path(&self.path);
        let (remove, add) = if self.removed {
            (&self.path, &recovery)
        } else {
            (&recovery, &self.path)
        };
        success(self.run(&["update-index", "--force-remove", "--", remove])?)?;
        success(self.run(&[
            "update-index",
            "--add",
            "--cacheinfo",
            "100644",
            oid(&self.blob)?,
            add,
        ])?)?;
        let tree = success(self.run(&["write-tree"])?)?;
        let mut args = vec![
            "-c",
            "commit.gpgsign=false",
            "commit-tree",
            oid(tree.trim())?,
        ];
        if let Some(id) = parent {
            args.extend(["-p", oid(&id.0)?]);
        }
        args.extend([
            "-F",
            self.message.to_str().context("non-UTF-8 temporary path")?,
        ]);
        let commit = success(self.run(&args)?)?;
        Ok(VersionId(oid(commit.trim())?.to_owned()))
    }

    pub(super) fn publish(&self, mut parent: Option<VersionId>) -> Result<VersionId> {
        for attempt in 0..2 {
            let commit = self.build(parent.as_ref())?;
            let old = match &parent {
                Some(id) => oid(&id.0)?,
                None => ABSENT,
            };
            let update =
                self.run(&["update-ref", "--no-deref", &self.name, oid(&commit.0)?, old])?;
            if update.status.success() {
                return Ok(commit);
            }
            if attempt == 0 {
                let current = tip(self.root, &self.name)?;
                if current != parent {
                    parent = current;
                    continue;
                }
            }
            bail!(
                "publish {}: {}",
                self.name,
                String::from_utf8_lossy(&update.stderr).trim()
            );
        }
        unreachable!()
    }
}

pub(super) fn prepare<'a>(
    root: &'a Path,
    scope: &Scope,
    meta: &VersionMeta,
    text: &str,
    tmp: &'a TempDir,
) -> Result<Publisher<'a>> {
    ensure!(text.len() <= MAX_EDIT_BYTES, "document exceeds 1 MiB");
    let mut publisher = Publisher {
        root,
        index: tmp.path().join("index"),
        name: ref_for(root, scope)?,
        path: path_in_tree(root, &meta.path)?,
        blob: String::new(),
        removed: matches!(
            meta.kind,
            VersionKind::Edit {
                cause: EditCause::Removed
            }
        ),
        message: tmp.path().join("message"),
    };
    fs::write(&publisher.message, message(meta)?)?;
    let input = tmp.path().join("text");
    fs::write(&input, text)?;
    let blob = success(publisher.run(&[
        "hash-object",
        "-w",
        "--no-filters",
        "--",
        input.to_str().context("non-UTF-8 temporary path")?,
    ])?)?;
    publisher.blob = oid(blob.trim())?.to_owned();
    Ok(publisher)
}

/// Returns immediately after the ref CAS. The records transaction is the caller's next step.
pub(super) fn commit_version(
    root: &Path,
    scope: &Scope,
    meta: &VersionMeta,
    text: &str,
) -> Result<VersionId> {
    let tmp = TempDir::new()?;
    let publisher = prepare(root, scope, meta, text, &tmp)?;
    publisher.publish(tip(root, &publisher.name)?)
}

pub(super) fn delete_scope(root: &Path, scope: &Scope) -> Result<()> {
    read(
        root,
        &["update-ref", "--no-deref", "-d", &ref_for(root, scope)?],
    )?;
    Ok(())
}

fn read_blob(root: &Path, id: &VersionId, path: &str) -> Result<String> {
    let spec = format!("{}:{}", oid(&id.0)?, path);
    let size = read(root, &["cat-file", "-s", &spec])?;
    ensure!(
        size.trim().parse::<usize>()? <= MAX_EDIT_BYTES,
        "document exceeds 1 MiB"
    );
    read(root, &["cat-file", "blob", &spec])
}

pub(super) fn blob_text(root: &Path, commit: &VersionId, rel: &Path) -> Result<String> {
    read_blob(root, commit, &path_in_tree(root, rel)?)
}

/// A Removed version omits <root>/<rel> but retains the event's final bytes for restore.
pub(super) fn removed_text(root: &Path, commit: &VersionId, rel: &Path) -> Result<String> {
    read_blob(root, commit, &removed_path(&path_in_tree(root, rel)?))
}

/// Where a Removed version keeps the document's final bytes.
fn removed_path(path: &str) -> String {
    format!("removed/{path}")
}

#[cfg(test)]
pub(super) fn walk_versions(
    root: &Path,
    scope: &Scope,
    visit: impl FnMut(&VersionId, VersionMeta) -> Result<()>,
) -> Result<()> {
    walk_versions_until(root, scope, |_| Ok(false), visit)
}

/// Commits one `git log` reads while walking a version chain.
const LOG_BATCH: usize = 256;

/// Visit the scope's versions newest first until `stop` accepts one, which is not visited.
/// Each `git log` process reads up to `LOG_BATCH` commits of the first-parent chain.
pub(super) fn walk_versions_until(
    root: &Path,
    scope: &Scope,
    mut stop: impl FnMut(&VersionId) -> Result<bool>,
    mut visit: impl FnMut(&VersionId, VersionMeta) -> Result<()>,
) -> Result<()> {
    let docs = docs_root_for(root)?;
    let mut next = tip(root, &ref_for(root, scope)?)?;
    let batch = format!("--max-count={LOG_BATCH}");
    while let Some(start) = next.take() {
        let args = [
            "log",
            "--no-notes",
            "--no-show-signature",
            "--first-parent",
            "-z",
        ];
        let format = ["--format=%H%x00%P%x00%B", &batch, oid(&start.0)?, "--"];
        let raw = read(root, &[&args[..], &format[..]].concat())?;
        let mut fields = raw.split('\0');
        while let Some(id) = fields.next().map(|id| id.trim_start_matches('\n')) {
            if id.is_empty() {
                break;
            }
            let commit = VersionId(oid(id)?.to_owned());
            let parents = fields.next().context("incomplete version commit")?;
            let msg = fields.next().context("incomplete version commit")?;
            if stop(&commit)? {
                return Ok(());
            }
            next = parents
                .split_whitespace()
                .next()
                .map(|p| oid(p).map(|p| VersionId(p.to_owned())))
                .transpose()?;
            visit(&commit, parse_message(&docs, msg)?)?;
        }
    }
    Ok(())
}
