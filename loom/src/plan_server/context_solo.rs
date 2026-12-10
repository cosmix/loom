//! The solo planner's chat store, and the store chats live in whatever the mode.

use std::sync::Arc;

use anyhow::{ensure, Context, Result};

use super::context::PlanContext;
use super::records::{solo, Records};

impl PlanContext {
    /// Solo only: opens the solo store and keeps it. An error on a hosted context or a second call.
    pub(crate) fn open_solo_records(&self) -> Result<()> {
        ensure!(!self.is_hosted(), "a hosted planner has no solo chat store");
        ensure!(
            self.solo_records.get().is_none(),
            "the solo chat store is already open"
        );
        let records = solo::open(&self.runtime().dir).context("open the solo chat store")?;
        ensure!(
            self.solo_records.set(Arc::new(records)).is_ok(),
            "the solo chat store is already open"
        );
        Ok(())
    }

    /// The store chats live in: the hosted store on a hosted planner, the solo store on a solo one.
    pub(crate) fn chat_records(&self) -> Option<Arc<Records>> {
        Records::of(self).or_else(|| self.solo_records.get().cloned())
    }
}
