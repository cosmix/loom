pub mod answers;
pub mod candidates;
#[cfg(test)]
mod contract_tests;
pub mod panel;
pub mod records;
pub mod requests;
mod routes;
pub mod settle;
pub mod state;

pub use routes::routes;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Weak};
use std::time::Duration;

use anyhow::{ensure, Result};

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{denied_text, Action, FeatureRole, Target};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::hosted::membership::{
    self, MembershipChange, MembershipChangeKind, RoleSubject,
};
use crate::plan_server::live::docs::LiveEvent;
use crate::plan_server::records::Records;

use self::records::RequestRow;

fn require(ctx: &PlanContext, person: &Person, feature: &str, action: Action) -> Result<()> {
    ensure!(ctx.is_hosted(), "Reviews require hosted mode.");
    ctx.access()
        .require_for_id(person, Some(feature), action, false)
        .map_err(|why| anyhow::anyhow!(denied_text(&why)))
}

enum Work {
    Membership(MembershipChange),
    Version(PathBuf),
}

pub fn install(ctx: &Arc<PlanContext>) {
    if !ctx.is_hosted() {
        return;
    }
    const WORKER: &str = "loom-plan-reviews";
    let (send, receive) = mpsc::channel();
    let weak = Arc::downgrade(ctx);
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let versions = send.clone();
    let worker = std::thread::Builder::new()
        .name(WORKER.into())
        .spawn(move || run(weak, versions, receive, stopping));
    match worker {
        Ok(handle) => ctx.own_worker(WORKER, handle, Some(stop)),
        Err(error) => {
            tracing::error!(%error, "Could not start reviews worker.");
            return;
        }
    }
    membership::on_change(
        ctx,
        Box::new(move |_, change| {
            if change.kind == MembershipChangeKind::RoleChanged
                && change.role == FeatureRole::Viewer
            {
                let _ = send.send(Work::Membership(change.clone()));
            }
        }),
    );
}

fn run(
    weak: Weak<PlanContext>,
    versions: mpsc::Sender<Work>,
    receive: mpsc::Receiver<Work>,
    stop: Arc<AtomicBool>,
) {
    // install_all installs live last. Membership changes queue while the slot is empty.
    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let Some(ctx) = weak.upgrade() else { return };
        if let Some(live) = ctx.services().live() {
            live.events.subscribe(Box::new(move |event| {
                if let LiveEvent::VersionPublished { path } = event {
                    let _ = versions.send(Work::Version(path.clone()));
                }
            }));
            break;
        }
        drop(ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    while !stop.load(Ordering::Acquire) {
        match receive.recv_timeout(Duration::from_millis(100)) {
            Ok(work) => {
                let Some(ctx) = weak.upgrade() else { break };
                let result = match work {
                    Work::Membership(change) => requests::membership_changed(&ctx, &change),
                    Work::Version(path) => refresh_panels(&ctx, &path),
                };
                if let Err(error) = result {
                    tracing::warn!(%error, "Could not update reviews.");
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) if weak.strong_count() > 0 => {}
            Err(_) => break,
        }
    }
}

fn refresh_panels(ctx: &PlanContext, path: &Path) -> Result<()> {
    let docs_root = ctx.docs_root()?;
    let repo_path = docs_root.path().join(path);
    let Target::Feature(feature) = Target::of_doc(&repo_path, &docs_root) else {
        return Ok(());
    };
    let Some(store) = Records::of(ctx) else {
        return Ok(());
    };
    for path in store.read(|conn| records::reviewed_paths(conn, &feature))? {
        // Rows can outlive a removed document or one no longer eligible for review.
        let Ok(doc) = panel::ReviewDocument::load(ctx, &path) else {
            continue;
        };
        if doc.paths.contains(&repo_path) {
            if let Err(error) = panel::publish_panel(ctx, &doc) {
                tracing::warn!(%error, doc = path, "Could not refresh review panel.");
            }
        }
    }
    Ok(())
}

/// Select requests to check for withdrawal. The worker rechecks each reviewer's
/// effective role and limits the write to pending requests.
pub fn withdraw_on_change(change: &MembershipChange, requests: &[RequestRow]) -> Vec<String> {
    if change.kind != MembershipChangeKind::RoleChanged || change.role != FeatureRole::Viewer {
        return Vec::new();
    }
    requests
        .iter()
        .filter(|row| row.feature == change.feature && row.withdrawn_at.is_none())
        .filter(|row| match &change.subject {
            RoleSubject::Person(person) => &row.reviewer == person,
            RoleSubject::Group(_) => true,
        })
        .map(|row| row.id.clone())
        .collect()
}
