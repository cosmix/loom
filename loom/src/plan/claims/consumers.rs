//! Consumers of changed symbols that no unit owns (P4, P5).

use std::collections::HashSet;

use anyhow::Result;

use super::paths::owned_by;
use super::symbols::{checked, common_symbol, counted, segments, HolderCache};
use super::{ClaimKind, ClaimWarning, ConsumerReport, StageUnits, TreeView};

fn warning_reasons(sym: &str, paths: &[String]) -> Vec<String> {
    if paths.len() > 50 {
        return vec![format!(
            "{} files hold {sym} and no unit owns them, e.g. {}",
            paths.len(),
            paths[..5].join(", ")
        )];
    }
    paths
        .iter()
        .map(|path| format!("{path} holds {sym}; no unit owns it and no waive lists it"))
        .collect()
}

fn qualifying_note(stage: &str, unit: &str, sym: &str) -> String {
    format!(
        "{stage}/{unit}: '{sym}' is too common to check; qualify it with its type, module or package (Type::{sym}, module.{sym}, pkg/{sym})"
    )
}

fn covered_paths(plan: &[StageUnits<'_>]) -> Vec<String> {
    let owns = plan
        .iter()
        .flat_map(|stage| stage.units)
        .flat_map(|unit| &unit.owns);
    let waived = plan
        .iter()
        .flat_map(|stage| stage.waive)
        .map(|waive| &waive.path);
    owns.chain(waived).cloned().collect()
}

pub(super) fn consumers(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    excluded: &[String],
) -> Result<ConsumerReport> {
    let cache = HolderCache::new(tree);
    let covered = covered_paths(plan);
    let mut report = ConsumerReport::default();
    let mut noted = HashSet::new();
    for stage in checked(plan, only_stage) {
        for unit in stage.units {
            for sym in unit.changes.iter().chain(&unit.creates) {
                if common_symbol(&segments(sym)) && noted.insert((stage.stage_id, &unit.id, sym)) {
                    report
                        .notes
                        .push(qualifying_note(stage.stage_id, &unit.id, sym));
                }
            }
            for sym in &unit.changes {
                if common_symbol(&segments(sym)) {
                    continue;
                }
                let mut files = counted(cache.get(sym)?, excluded, plan);
                files.retain(|file| !owned_by(file, &covered));
                report
                    .warnings
                    .extend(
                        warning_reasons(sym, &files)
                            .into_iter()
                            .map(|reason| ClaimWarning {
                                kind: ClaimKind::Consumer,
                                stage_id: stage.stage_id.to_string(),
                                unit_id: unit.id.clone(),
                                claim: sym.clone(),
                                reason,
                            }),
                    );
            }
        }
    }
    Ok(report)
}
