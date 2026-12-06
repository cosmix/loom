use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::Utc;

use crate::plan_server::authoring::Take;
use crate::plan_server::collab::commits::CommitAuthor;
use crate::plan_server::collab::doc_key::{doc_key, live_path_stored};
use crate::plan_server::collab::reviews::records::SnapshotRow;
use crate::plan_server::collab::reviews::settle::{inputs, record_snapshot, reviewer_views};
use crate::plan_server::files::doc::{editable, lock_view, MAX_EDIT_BYTES};
use crate::plan_server::files::save::{
    outcome_response, refusal_response, SaveOutcome, SaveRefusal,
};
use crate::plan_server::files::validate::{is_plan_file, validate_plan};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{disk_io::normalize, LiveDocs, WriteOutcome, WriteReason};
use crate::plan_server::live::versions::{VersionKind, Versions};
use crate::plan_server::records::Records;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::files::ValidationView;
use crate::planning::discover::read_doc;
use crate::planning::sections::normalized_hash;
use crate::planning::trace::DocRole;

use super::settle_job::SettleJob;
use super::settle_queue;
use super::settle_route::{settle_job, Refusal, Saved, Target};

pub(super) fn save(
    req: &ApiRequest<'_>,
    rel: PathBuf,
    target: Target,
    text: &str,
    clear: bool,
) -> Result<Saved, Refusal> {
    let person = req.person.as_deref().ok_or_else(|| {
        Refusal::stale(ApiResponse::error(
            401,
            "not_signed_in",
            "You are not signed in.",
        ))
    })?;
    let before = normalize(text);
    let role = target.role();
    // The branch commit must match the text the trace covered, even if the live edit
    // preserves newer keystrokes beside the mark.
    let written = normalized_hash(&target.marked(&before, clear));
    let job = settle_job(req, rel, &target, clear, &written);
    let live = req
        .ctx
        .services()
        .live()
        .context("live documents unavailable")
        .map_err(internal)?;
    let versions = live
        .versions
        .get()
        .context("settle versions unavailable")
        .map_err(internal)?;
    let store = Records::of(req.ctx)
        .context("settle records unavailable")
        .map_err(internal)?;
    let reviews = (!clear)
        .then(|| capture(&store, versions, &job, role))
        .transpose()
        .map_err(internal)?;
    let author = Author::Person(person.id.clone());
    let (validation, mark) = apply_and_write(req, &live.docs, &job, &author, &before, &target)?;
    let hash = record_version(req, &store, versions, &job, &person.id, reviews)
        .inspect_err(|_| mark.undo(&live.docs, &author))
        .map_err(internal)?;
    let author = CommitAuthor::for_context(req.ctx, person);
    Ok(Saved {
        hash,
        validation,
        commit: settle_queue::push_as(req.ctx, job, author),
    })
}

fn apply_and_write(
    req: &ApiRequest<'_>,
    docs: &LiveDocs,
    job: &SettleJob,
    author: &Author,
    before: &str,
    target: &Target,
) -> Result<(Option<ValidationView>, MarkEdit), Refusal> {
    // Pressure and amendment writers share the save route's lock. Release it before versioning.
    let _lock = crate::fs::locking::lock_plan(&req.ctx.root().join(&job.doc)).map_err(internal)?;
    let disk = read_doc(req.ctx.root(), &job.doc)
        .context("check the opened document")
        .map_err(internal)?;
    if normalize(&disk) != before {
        return Err(Refusal::stale(outcome_response(SaveOutcome::Conflict {
            current_hash: normalized_hash(&disk),
            current_text: disk,
        })));
    }
    let path = doc_path(&job.doc).map_err(internal)?;
    let current = docs.text(path).unwrap_or_else(|| before.to_owned());
    let marked = target.marked(&current, job.clear);
    let validation = validate(req, &job.doc, &current, &marked)?;
    req.ctx
        .require_authoring(req.browser, Take::TakeIfFree)
        .map_err(|why| Refusal::stale(refusal_response(req.ctx, &SaveRefusal::Authoring(why))))?;
    if !replace_mark(docs, path, author.clone(), &current, &marked).map_err(internal)? {
        return Err(Refusal::stale(ApiResponse::error(
            409,
            "stale",
            "the document changed before the settle edit could be applied",
        )));
    }
    let mark = MarkEdit::new(path, &current, &marked);
    write_files(docs, job)
        .inspect_err(|_| mark.undo(docs, author))
        .map_err(internal)?;
    Ok((validation, mark))
}

fn validate(
    req: &ApiRequest<'_>,
    path: &Path,
    before: &str,
    marked: &str,
) -> Result<Option<ValidationView>, Refusal> {
    let refuse = |why| Refusal::stale(refusal_response(req.ctx, &why));
    {
        let project = req.ctx.project();
        let doc = project
            .tree
            .get(path)
            .ok_or_else(|| refuse(SaveRefusal::NotFound))?;
        if !editable(&project, path) {
            return Err(refuse(match lock_view(&project, path) {
                Some(lock) => SaveRefusal::NotEditable(lock),
                None => SaveRefusal::Path("only Markdown documents can be edited".to_owned()),
            }));
        }
        if doc.via_symlink {
            return Err(refuse(SaveRefusal::Symlink));
        }
    }
    if before.len().max(marked.len()) > MAX_EDIT_BYTES {
        return Err(refuse(SaveRefusal::TooLarge));
    }
    let docs_root = req
        .ctx
        .docs_root()
        .map_err(|error| refuse(SaveRefusal::Path(format!("{error:#}"))))?;
    let validation =
        is_plan_file(path, &docs_root).then(|| validate_plan(req.ctx.root(), path, marked));
    if let Some(invalid) = validation.as_ref().filter(|view| !view.valid) {
        return Err(Refusal::stale(outcome_response(SaveOutcome::Invalid {
            validation: invalid.clone(),
        })));
    }
    Ok(validation)
}

struct CapturedReviews {
    reviewers_json: String,
    open_threads: u32,
    at: String,
}

fn capture(
    store: &Records,
    versions: &Versions,
    job: &SettleJob,
    role: DocRole,
) -> Result<CapturedReviews> {
    let commit = job.commit();
    let paths = commit
        .files()
        .into_iter()
        .map(Path::to_owned)
        .collect::<Vec<_>>();
    let key = doc_key(&job.doc);
    let at = Utc::now().to_rfc3339();
    let inputs = store.read(|conn| inputs(conn, &job.feature, &key))?;
    let reviewers = if matches!(role, DocRole::Plan | DocRole::Section) {
        reviewer_views(store, &inputs, versions, &paths)?
    } else {
        Vec::new()
    };
    Ok(CapturedReviews {
        reviewers_json: serde_json::to_string(&reviewers)
            .context("serialize settled reviewer views")?,
        open_threads: inputs.open_threads,
        at,
    })
}

fn record_version(
    req: &ApiRequest<'_>,
    store: &Records,
    versions: &Versions,
    job: &SettleJob,
    by: &PersonId,
    reviews: Option<CapturedReviews>,
) -> Result<String> {
    let written = read_doc(req.ctx.root(), &job.doc).context("read the written settle")?;
    let kind = VersionKind::Settle {
        by: by.clone(),
        settled: !job.clear,
    };
    let version = versions
        .make(doc_path(&job.doc)?, kind)?
        .context("the document has no settle version")?;
    if let Some(reviews) = reviews {
        record_snapshot(
            req.ctx,
            store,
            &SnapshotRow {
                version: version.0,
                feature: job.feature.clone(),
                doc_key: doc_key(&job.doc),
                doc_path: job
                    .doc
                    .to_str()
                    .context("settle path is not UTF-8")?
                    .to_owned(),
                settled_by: by.clone(),
                settled_at: reviews.at,
                reviewers_json: reviews.reviewers_json,
                open_threads: reviews.open_threads,
            },
        )?;
    }
    Ok(normalized_hash(&written))
}

fn replace_mark(
    docs: &LiveDocs,
    path: &Path,
    author: Author,
    before: &str,
    after: &str,
) -> Result<bool> {
    if before == after {
        return Ok(true);
    }
    let mut start = matching_bytes(before.chars(), after.chars());
    let suffix = matching_bytes(before[start..].chars().rev(), after[start..].chars().rev());
    let mut old_end = before.len() - suffix;
    let mut new_end = after.len() - suffix;
    // Keep an adjacent character in an insertion's compare-and-replace. An empty
    // expected slice would match even after the insertion point moved.
    if start == old_end {
        if let Some(ch) = before[..start].chars().next_back() {
            start -= ch.len_utf8();
        } else if let Some(ch) = before.chars().next() {
            old_end += ch.len_utf8();
            new_end += ch.len_utf8();
        }
    }
    docs.replace_from(
        path,
        author,
        before,
        start..old_end,
        &before[start..old_end],
        &after[start..new_end],
    )
    .context("apply the live settle edit")
    .map(|edit| edit.is_some())
}

fn matching_bytes(left: impl Iterator<Item = char>, right: impl Iterator<Item = char>) -> usize {
    left.zip(right)
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum()
}

struct MarkEdit {
    path: PathBuf,
    /// The whole marked text, which `start` indexes; later edits are mapped from it.
    base: String,
    start: usize,
    previous: String,
    marked: String,
}

impl MarkEdit {
    fn new(path: &Path, before: &str, after: &str) -> Self {
        // Compare whole changed lines so a concurrent edit anywhere in the mark prevents undo.
        let mut start = matching_lines(before.split_inclusive('\n'), after.split_inclusive('\n'));
        let suffix = matching_lines(
            before[start..].split_inclusive('\n').rev(),
            after[start..].split_inclusive('\n').rev(),
        );
        let mut old_end = before.len() - suffix;
        let mut new_end = after.len() - suffix;
        if start == new_end {
            // Reversing a deletion needs a nonempty comparison at the insertion point.
            if let Some(ch) = before[..start].chars().next_back() {
                start -= ch.len_utf8();
            } else if let Some(ch) = before[old_end..].chars().next() {
                old_end += ch.len_utf8();
                new_end += ch.len_utf8();
            }
        }
        Self {
            path: path.into(),
            base: after.into(),
            start,
            previous: before[start..old_end].into(),
            marked: after[start..new_end].into(),
        }
    }

    fn undo(&self, docs: &LiveDocs, author: &Author) {
        if self.previous == self.marked {
            return;
        }
        let result = docs
            .replace_from(
                &self.path,
                author.clone(),
                &self.base,
                self.start..self.start + self.marked.len(),
                &self.marked,
                &self.previous,
            )
            .and_then(|applied| {
                anyhow::ensure!(applied.is_some(), "the settled passage changed");
                flush(docs, &self.path)
            });
        if let Err(error) = result {
            tracing::warn!(%error, path = %self.path.display(), "could not reverse failed settle");
        }
    }
}

fn matching_lines<'a, 'b>(
    left: impl Iterator<Item = &'a str>,
    right: impl Iterator<Item = &'b str>,
) -> usize {
    left.zip(right)
        .take_while(|(a, b)| a == b)
        .map(|(line, _)| line.len())
        .sum()
}

fn doc_path(path: &Path) -> Result<&Path> {
    live_path_stored(path).context("invalid settle path")
}

fn write_files(docs: &LiveDocs, job: &SettleJob) -> Result<()> {
    for file in job.commit().files() {
        flush(docs, doc_path(file)?)?;
    }
    Ok(())
}

fn flush(docs: &LiveDocs, path: &Path) -> Result<()> {
    match docs
        .write_now(path, WriteReason::BeforeSettle)
        .context("flush settled file")?
    {
        WriteOutcome::Written { .. } | WriteOutcome::Unchanged | WriteOutcome::NotOpen => Ok(()),
        WriteOutcome::Failed { reason } => {
            bail!("write {} before settle: {reason}", path.display())
        }
    }
}

fn internal(error: anyhow::Error) -> Refusal {
    tracing::warn!("hosted settle failed: {error:#}");
    Refusal::stale(ApiResponse::error(
        500,
        "internal",
        "the document could not be settled",
    ))
}
