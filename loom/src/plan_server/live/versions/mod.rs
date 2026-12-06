#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod route_contract_tests;

mod git;
mod timeline;
mod triggers;
pub(crate) use triggers::spawn_version_triggers;
mod branch_stats;
mod compare;
#[cfg(test)]
mod git_tests;
mod model;
mod publish;
mod reindex;
mod restore;
#[cfg(test)]
mod route_tests;
pub(super) mod routes;
mod scope;
mod spans;
pub(crate) mod store;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::fs::safe_read::read_to_string_bounded;
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::live::docs::{disk_io, AuthorSpan, LiveDocs};
use crate::plan_server::records::Records;
use crate::planning::paths::{check_relpath_syntax, symlink_component};
use crate::planning::project::Project;
use anyhow::{ensure, Context, Result};

use super::author::Author;
use crate::plan_server::hosted::identity::PersonId;

pub use model::{
    BlockRef, CommitInfo, Comparison, Credit, CreditRole, EditCause, KindFilter, Page, Passage,
    Side, VersionId, VersionKind, VersionRow,
};
pub use scope::{scope_of, Scope};

pub const PAGE_GROUPS: usize = 50;

pub(super) use publish::Publication;
use publish::Runs;

pub struct Versions {
    root: PathBuf,
    records: Arc<Records>,
    context: Weak<PlanContext>,
    docs: Option<Arc<LiveDocs>>,
    running: Mutex<Vec<triggers::RunningTurn>>,
    #[cfg(test)]
    queue: Mutex<Option<std::sync::mpsc::Receiver<triggers::Request>>>,
    publication: Mutex<()>,
    version_pause: Duration,
}

impl Versions {
    pub(super) fn new(
        root: &Path,
        records: Arc<Records>,
        docs: Option<Arc<LiveDocs>>,
        version_pause: Duration,
    ) -> Self {
        Self {
            running: Mutex::default(),
            #[cfg(test)]
            queue: Mutex::default(),
            root: root.into(),
            records,
            context: Weak::new(),
            docs,
            publication: Mutex::new(()),
            version_pause,
        }
    }

    pub(super) fn hosted(ctx: &Arc<PlanContext>, docs: Arc<LiveDocs>) -> Option<Self> {
        let hosted = ctx.hosted()?;
        let mut versions = Self::new(
            ctx.root(),
            hosted.records.clone(),
            Some(docs),
            hosted.config.version_pause,
        );
        versions.context = Arc::downgrade(ctx);
        Some(versions)
    }

    pub fn for_tests(root: &Path, db: Arc<Records>) -> Self {
        Self::new(root, db, None, Duration::from_secs(45))
    }

    fn lock_publication(&self) -> std::sync::MutexGuard<'_, ()> {
        self.publication
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The project's docs root, resolved per call: `loom docs move` changes it under a server.
    pub(super) fn docs_root(&self) -> Result<DocsRoot> {
        docs_root_for(&self.root)
    }

    fn checked_file(&self, path: &Path) -> Result<PathBuf> {
        let rel = check_relpath_syntax(
            path.to_str().context("invalid document path")?,
            &self.docs_root()?,
        )?;
        ensure!(
            symlink_component(&self.root, &rel)?.is_none(),
            "symlink in version path"
        );
        match std::fs::symlink_metadata(self.root.join(&rel)) {
            Ok(meta) => {
                ensure!(meta.is_file(), "not a regular document");
                ensure!(
                    meta.len() <= MAX_EDIT_BYTES as u64,
                    "document exceeds edit limit"
                );
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
            Err(err) => return Err(err.into()),
        }
        Ok(rel)
    }

    fn snapshot(&self, path: &Path, rel: &Path) -> Result<(Arc<str>, Runs)> {
        if let Some(docs) = &self.docs {
            if let Some(take) = docs.take_for_write(path) {
                ensure!(
                    take.text.len() <= MAX_EDIT_BYTES,
                    "document exceeds edit limit"
                );
                return Ok((take.text, Runs::Live(take.spans)));
            }
            if let Some(text) = docs.text(path) {
                ensure!(text.len() <= MAX_EDIT_BYTES, "document exceeds edit limit");
                let spans = docs
                    .spans(path)
                    .context("document closed during snapshot")?;
                ensure!(
                    docs.text(path).as_ref() == Some(&text),
                    "document changed during snapshot"
                );
                spans::validate(&text, &spans)?;
                return Ok((text.into(), Runs::Live(spans)));
            }
        }
        let text = read_to_string_bounded(&self.root, rel, MAX_EDIT_BYTES)?;
        Ok((disk_io::normalize(&text).into(), Runs::Disk))
    }

    pub fn make(&self, path: &Path, kind: VersionKind) -> Result<Option<VersionId>> {
        let _guard = self.lock_publication();
        let rel = self.checked_file(path)?;
        let Some(scope) = self.resolve_scope(path, &rel, false)? else {
            return Ok(None);
        };
        let (text, spans) = self.snapshot(path, &rel)?;
        self.publish(&scope, path, kind, &text, spans, Publication::Make)
    }

    #[cfg(test)]
    pub fn make_with_spans(
        &self,
        path: &Path,
        kind: VersionKind,
        spans: &[AuthorSpan],
    ) -> Result<Option<VersionId>> {
        let _guard = self.lock_publication();
        let rel = self.checked_file(path)?;
        let Some(scope) = self.resolve_scope(path, &rel, false)? else {
            return Ok(None);
        };
        let (text, _) = self.snapshot(path, &rel)?;
        self.publish(
            &scope,
            path,
            kind,
            &text,
            Runs::Live(spans.to_vec()),
            Publication::Make,
        )
    }

    pub(crate) fn make_from(
        &self,
        path: &Path,
        kind: VersionKind,
        text: Arc<str>,
        spans: Vec<AuthorSpan>,
    ) -> Result<Option<VersionId>> {
        let open = self
            .docs
            .as_ref()
            .is_some_and(|docs| docs.spans(path).is_some());
        self.make_captured(
            path,
            kind,
            text,
            spans,
            open,
            Publication::Event(std::time::SystemTime::now()),
        )
    }

    // Queued event consumers know whether the document was open at capture time.
    pub(super) fn make_captured(
        &self,
        path: &Path,
        kind: VersionKind,
        text: Arc<str>,
        spans: Vec<AuthorSpan>,
        open: bool,
        mode: Publication,
    ) -> Result<Option<VersionId>> {
        let _guard = self.lock_publication();
        let rel = check_relpath_syntax(
            path.to_str().context("invalid document path")?,
            &self.docs_root()?,
        )?;
        let Some(scope) = self.resolve_scope(path, &rel, true)? else {
            return Ok(None);
        };
        let runs = if open {
            Runs::Live(spans)
        } else {
            Runs::Closed(spans)
        };
        self.publish(&scope, path, kind, &text, runs, mode)
    }

    pub fn pin_current(&self, path: &Path, _by: Author) -> Result<VersionId> {
        let _guard = self.lock_publication();
        let rel = self.checked_file(path)?;
        let scope = self
            .resolve_scope(path, &rel, false)?
            .context("document has no version scope")?;
        let (text, spans) = self.snapshot(path, &rel)?;
        if let Some(id) = self.latest(path)? {
            if self.text_at(path, &id)? == text.as_ref() {
                return Ok(id);
            }
        }
        let kind = VersionKind::Edit {
            cause: EditCause::Pause,
        };
        self.publish(&scope, path, kind, &text, spans, Publication::Pin)?
            .context("missing pinned version")
    }

    pub fn text_at(&self, path: &Path, id: &VersionId) -> Result<String> {
        if let Some((original, removed)) = store::blob_path(&self.records, path, id)? {
            return if removed {
                git::removed_text(&self.root, id, &original)
            } else {
                git::blob_text(&self.root, id, &original)
            };
        }
        ensure!(
            git::owns_branch_commit(&self.root, path, id)?,
            "no such document version"
        );
        match git::blob_text(&self.root, id, path) {
            Ok(text) => Ok(disk_io::normalize(&text)),
            Err(error) => {
                // A branch commit can touch this document by deleting it.
                let rel = check_relpath_syntax(
                    path.to_str().context("invalid document path")?,
                    &self.docs_root()?,
                )?;
                let rel = rel.to_str().context("invalid document path")?;
                let tree = crate::git::runner::run_git_with_env(
                    &["--literal-pathspecs", "ls-tree", "-z", &id.0, "--", rel],
                    &[],
                    &self.root,
                )?;
                if tree.status.success() && tree.stdout.is_empty() {
                    Ok(String::new())
                } else {
                    Err(error)
                }
            }
        }
    }

    pub fn latest(&self, path: &Path) -> Result<Option<VersionId>> {
        let hidden = store::last(&self.records, path)?;
        let branch = git::branch_commits(&self.root, path, 0, 1)?.pop();
        // Commit times have whole seconds; made_at has milliseconds. A commit in the same
        // second as the hidden version may follow it, so the commit wins that tie.
        Ok(match (hidden, branch) {
            (Some(last), Some((id, time, _))) if time / 1000 >= last.made_at / 1000 => Some(id),
            (Some(last), _) => Some(last.id),
            (None, branch) => branch.map(|(id, _, _)| id),
        })
    }

    fn resolve_scope(&self, path: &Path, rel: &Path, captured: bool) -> Result<Option<Scope>> {
        if let Some(ctx) = self.context.upgrade() {
            let project = ctx.project();
            if project.tree.get(rel).is_some() {
                return Ok(scope_of(&project, path));
            }
        }
        let project = Project::load(&self.root)?;
        if let Some(scope) = scope_of(&project, path) {
            return Ok(Some(scope));
        }
        // A queued event can outlive its file. Prefer its durable identity, then
        // classify the captured path within a feature or plan known to discovery.
        if captured && !self.root.join(rel).try_exists()? {
            if let Some(last) = store::last(&self.records, path)? {
                return Ok(Some(last.scope));
            }
            use crate::planning::kinds::{classify, DocKind};
            let kind = classify(rel, &project.tree.docs_root);
            if let Some(name) = kind
                .feature()
                .filter(|name| project.feature(name).is_some())
            {
                return Ok(Some(Scope::Feature(name.to_owned())));
            }
            match kind {
                DocKind::Plan {
                    slug,
                    feature: None,
                    ..
                } => return Ok(Some(Scope::Plan(slug))),
                DocKind::Brief { slug } => {
                    if let Some(plan) = project.tree.plan(&slug) {
                        return Ok(scope_of(
                            &project,
                            plan.path.strip_prefix(project.tree.docs_root.path())?,
                        ));
                    }
                }
                _ => (),
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
pub struct VersionFault;

#[cfg(test)]
static STOP_AFTER_REF: std::sync::LazyLock<Mutex<std::collections::HashSet<PathBuf>>> =
    std::sync::LazyLock::new(Mutex::default);

#[cfg(test)]
impl VersionFault {
    pub fn stop_after_ref(path: &Path) {
        STOP_AFTER_REF.lock().unwrap().insert(path.to_owned());
    }

    pub fn clear(path: &Path) {
        STOP_AFTER_REF.lock().unwrap().remove(path);
    }

    fn stopped(path: &Path) -> bool {
        STOP_AFTER_REF.lock().unwrap().contains(path)
    }
}
