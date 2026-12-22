//! Concurrent execution of narrowed reruns beside whole runs for a standard
//! stage, preserving deterministic outcome order.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::Result;

use super::super::child_progress::Progress;
use super::super::results::{CheckPlan, RunClass};
use super::{apply_by_name, run_by_name, run_whole, ByName, GateJob, GatePlan};
use crate::verify::criteria::slots;

/// Run whole criteria and narrowed reruns concurrently, recording outcomes as
/// executed criteria in criterion order, then narrowed ones in criterion order,
/// then any declined reruns executed whole in criterion order.
pub(super) fn run(
    plan: &mut GatePlan,
    job: &GateJob<'_>,
    progress: &Progress,
    whole: BTreeSet<usize>,
) -> Result<()> {
    let items: Vec<(usize, usize, &[String])> = plan
        .selected
        .iter()
        .enumerate()
        .filter_map(|(fact_pos, &index)| match &plan.plans[index] {
            CheckPlan::RunFailed(names) => Some((fact_pos, index, names.as_slice())),
            CheckPlan::Hold(_) | CheckPlan::Run => None,
        })
        .collect();
    let class = plan.class;
    if items.is_empty() {
        return run_whole(class, job, whole);
    }
    let (whole_result, outcomes) = run_narrowed_beside_whole(class, job, whole, &items);
    whole_result?;
    let positions: Vec<(usize, usize)> = items
        .into_iter()
        .map(|(fact_pos, index, _)| (fact_pos, index))
        .collect();
    let mut declined = BTreeSet::new();
    for ((fact_pos, index), by_name) in positions.into_iter().zip(outcomes) {
        if let Some(by_name) = by_name {
            apply_by_name(job, progress, index, &mut plan.facts[fact_pos], by_name);
        } else {
            declined.insert(index);
        }
    }
    run_whole(class, job, declined)
}

fn run_narrowed_beside_whole(
    class: RunClass,
    job: &GateJob<'_>,
    whole: BTreeSet<usize>,
    items: &[(usize, usize, &[String])],
) -> (Result<()>, Vec<Option<ByName>>) {
    let ceiling = slots::ceiling_now().unwrap_or(1).max(1);
    let workers = items.len().min(ceiling);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let next = &next;
                slots::scoped(scope, move || {
                    let mut local = Vec::new();
                    loop {
                        let slot = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(_, index, names)) = items.get(slot) else {
                            break;
                        };
                        local.push((slot, run_by_name(job, index, names)));
                    }
                    local
                })
            })
            .collect();
        let whole_result = run_whole(class, job, whole);
        let mut outcomes: Vec<Option<ByName>> = (0..items.len()).map(|_| None).collect();
        for handle in handles {
            match handle.join() {
                Ok(local) => {
                    for (slot, result) in local {
                        outcomes[slot] = result;
                    }
                }
                Err(payload) => std::panic::resume_unwind(payload),
            }
        }
        (whole_result, outcomes)
    })
}
