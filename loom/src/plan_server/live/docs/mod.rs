mod apply;
mod authorship;
mod awareness;
mod delivery;
pub mod disk_io;
mod disk_merge;
pub mod events;
mod offline;
mod outbound;
mod registry;
mod seams;
mod sync;
mod sync_update;
mod types;

pub use delivery::SubId;
pub use disk_merge::Merged;
pub use events::LiveEvents;
pub use outbound::{Sent, Taps};
pub use seams::WriteTake;
pub use types::{
    AuthorSpan, EditBatch, FrameOutcome, HunkText, LineBreak, LiveEvent, Opened, Peer, Refusal,
    SaveAs, WriteOutcome, WriteReason,
};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Instant;

use crate::fs::docs_root::docs_root_for;
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::{doc, texts::TextStore};
use crate::plan_server::hosted::access::{Action, FeatureRole, Target};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::presence::colours::{hue_of, Colour};
use crate::plan_server::live::{author::Author, merge};
use crate::planning::sections::normalized_hash;
use outbound::Outbound;
use yrs::{GetString, ReadTxn, Transact};

pub trait DocWriter: Send + Sync {
    fn edited(&self, path: &Path);
    fn write_now(&self, path: &Path, reason: WriteReason) -> WriteOutcome;
    fn last_close(&self, path: &Path) -> bool;
    fn forget(&self, _path: &Path) {}
}

pub type Roles = Arc<dyn Fn(&PersonId, &Path) -> Option<FeatureRole> + Send + Sync>;
type PathCheck = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

struct Subscriber {
    peer: Peer,
    channel: u16,
    editing_permitted: Arc<AtomicBool>,
    ready: bool,
    client: Option<u64>,
    display_name: String,
}

struct CursorOwner {
    peer: Peer,
    channel: u16,
    away: bool,
    clock: u32,
    present: bool,
}

struct Entry {
    doc: yrs::Doc,
    replica: Option<yrs::Doc>,
    incarnation: String,
    base: merge::Base,
    base_gen: u64,
    synced_hash: String,
    line_break: LineBreak,
    spans: Vec<AuthorSpan>,
    subscribers: Vec<Subscriber>,
    dirty: bool,
    removed: bool,
    closing: bool,
    writing: bool,
    seq: u64,
    last_edit: Instant,
}

impl Entry {
    fn new(text: &str, line_break: LineBreak) -> Self {
        let doc = merge::new_doc(text);
        Self {
            base: merge::Base::capture(&doc),
            doc,
            replica: None,
            incarnation: uuid::Uuid::new_v4().to_string(),
            base_gen: 0,
            synced_hash: disk_io::revision(text),
            line_break,
            spans: vec![AuthorSpan {
                len: text.len(),
                author: Author::Repository,
            }],
            subscribers: Vec::new(),
            dirty: false,
            removed: false,
            closing: false,
            writing: false,
            seq: 0,
            last_edit: Instant::now(),
        }
    }

    fn text(&self) -> String {
        let txn = self.doc.transact();
        txn.get_text("text")
            .map(|text| text.get_string(&txn))
            .unwrap_or_default()
    }

    fn recipients(&self) -> Vec<(ConnId, u16)> {
        self.subscribers
            .iter()
            .filter(|s| s.ready)
            .map(|s| (s.peer.conn, s.channel))
            .collect()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct LiveDocs {
    root: PathBuf,
    roles: Roles,
    // These two predicates receive syntax-checked, repo-relative paths.
    discovered: PathCheck,
    editable: PathCheck,
    outbound: Outbound,
    events: Arc<LiveEvents>,
    store: Option<Arc<TextStore>>,
    registry: RwLock<registry::Registry>,
    slots: Mutex<HashMap<PathBuf, Arc<delivery::PathSlot>>>,
    listeners: delivery::Listeners,
    next_channels: Mutex<HashMap<ConnId, u32>>,
    written_hashes: Mutex<HashMap<PathBuf, String>>,
    awareness: Mutex<HashMap<PathBuf, HashMap<u64, CursorOwner>>>,
    colours: Mutex<awareness::ColourSource>,
    acks: outbound::AckQueue,
    writer: RwLock<Option<Arc<dyn DocWriter>>>,
}

impl LiveDocs {
    pub fn new(ctx: &Arc<PlanContext>, events: Arc<LiveEvents>) -> Self {
        let access = Arc::downgrade(ctx);
        let discovery = access.clone();
        let locks = access.clone();
        let roles = Arc::new(move |person: &PersonId, path: &Path| {
            let ctx = access.upgrade()?;
            let docs_root = ctx.docs_root().ok()?;
            let target = Target::of_doc(&docs_root.path().join(path), &docs_root);
            let access = ctx.access();
            access
                .require_id(person, &target, Action::ReadDocuments, false)
                .ok()?;
            Some(
                if access
                    .require_id(person, &target, Action::EditDocuments, false)
                    .is_ok()
                {
                    FeatureRole::Editor
                } else {
                    FeatureRole::Viewer
                },
            )
        });
        Self::with_dependencies(
            ctx.root(),
            roles,
            Arc::new(move |rel| {
                discovery
                    .upgrade()
                    .is_some_and(|c| doc::discovered(&c, rel).is_ok())
            }),
            Arc::new(move |rel| {
                locks
                    .upgrade()
                    .is_some_and(|c| doc::editable(&c.project(), rel))
            }),
            Outbound::Hub(Arc::downgrade(ctx)),
            events,
            ctx.services().text_store(),
        )
    }

    fn with_dependencies(
        root: &Path,
        roles: Roles,
        discovered: PathCheck,
        editable: PathCheck,
        outbound: Outbound,
        events: Arc<LiveEvents>,
        store: Option<Arc<TextStore>>,
    ) -> Self {
        Self {
            root: root.into(),
            roles,
            discovered,
            editable,
            outbound,
            events,
            store,
            registry: RwLock::default(),
            slots: Mutex::default(),
            listeners: Default::default(),
            next_channels: Mutex::default(),
            written_hashes: Mutex::default(),
            writer: RwLock::default(),
            awareness: Mutex::default(),
            colours: Mutex::new(Arc::new(|_, person| Colour::at_default(hue_of(&person.0)))),
            acks: Default::default(),
        }
    }

    pub fn for_tests(root: &Path, roles: Roles) -> Arc<Self> {
        Self::tapped_for_tests(root, roles).0
    }

    pub fn tapped_for_tests(root: &Path, roles: Roles) -> (Arc<Self>, Arc<Taps>) {
        use crate::planning::{discover::discover, project::Project};
        let events = Arc::new(LiveEvents::default());
        let taps = Arc::new(Taps::default());
        let logger = taps.clone();
        events.subscribe(Box::new(move |e| logger.record(e)));
        let tree = root.to_path_buf();
        let locks = tree.clone();
        let docs = Self::with_dependencies(
            root,
            roles,
            Arc::new(move |rel| discover(&tree).is_ok_and(|docs| docs.get(rel).is_some())),
            Arc::new(move |rel| {
                Target::of_stored_doc(rel) != Target::ProjectWide
                    && Project::load(&locks).is_ok_and(|project| doc::editable(&project, rel))
            }),
            Outbound::Tapped(taps.clone()),
            events,
            None,
        );
        (Arc::new(docs), taps)
    }

    pub fn set_writer(&self, writer: Arc<dyn DocWriter>) {
        *self.writer.write().unwrap_or_else(PoisonError::into_inner) = Some(writer);
    }

    /// The access target of the document at `path`, relative to the docs root. A docs root that
    /// cannot be resolved leaves the path project-wide, which only an administrator reaches.
    pub(super) fn target_of(&self, path: &Path) -> Target {
        match docs_root_for(&self.root) {
            Ok(docs_root) => Target::of_doc(&docs_root.path().join(path), &docs_root),
            Err(_) => Target::ProjectWide,
        }
    }

    /// The repository-relative path of the document at `path`, relative to the docs root.
    pub(super) fn repo_path(&self, path: &Path) -> Option<PathBuf> {
        docs_root_for(&self.root)
            .ok()
            .map(|docs_root| docs_root.path().join(path))
    }

    pub fn is_written_hash(&self, path: &Path, hash: &str) -> bool {
        let slot = lock(&self.slots).get(path).cloned();
        let _reservation = slot.as_ref().map(|slot| lock(&slot.reservation));
        lock(&self.written_hashes)
            .get(path)
            .is_some_and(|saved| saved == hash)
    }

    pub(in crate::plan_server::live) fn subscriptions(
        &self,
    ) -> Vec<(Target, Peer, Arc<AtomicBool>)> {
        let registry = self.registry();
        let mut subscriptions = Vec::new();
        for (path, entry) in registry.entries.iter() {
            let target = self.target_of(path);
            for sub in &lock(entry).subscribers {
                subscriptions.push((
                    target.clone(),
                    sub.peer.clone(),
                    sub.editing_permitted.clone(),
                ));
            }
        }
        subscriptions
    }
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;
