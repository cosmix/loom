use crate::host_verify::store_fs;
use crate::models::stage::Implementer;
use crate::units::queue::with_lock;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitTotal {
    pub secs: u64,
    pub count: u64,
}
/// Why a ready worker waited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitReason {
    WorkingLimit,
    Ceiling,
}
/// Why a unit started on another provider than its lane's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftReason {
    LeadingSignal,
    NoRoom,
    LaneUnavailable,
}
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderWaits {
    pub behind_limit: WaitTotal,
    pub behind_ceiling: WaitTotal,
    /// Units that left this provider, by reason.
    pub shifted_leading: u64,
    pub shifted_no_room: u64,
    pub shifted_unavailable: u64,
}
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waits {
    /// The plan these totals belong to; totals of another plan are discarded on load.
    pub plan_id: String,
    pub stages: WaitTotal,
    pub claude: ProviderWaits,
    pub codex: ProviderWaits,
    pub agy: ProviderWaits,
}
/// `plan_id` is everywhere the `[plan]` table's `plan_id` of the work directory's
/// config.toml, the id the daemon holds as `config.plan_id`; never the run id
/// `plan_stats::identity` builds from it.
pub fn load(work_dir: &Path, plan_id: &str) -> Result<Waits> {
    let record: Option<Waits> =
        store_fs::read_json(work_dir, Path::new("units/waits.json"), 65536)?;
    Ok(record
        .filter(|w| w.plan_id == plan_id)
        .unwrap_or_else(|| Waits {
            plan_id: plan_id.to_owned(),
            ..Default::default()
        }))
}
fn of_mut(w: &mut Waits, p: Implementer) -> &mut ProviderWaits {
    match p {
        Implementer::Claude => &mut w.claude,
        Implementer::Codex => &mut w.codex,
        Implementer::Agy => &mut w.agy,
    }
}
fn update(work_dir: &Path, plan_id: &str, f: impl FnOnce(&mut Waits)) -> Result<()> {
    with_lock(work_dir, Path::new("units/waits.lock"), |root| {
        let mut w = load(work_dir, plan_id)?;
        f(&mut w);
        store_fs::create_dirs(root, Path::new("units"))?;
        store_fs::replace_file(
            root,
            Path::new("units/waits.json"),
            &serde_json::to_vec(&w)?,
        )
    })
}
fn add(t: &mut WaitTotal, secs: u64) {
    t.secs += secs;
    t.count += 1;
}
pub fn note_stage_wait(work_dir: &Path, plan_id: &str, secs: u64) -> Result<()> {
    update(work_dir, plan_id, |w| add(&mut w.stages, secs))
}
pub fn note_worker_wait(
    work_dir: &Path,
    plan_id: &str,
    provider: Implementer,
    reason: WaitReason,
    secs: u64,
) -> Result<()> {
    update(work_dir, plan_id, |w| {
        let p = of_mut(w, provider);
        add(
            match reason {
                WaitReason::WorkingLimit => &mut p.behind_limit,
                WaitReason::Ceiling => &mut p.behind_ceiling,
            },
            secs,
        );
    })
}
pub fn note_shift(
    work_dir: &Path,
    plan_id: &str,
    from: Implementer,
    reason: ShiftReason,
) -> Result<()> {
    update(work_dir, plan_id, |w| {
        let p = of_mut(w, from);
        *match reason {
            ShiftReason::LeadingSignal => &mut p.shifted_leading,
            ShiftReason::NoRoom => &mut p.shifted_no_room,
            ShiftReason::LaneUnavailable => &mut p.shifted_unavailable,
        } += 1;
    })
}
#[cfg(test)]
#[path = "waits_tests.rs"]
mod tests;
