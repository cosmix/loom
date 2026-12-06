use super::super::{
    anchor::{reanchor, Anchor},
    publish_deletion, publish_thread,
    views::current_text,
};
use super::*;
use crate::plan_server::collab::doc_key::{doc_key, live_path};
use crate::plan_server::live::versions::VersionId;
use crate::plan_server::records::Records;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone)]
struct Baseline {
    version: VersionId,
    start: usize,
    end: usize,
}

/// The text a remap starts from: `before` is the last text seen for the document,
/// `open` is whether a live editor holds it.
#[derive(Default, Clone, Copy)]
struct Prior<'a> {
    before: Option<&'a str>,
    open: bool,
}

#[derive(Default)]
pub(super) struct Worker {
    seq: FollowState,
    initialized: bool,
    before: HashMap<PathBuf, Arc<str>>,
    writes: HashMap<PathBuf, Arc<str>>,
    removed: HashMap<PathBuf, store::Removed>,
    // A moved row's coordinates are live. Remember its last durable coordinates for gap recovery.
    bases: HashMap<PathBuf, HashMap<String, Baseline>>,
    // The live text read on a gap can already include later queued batches. Remap from the
    // baseline until a merge or write gives this stream an exact text boundary again.
    recovering: HashSet<PathBuf>,
}

impl Worker {
    pub(super) fn handle(&mut self, ctx: &PlanContext, live: &Live, work: Work) -> Result<()> {
        let db = Records::of(ctx).context("hosted comment records")?;
        let threads = match work {
            Work::Batch(batch) => self.batch(ctx, live, &db, batch)?,
            Work::Before(path, text) => {
                self.before.insert(path, text);
                return Ok(());
            }
            Work::Merge(path, text) => self.merge(ctx, live, &db, path, text)?,
            Work::Write(path, text) => {
                let threads = if self.recovering.remove(&path) {
                    self.remap(ctx, live, &db, &path, &text, Prior::default())?
                } else {
                    BTreeSet::new()
                };
                self.queue_pin(ctx, &db, path, text)?;
                threads
            }
            Work::Removed(path) => {
                self.before.remove(&path);
                self.writes.remove(&path);
                let (prior, threads) = db.write(|tx| store::remove(tx, &repo(ctx, &path)?))?;
                if !threads.is_empty() {
                    self.removed.insert(path, prior);
                }
                threads
            }
            Work::Moved(from, to) => self.moved(ctx, &db, from, to)?,
        };
        for thread in threads {
            publish_thread(ctx, &thread, None);
        }
        Ok(())
    }

    fn moved(
        &mut self,
        ctx: &PlanContext,
        db: &Records,
        from: PathBuf,
        to: PathBuf,
    ) -> Result<BTreeSet<String>> {
        let old = repo(ctx, &from)?;
        let new = repo(ctx, &to)?;
        self.recovering.remove(&from);
        if doc_key(Path::new(&old)) != doc_key(Path::new(&new)) {
            self.removed.remove(&from);
            self.bases.remove(&from);
            return db.write(|tx| store::remove(tx, &old).map(|(_, threads)| threads));
        }
        let renamed = db.write(|tx| store::rename(tx, &old, &new, self.removed.get(&from)))?;
        self.removed.remove(&from);
        if let Some(bases) = self.bases.remove(&from) {
            self.bases.insert(to, bases);
        }
        for deletion in &renamed.gone {
            publish_deletion(ctx, deletion, None);
        }
        Ok(renamed.threads)
    }

    fn batch(
        &mut self,
        ctx: &PlanContext,
        live: &Live,
        db: &Records,
        batch: EditBatch,
    ) -> Result<BTreeSet<String>> {
        let path = &batch.path;
        let doc = repo(ctx, path)?;
        self.before.remove(path);
        self.writes.remove(path);
        self.removed.remove(path);
        let passages = db.read(|conn| store::passages(conn, &doc))?;
        self.remember(path, &passages);
        let rows: Vec<_> = passages.into_iter().map(|p| p.row).collect();
        let outcome = apply_batch(&mut self.seq, &rows, &batch);
        if rows.is_empty() {
            self.seq
                .paths
                .insert(path.clone(), (batch.seq, batch.after_len));
            return Ok(BTreeSet::new());
        }
        if let FollowOutcome::Moved(changes) = outcome {
            if !self.recovering.contains(path) {
                let updates = changes.into_iter().zip(&rows).map(|((_, placement), row)| {
                    let touched = batch
                        .hunks
                        .iter()
                        .any(|h| h.old.start < row.end && h.old.end > row.start);
                    (row, placement, touched)
                });
                return persist(db, updates);
            }
        }
        self.recovering.insert(path.clone());
        let current = current_text(ctx, &doc)?.context("missing live text for anchor recovery")?;
        let changes = self.remap(ctx, live, db, path, &current, Prior::default())?;
        self.seq
            .paths
            .insert(path.clone(), (batch.seq, batch.after_len));
        Ok(changes)
    }

    fn remember(&mut self, path: &Path, passages: &[store::Passage]) {
        if passages.is_empty() {
            self.bases.remove(path);
            return;
        }
        let bases = self.bases.entry(path.to_owned()).or_default();
        for p in passages {
            if let Some(id) = &p.version {
                bases.insert(
                    p.row.anchor.clone(),
                    Baseline {
                        version: VersionId(id.clone()),
                        start: p.row.start,
                        end: p.row.end,
                    },
                );
            }
        }
    }

    fn merge(
        &mut self,
        ctx: &PlanContext,
        live: &Live,
        db: &Records,
        path: PathBuf,
        text: Arc<str>,
    ) -> Result<BTreeSet<String>> {
        let before = self.before.remove(&path);
        let recovering = self.recovering.remove(&path);
        let open = live.docs.text(&path).is_some();
        let before = before.as_deref().filter(|_| !recovering);
        let threads = self.remap(ctx, live, db, &path, &text, Prior { before, open })?;
        if let Some((_, len)) = self.seq.paths.get_mut(&path) {
            *len = text.len();
        }
        self.queue_pin(ctx, db, path, text)?;
        Ok(threads)
    }

    fn remap(
        &mut self,
        ctx: &PlanContext,
        live: &Live,
        db: &Records,
        path: &Path,
        text: &str,
        prior: Prior<'_>,
    ) -> Result<BTreeSet<String>> {
        let Prior { before, open } = prior;
        let rows = db.read(|conn| store::passages(conn, &repo(ctx, path)?))?;
        self.remember(path, &rows);
        let mut texts = HashMap::new();
        let changes = rows.iter().map(|p| {
            let row = &p.row;
            let source = if open || (before.is_some() && p.version.is_none()) {
                before.map(|s| (s, row.start, row.end))
            } else {
                None
            };
            let placement = if let Some((old, start, end)) = source {
                map(old, text, start, end)
            } else if let Some(base) = self.bases.get(path).and_then(|b| b.get(&row.anchor)) {
                let old = texts
                    .entry(base.version.clone())
                    .or_insert_with(|| live.versions.get()?.text_at(path, &base.version).ok());
                old.as_ref().map_or(Placement::PassageRemoved, |old| {
                    map(old, text, base.start, base.end)
                })
            } else {
                Placement::PassageRemoved
            };
            (row, placement, true)
        });
        persist(db, changes)
    }

    // A file can change while the server is down, or before the live slot is installed.
    fn resume(&mut self, ctx: &PlanContext, live: &Live, db: &Records) -> Result<()> {
        let docs = db.read(store::anchored_documents)?;
        let versions = live.versions.get().context("missing live version store")?;
        for doc in docs {
            let path = live_path(Path::new(&doc), &ctx.docs_root()?)
                .context("invalid stored comment document path")?;
            if self.seq.paths.contains_key(path) || self.writes.contains_key(path) {
                continue;
            }
            let Some(current) = current_text(ctx, &doc)? else {
                continue;
            };
            let rows = db.read(|conn| store::passages(conn, &doc))?;
            self.remember(path, &rows);
            let mut texts = HashMap::new();
            let updates = rows.iter().filter_map(|p| {
                let id = p.version.as_ref()?;
                let old = texts
                    .entry(id)
                    .or_insert_with(|| versions.text_at(path, &VersionId(id.clone())).ok());
                if old.as_deref() == Some(&current) {
                    return None;
                }
                let placement = old.as_ref().map_or(Placement::PassageRemoved, |old| {
                    map(old, &current, p.row.start, p.row.end)
                });
                Some((&p.row, placement, true))
            });
            let changed = persist(db, updates)?;
            if !changed.is_empty() {
                self.recovering.insert(path.into());
                for thread in &changed {
                    publish_thread(ctx, thread, None);
                }
            }
            if !changed.is_empty() || rows.iter().any(|p| p.version.is_none()) {
                self.writes.insert(path.into(), current.into());
            }
        }
        Ok(())
    }

    fn queue_pin(
        &mut self,
        ctx: &PlanContext,
        db: &Records,
        path: PathBuf,
        text: Arc<str>,
    ) -> Result<()> {
        let unpinned = db
            .read(|conn| store::passages(conn, &repo(ctx, &path)?))?
            .iter()
            .any(|p| p.version.is_none());
        if unpinned {
            self.writes.insert(path, text);
        }
        Ok(())
    }

    pub(super) fn pin_writes(&mut self, ctx: &PlanContext, live: &Live) {
        let (Some(db), Some(versions)) = (Records::of(ctx), live.versions.get()) else {
            return;
        };
        if !self.initialized {
            match self.resume(ctx, live, &db) {
                Ok(()) => self.initialized = true,
                Err(_) => tracing::warn!("could not resume stored comment anchors"),
            }
        }
        self.writes.retain(|path, written| {
            let mut pin = || -> Result<bool> {
                let doc = repo(ctx, path)?;
                let Some(id) = versions.latest(path)? else {
                    return Ok(false);
                };
                let rows = db.read(|conn| store::passages(conn, &doc))?;
                if current_text(ctx, &doc)?.as_deref() != Some(written) {
                    return Ok(true);
                }
                if versions.text_at(path, &id)? != written.as_ref() {
                    return Ok(false);
                }
                db.write(|tx| store::pin(tx, &doc, &id.0, &rows))?;
                self.bases.remove(path);
                Ok(true)
            };
            match pin() {
                Ok(done) => !done,
                Err(_) => {
                    tracing::warn!("could not pin comment anchor version");
                    true
                }
            }
        });
    }
}

fn map(old: &str, new: &str, start: usize, end: usize) -> Placement {
    reanchor(
        &Anchor {
            start,
            end,
            quote: String::new(),
        },
        old,
        new,
    )
}

fn persist<'a>(
    db: &Records,
    changes: impl Iterator<Item = (&'a AnchorRow, Placement, bool)>,
) -> Result<BTreeSet<String>> {
    // Version lookups performed by the iterator also take the records lock.
    let updates: Vec<_> = changes
        .filter(|(row, p, touched)| {
            *touched
                || *p
                    != (Placement::Anchored {
                        start: row.start,
                        end: row.end,
                    })
        })
        .collect();
    db.write(|tx| {
        let mut threads = BTreeSet::new();
        for (row, placement, _) in updates {
            if store::save(tx, row, &placement)? {
                threads.insert(row.thread.clone());
            }
        }
        store::refresh(tx, &threads)?;
        anyhow::Ok(threads)
    })
}
