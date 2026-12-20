//! The planning server's shared services: one typed field each, reached through
//! `PlanContext::services()`. A service is set once per context; a second set is refused.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockWriteGuard};

use super::chat::background::state::Board;
use super::chat::lease::AuthoringLeases;
use super::chat::ChatState;
use super::collab::events::CollabEvents;
use super::commands::owner::Catalogue;
use super::concept::ConceptState;
use super::files::texts::TextStore;
use super::files::validate::ValidationCache;
use super::findings_sort::SortQueue;
use super::guidance::PlanGuidance;
use super::hosted::membership::MembershipHooks;
use super::live::Live;
use super::pressure::install::PressureRuns;
use super::pressure::options::PressureRunning;
use super::review::state::ReviewState;
use super::run::child::RunJobs;
use super::run::dashboard::Dashboard;
use super::search::SearchIndex;
use super::summaries::rebuilds::Rebuilds;
use super::trace::settle_queue::SettleQueue;
use super::web_fetch::WebFetchSettings;
use crate::plan_session::bridge::Bridge;

#[cfg(test)]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::BodyReadProbe;

/// A shared value that is set once. Lock poisoning is ignored: every write stores a whole `Arc`.
pub struct Slot<T: ?Sized>(RwLock<Option<Arc<T>>>);

impl<T: ?Sized> Slot<T> {
    /// An empty slot.
    pub fn new() -> Self {
        Slot(RwLock::new(None))
    }

    /// Store `value` unless one is already set. False, and no change, when one is.
    pub fn set(&self, value: Arc<T>) -> bool {
        let mut held = self.write();
        if held.is_some() {
            return false;
        }
        *held = Some(value);
        true
    }

    /// The value, once one is set.
    pub fn get(&self) -> Option<Arc<T>> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The value, set from `init` first when there is none. `init` runs under the write lock
    /// and must not touch this slot.
    pub fn get_or_init(&self, init: impl FnOnce() -> Arc<T>) -> Arc<T> {
        Arc::clone(self.write().get_or_insert_with(init))
    }

    #[cfg(test)]
    pub(crate) fn replace(&self, value: Arc<T>) {
        // Bound so that the earlier value drops after the lock is released.
        let _earlier = self.write().replace(value);
    }

    fn write(&self) -> RwLockWriteGuard<'_, Option<Arc<T>>> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }
}

// Written by hand: a derive would require `T: Default`, which a `dyn Trait` slot cannot meet.
impl<T: ?Sized> Default for Slot<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Sets a worker's stop flag when dropped.
pub(crate) struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Everything the planning server's modules share through one context.
///
/// Fields drop in declaration order, and the order matters: the two stop guards come first, so
/// a context dropped without `stop_workers` still stops the chat driver and the quota poller
/// before the bridge and the rebuild service are released.
pub struct Services {
    driver_stop: Slot<StopOnDrop>,
    poller_stop: Slot<StopOnDrop>,
    rebuilds: Slot<Rebuilds>,
    bridge: Slot<Bridge>,
    pressure_runs: Slot<PressureRuns>,
    settle_queue: Slot<SettleQueue>,
    sort_queue: Slot<SortQueue>,
    search: Slot<SearchIndex>,
    concept: Slot<ConceptState>,
    review: Slot<ReviewState>,
    guidance: Slot<PlanGuidance>,
    web_fetch: Slot<WebFetchSettings>,
    live: Slot<Live>,
    text_store: Slot<TextStore>,
    membership_hooks: Slot<MembershipHooks>,
    collab_events: Slot<CollabEvents>,
    run_jobs: Arc<RunJobs>,
    dashboard: Arc<Dashboard>,
    pressure_running: Arc<PressureRunning>,
    leases: Arc<AuthoringLeases>,
    catalogue: Arc<Catalogue>,
    board: Arc<Board>,
    chat_state: Arc<ChatState>,
    validation: Arc<ValidationCache>,
    install_claimed: AtomicBool,
    #[cfg(test)]
    kept: std::sync::Mutex<Vec<Arc<dyn std::any::Any + Send + Sync>>>,
}

impl Services {
    /// The services built with the context; every other slot is empty until its install.
    pub(crate) fn new() -> Self {
        Services {
            driver_stop: Slot::new(),
            poller_stop: Slot::new(),
            rebuilds: Slot::new(),
            bridge: Slot::new(),
            pressure_runs: Slot::new(),
            settle_queue: Slot::new(),
            sort_queue: Slot::new(),
            search: Slot::new(),
            concept: Slot::new(),
            review: Slot::new(),
            guidance: Slot::new(),
            web_fetch: Slot::new(),
            live: Slot::new(),
            text_store: Slot::new(),
            membership_hooks: Slot::new(),
            collab_events: Slot::new(),
            run_jobs: Arc::default(),
            dashboard: Arc::default(),
            pressure_running: Arc::default(),
            leases: Arc::default(),
            catalogue: Arc::new(Catalogue::new()),
            board: Arc::default(),
            chat_state: Arc::default(),
            validation: Arc::default(),
            install_claimed: AtomicBool::new(false),
            #[cfg(test)]
            kept: Default::default(),
        }
    }

    /// True for the first caller only. The installers start threads, subscriptions and shutdown
    /// hooks, which a refused set does not undo, so the whole install is gated here.
    pub(crate) fn begin_install(&self) -> bool {
        !self.install_claimed.swap(true, Ordering::SeqCst)
    }

    pub(crate) fn run_jobs(&self) -> &Arc<RunJobs> {
        &self.run_jobs
    }

    pub(in crate::plan_server) fn dashboard(&self) -> &Arc<Dashboard> {
        &self.dashboard
    }

    pub fn pressure_running(&self) -> &Arc<PressureRunning> {
        &self.pressure_running
    }

    pub fn leases(&self) -> &Arc<AuthoringLeases> {
        &self.leases
    }

    pub(crate) fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }

    pub(in crate::plan_server) fn board(&self) -> &Arc<Board> {
        &self.board
    }

    pub(in crate::plan_server) fn chat_state(&self) -> &Arc<ChatState> {
        &self.chat_state
    }

    pub fn validation(&self) -> &Arc<ValidationCache> {
        &self.validation
    }

    pub fn live(&self) -> Option<Arc<Live>> {
        self.live.get()
    }

    pub fn text_store(&self) -> Option<Arc<TextStore>> {
        self.text_store.get()
    }

    pub fn search(&self) -> Option<Arc<SearchIndex>> {
        self.search.get()
    }

    pub fn concept(&self) -> Option<Arc<ConceptState>> {
        self.concept.get()
    }

    pub(crate) fn review(&self) -> Option<Arc<ReviewState>> {
        self.review.get()
    }

    pub fn bridge(&self) -> Option<Arc<Bridge>> {
        self.bridge.get()
    }

    pub fn rebuilds(&self) -> Option<Arc<Rebuilds>> {
        self.rebuilds.get()
    }

    pub fn pressure_runs(&self) -> Option<Arc<PressureRuns>> {
        self.pressure_runs.get()
    }

    pub(in crate::plan_server) fn settle_queue(&self) -> Option<Arc<SettleQueue>> {
        self.settle_queue.get()
    }

    pub(in crate::plan_server) fn sort_queue(&self) -> Option<Arc<SortQueue>> {
        self.sort_queue.get()
    }

    pub(crate) fn guidance(&self) -> Option<Arc<PlanGuidance>> {
        self.guidance.get()
    }

    // A refused stop flag is dropped inside its guard, which sets it: the duplicate worker
    // stops and the first one keeps running.
    pub(crate) fn set_driver_stop(&self, stop: Arc<AtomicBool>) -> bool {
        set_once(&self.driver_stop, Arc::new(StopOnDrop(stop)), "driver_stop")
    }

    pub(crate) fn set_poller_stop(&self, stop: Arc<AtomicBool>) -> bool {
        set_once(&self.poller_stop, Arc::new(StopOnDrop(stop)), "poller_stop")
    }

    pub(crate) fn set_live(&self, value: Arc<Live>) -> bool {
        set_once(&self.live, value, "live")
    }

    pub(crate) fn set_text_store(&self, value: Arc<TextStore>) -> bool {
        set_once(&self.text_store, value, "text_store")
    }

    pub(crate) fn set_search(&self, value: Arc<SearchIndex>) -> bool {
        set_once(&self.search, value, "search")
    }

    pub(crate) fn set_concept(&self, value: Arc<ConceptState>) -> bool {
        set_once(&self.concept, value, "concept")
    }

    pub(crate) fn set_review(&self, value: Arc<ReviewState>) -> bool {
        set_once(&self.review, value, "review")
    }

    pub(crate) fn set_bridge(&self, value: Arc<Bridge>) -> bool {
        set_once(&self.bridge, value, "bridge")
    }

    pub(crate) fn set_rebuilds(&self, value: Arc<Rebuilds>) -> bool {
        set_once(&self.rebuilds, value, "rebuilds")
    }

    pub(crate) fn set_pressure_runs(&self, value: Arc<PressureRuns>) -> bool {
        set_once(&self.pressure_runs, value, "pressure_runs")
    }

    pub(in crate::plan_server) fn set_settle_queue(&self, value: Arc<SettleQueue>) -> bool {
        set_once(&self.settle_queue, value, "settle_queue")
    }

    pub(in crate::plan_server) fn set_sort_queue(&self, value: Arc<SortQueue>) -> bool {
        set_once(&self.sort_queue, value, "sort_queue")
    }

    pub(crate) fn set_guidance(&self, value: Arc<PlanGuidance>) -> bool {
        set_once(&self.guidance, value, "guidance")
    }

    /// The role and level hooks; the first caller creates the empty lists.
    pub(crate) fn membership_hooks(&self) -> Arc<MembershipHooks> {
        self.membership_hooks.get_or_init(Arc::default)
    }

    pub(crate) fn collab_events(&self) -> Arc<CollabEvents> {
        self.collab_events.get_or_init(Arc::default)
    }

    /// The web fetch settings, built from `init` when none are set yet.
    pub(crate) fn web_fetch_or_init(
        &self,
        init: impl FnOnce() -> Arc<WebFetchSettings>,
    ) -> Arc<WebFetchSettings> {
        self.web_fetch.get_or_init(init)
    }
}

/// [`Slot::set`], logging a refusal under the service's `name`.
fn set_once<T: ?Sized>(slot: &Slot<T>, value: Arc<T>, name: &str) -> bool {
    let stored = slot.set(value);
    if !stored {
        tracing::warn!("{name} is already installed; the first one stays");
    }
    stored
}
