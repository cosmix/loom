//! The real [`SortSpawner`]: a sort is a Claude session on the session bridge, and the server
//! applies the result it leaves. `plan.summary_backend` does not choose the backend here.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use anyhow::{bail, Context};

use super::{SortFinish, SortMode, SortSpawner};
use crate::plan_server::context::PlanContext;
use crate::plan_server::lifecycle::{line, safe};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::bridge::{Bridge, EndCause, EndMode, GuidanceFn, StartRequest};
use crate::plan_session::kind::{sort_result, sort_result_dir, SessionKind};
use crate::planning::discover::read_doc;
use crate::planning::findings::apply::SubmittedBatch;
use crate::planning::findings::ledger_path;
use crate::planning::findings::write::{apply_result_file, UnreadableResult};
use crate::planning::guidance::{render_session_guidance, GuidanceModels, SessionGuidanceKind};

/// Starts sorts through the context's session bridge.
pub(super) struct RealSortSpawner {
    ctx: Weak<PlanContext>,
    /// The feature and submitted batch of each session whose result is not applied yet.
    started: Mutex<HashMap<String, (String, SubmittedBatch)>>,
}

impl RealSortSpawner {
    pub(super) fn new(ctx: &Arc<PlanContext>) -> Self {
        Self {
            ctx: Arc::downgrade(ctx),
            started: Mutex::default(),
        }
    }

    /// Keep what `finish` needs to apply `session`'s result.
    pub(super) fn remember(&self, session: &str, feature: &str, batch: SubmittedBatch) {
        let entry = (feature.to_owned(), batch);
        self.lock().insert(session.to_owned(), entry);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, (String, SubmittedBatch)>> {
        self.started.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn parts(&self) -> anyhow::Result<(Arc<PlanContext>, Arc<Bridge>)> {
        let ctx = self.ctx.upgrade().context("the planning server is gone")?;
        let bridge = ctx.services().bridge();
        let bridge = bridge.context("the planning server runs no session bridge")?;
        Ok((ctx, bridge))
    }
}

impl SortSpawner for RealSortSpawner {
    fn start_sort(&self, feature: &str, ids: &[String], mode: SortMode) -> anyhow::Result<String> {
        let (ctx, bridge) = self.parts()?;
        if ctx.is_stopping() {
            bail!("loom plan is stopping; no new findings sort starts");
        }
        let batch = submitted(&ctx, feature, ids, mode)?;
        // The bridge's error keeps its type: the queue waits on `Busy`.
        let session = bridge
            .start_session(request(&ctx, feature, ids, mode))
            .map_err(anyhow::Error::new)?;
        self.remember(&session, feature, batch);
        Ok(session)
    }

    fn stop(&self, session: &str) {
        let stopped = self.parts().and_then(|(_, bridge)| {
            bridge
                .end(session, EndMode::Teardown, EndCause::Caller)
                .map_err(anyhow::Error::from)
        });
        if let Err(error) = stopped {
            line(&format!(
                "findings sort: cannot stop session {}: {}",
                safe(session),
                safe(&format!("{error:#}"))
            ));
        }
    }

    /// The queue logs a result it could not apply, so it is not logged here. The session's
    /// result directory goes with it: a result is applied once or never.
    fn finish(&self, session: &str) -> SortFinish {
        let entry = self.lock().remove(session);
        let (Some((feature, batch)), Some(ctx)) = (entry, self.ctx.upgrade()) else {
            return SortFinish::NoResult;
        };
        let runtime = &ctx.runtime().dir;
        let result = sort_result(runtime, session);
        let applied = apply_result_file(ctx.root(), &feature, &result, &batch);
        remove_results(&sort_result_dir(runtime, session));
        match applied {
            Ok(None) => SortFinish::NoResult,
            Ok(Some(outcome)) => SortFinish::Applied {
                applied: outcome.applied,
                refused: outcome.refused.len(),
            },
            Err(error) if error.downcast_ref::<UnreadableResult>().is_some() => {
                SortFinish::Malformed(format!("{error:#}"))
            }
            Err(error) => SortFinish::Unapplied(format!("{error:#}")),
        }
    }

    fn changed(&self, feature: &str) {
        if let Some(ctx) = self.ctx.upgrade() {
            let feature = feature.to_owned();
            ctx.hub().broadcast(&PlanMessage::TraceChanged { feature });
        }
    }
}

/// Remove `dir`, a sort's result directory or all of them, without following a symlink there.
/// A failure is logged: a result left behind is never applied, since only a session the server
/// started and remembers has its result read.
pub(super) fn remove_results(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => line(&format!(
            "findings sort: cannot remove {}: {}",
            safe(&dir.display().to_string()),
            safe(&error.to_string())
        )),
    }
}

/// The entries `ids` names, as they read when the session starts.
pub(super) fn submitted(
    ctx: &PlanContext,
    feature: &str,
    ids: &[String],
    mode: SortMode,
) -> anyhow::Result<SubmittedBatch> {
    let rel = ledger_path(feature, &ctx.docs_root()?);
    let text = read_doc(ctx.root(), &rel)?;
    Ok(match mode {
        SortMode::Unsorted => SubmittedBatch::of(&text, ids),
        SortMode::Recheck => SubmittedBatch::for_recheck(&text, ids),
    })
}

/// A sort has no chat: the feature reaches the session through its guidance alone.
fn request(ctx: &PlanContext, feature: &str, ids: &[String], mode: SortMode) -> StartRequest {
    let project = ctx.project().clone();
    let runtime = ctx.runtime().clone();
    let root = ctx.root().to_path_buf();
    let kind = SessionGuidanceKind::FindingsSort {
        feature: feature.to_owned(),
        ids: ids.to_vec(),
        mode,
    };
    let guidance: GuidanceFn = Box::new(move |dir| {
        let models = GuidanceModels::load(&root)?;
        render_session_guidance(&kind, &project, &runtime, dir, &models, None).map(Into::into)
    });
    StartRequest {
        kind: SessionKind::FindingsSort,
        guidance,
        opening_origin: None,
        offer: None,
        feature: None,
        plan: None,
        extra_env: Vec::new(),
    }
}
