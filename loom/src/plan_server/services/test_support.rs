//! What only tests do with the services: build a context, swap a service, hold a value.

use std::any::Any;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex, PoisonError};

use super::Services;
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::summaries::rebuilds::Rebuilds;
use crate::planning::watch::OwnWrites;

impl PlanContext {
    /// A loaded, writable context over `root` with no module installed.
    pub(crate) fn for_test(root: &Path) -> Arc<PlanContext> {
        let context = PlanContext::new(
            root.to_path_buf(),
            ReadOnly::from_problems(Vec::new()),
            BindInfo::new(SocketAddr::from(([127, 0, 0, 1], 0)), "t"),
            OwnWrites::default(),
        )
        .expect("test context");
        Arc::new(context)
    }

    /// Run every shutdown drain and return the line naming the hooks it waits on, so a test can
    /// count registrations.
    pub(crate) fn drain_hooks(&self) -> String {
        let (sent, lines) = mpsc::channel();
        let report = move |line: &str| {
            let _ = sent.send(line.to_owned());
        };
        let drained = self.shutdown().begin(report).join();
        drained.expect("shutdown drains");
        lines.try_iter().next().unwrap_or_default()
    }
}

/// Kept in the services by a test to learn when a request's body read begins.
pub(crate) struct BodyReadProbe(pub(crate) Mutex<mpsc::Sender<()>>);

impl PlanContext {
    /// Tell the test's `BodyReadProbe`, if it kept one, that a body read is starting.
    pub(crate) fn body_read_began(&self) {
        if let Some(probe) = self.services().kept::<BodyReadProbe>() {
            let _ = probe
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .send(());
        }
    }
}

impl Services {
    /// Put `rebuilds` in place of whatever is installed.
    pub(crate) fn replace_rebuilds(&self, rebuilds: Arc<Rebuilds>) {
        self.rebuilds.replace(rebuilds);
    }

    /// Hold `value` for as long as the context lives.
    pub(crate) fn keep<T: Any + Send + Sync>(&self, value: Arc<T>) {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(value);
    }

    /// The first value of type `T` given to `keep`.
    pub(crate) fn kept<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find_map(|value| Arc::clone(value).downcast::<T>().ok())
    }
}
