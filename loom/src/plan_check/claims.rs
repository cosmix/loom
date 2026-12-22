//! Claim checks of a plan's units inside `loom plan verify` (P6).

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::models::dispute::strip_control;
use crate::plan::claims::{
    resolve_claims, unowned_consumers, ClaimFailure, ClaimKind, ClaimText, ClaimWarning, GitTree,
    StageUnits, TreeView,
};
use crate::plan::inputs::collect_inputs_with_text;
use crate::plan::regenerated::from_root;
use crate::plan::schema::{LoomConfig, StageDefinition, UnitSpec, WaivedPath};
use crate::verify::contracts::normalize;

use super::report::VerifyError;

const MAX_CLAIM_TEXT_BYTES: u64 = 1_048_576; // 1 MiB

/// What the claim checks found, one list per place in the report.
#[derive(Debug, Default)]
pub(crate) struct ClaimFindings {
    pub errors: Vec<VerifyError>,
    pub consumers: Vec<String>,
    pub notes: Vec<String>,
}

struct PreparedStage<'a> {
    stage_id: &'a str,
    units: Vec<UnitSpec>,
    waive: Vec<WaivedPath>,
    exempt_paths: Vec<String>,
}

pub(crate) fn claim_findings(
    root: Option<&Path>,
    plan_path: &Path,
    plan_text: &str,
    config: &LoomConfig,
) -> ClaimFindings {
    if !config.stages.iter().any(|stage| !stage.units.is_empty()) {
        return ClaimFindings::default();
    }
    let Some(root) = root else {
        return skipped("no repository root");
    };
    let tree = match open_tree(root) {
        Ok(tree) => tree,
        Err(reason) => return skipped(&reason),
    };
    let mut findings = ClaimFindings::default();
    let (plan_source, texts) =
        match collect_claim_texts(root, plan_path, plan_text, &mut findings.notes) {
            Ok(collected) => collected,
            Err(reason) => return skipped(&reason),
        };
    let prepared = prepare_stages(config);
    let stages = as_stage_units(&prepared);
    let excluded: Vec<String> = texts.iter().map(|entry| entry.source.clone()).collect();
    run_claim_checks(
        &tree,
        &stages,
        &texts,
        &excluded,
        &plan_source,
        &mut findings,
    );
    findings
}

fn skip_note(reason: &str) -> String {
    format!("claim checks skipped: {}", strip_control(reason, &[]))
}

fn skipped(reason: &str) -> ClaimFindings {
    ClaimFindings {
        notes: vec![skip_note(reason)],
        ..ClaimFindings::default()
    }
}

fn open_tree(root: &Path) -> std::result::Result<GitTree, String> {
    let tree = GitTree::at_head(root).map_err(|e| format!("{e:#}"))?;
    tree.tracked_files().map_err(|e| format!("{e:#}"))?;
    Ok(tree)
}

/// The stages with every path spelled as the tree lists it: from the root, without `./`.
fn prepare_stages(config: &LoomConfig) -> Vec<PreparedStage<'_>> {
    let regenerated: Vec<String> = config
        .regenerated
        .iter()
        .flat_map(|entry| entry.paths.iter().map(|glob| normalize(glob)))
        .collect();
    config
        .stages
        .iter()
        .map(|stage| prepare_stage(stage, &regenerated))
        .collect()
}

fn prepare_stage<'a>(stage: &'a StageDefinition, regenerated: &[String]) -> PreparedStage<'a> {
    let from_stage = |entry: &String| from_root(&stage.working_dir, entry);
    let units = stage
        .units
        .iter()
        .map(|unit| UnitSpec {
            owns: unit.owns.iter().map(from_stage).collect(),
            brief: normalize(&unit.brief),
            ..unit.clone()
        })
        .collect();
    let waive = stage
        .waive
        .iter()
        .map(|waived| WaivedPath {
            path: normalize(&waived.path),
            ..waived.clone()
        })
        .collect();
    let exempt_paths = stage
        .contracts
        .iter()
        .map(|contract| &contract.file)
        .chain(&stage.harness)
        .map(from_stage)
        .chain(regenerated.iter().cloned())
        .collect();
    PreparedStage {
        stage_id: &stage.id,
        units,
        waive,
        exempt_paths,
    }
}

fn as_stage_units<'a>(prepared: &'a [PreparedStage<'a>]) -> Vec<StageUnits<'a>> {
    prepared
        .iter()
        .map(|stage| StageUnits {
            stage_id: stage.stage_id,
            units: &stage.units,
            waive: &stage.waive,
            exempt_paths: &stage.exempt_paths,
        })
        .collect()
}

fn canonical_paths(root: &Path, plan_path: &Path) -> Result<(PathBuf, PathBuf, String)> {
    let canon_root = root.canonicalize()?;
    let abs_plan = std::path::absolute(plan_path)?;
    let canon_plan = match (abs_plan.parent(), abs_plan.file_name()) {
        (Some(parent), Some(name)) => parent
            .canonicalize()
            .map_or_else(|_| abs_plan.clone(), |p| p.join(name)),
        _ => abs_plan.clone(),
    };
    let canon_plan = if canon_plan.starts_with(&canon_root) {
        canon_plan
    } else if let Ok(rel) = abs_plan.strip_prefix(root) {
        canon_root.join(rel)
    } else {
        canon_plan
    };
    let rel = canon_plan.strip_prefix(&canon_root).unwrap_or(&canon_plan);
    let plan_source = slash_path(&rel.components().collect::<PathBuf>());
    Ok((canon_root, canon_plan, plan_source))
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn collect_claim_texts(
    root: &Path,
    plan_path: &Path,
    plan_text: &str,
    notes: &mut Vec<String>,
) -> std::result::Result<(String, Vec<ClaimText>), String> {
    let (canon_root, canon_plan, plan_source) =
        canonical_paths(root, plan_path).map_err(|e| format!("{e:#}"))?;
    let inputs = collect_inputs_with_text(&canon_root, &canon_plan, Some(plan_text))
        .map_err(|e| format!("{e:#}"))?;
    let mut texts = vec![ClaimText {
        source: plan_source.clone(),
        text: plan_text.to_string(),
    }];
    for path in inputs.files.keys() {
        let source = slash_path(path);
        if source == plan_source {
            continue;
        }
        let full = canon_root.join(path);
        if !full.is_file() {
            continue;
        }
        let text = if source.ends_with(".md") {
            read_claim_text(&full, &source, notes)
        } else {
            String::new()
        };
        texts.push(ClaimText { source, text });
    }
    Ok((plan_source, texts))
}

fn read_claim_text(full: &Path, source: &str, notes: &mut Vec<String>) -> String {
    let clean = strip_control(source, &[]);
    match std::fs::metadata(full) {
        Ok(meta) if meta.len() > MAX_CLAIM_TEXT_BYTES => {
            notes.push(format!("claim text {clean} skipped: over 1 MiB"));
            String::new()
        }
        Ok(_) => match std::fs::read_to_string(full) {
            Ok(content) => content,
            Err(_) => {
                notes.push(format!("claim text {clean} skipped: unreadable"));
                String::new()
            }
        },
        Err(_) => {
            notes.push(format!("claim text {clean} skipped: unreadable"));
            String::new()
        }
    }
}

fn run_claim_checks(
    tree: &dyn TreeView,
    stages: &[StageUnits<'_>],
    texts: &[ClaimText],
    excluded: &[String],
    plan_source: &str,
    findings: &mut ClaimFindings,
) {
    match resolve_claims(tree, stages, None, texts) {
        Ok(failures) => {
            findings.errors.extend(
                failures
                    .iter()
                    .map(|failure| format_failure(failure, plan_source)),
            );
        }
        Err(e) => {
            findings.notes.push(skip_note(&format!("{e:#}")));
            return;
        }
    }
    match unowned_consumers(tree, stages, None, excluded) {
        Ok(report) => {
            findings
                .consumers
                .extend(report.warnings.iter().map(format_consumer));
            findings
                .notes
                .extend(report.notes.iter().map(|note| strip_control(note, &[])));
        }
        Err(e) => {
            findings.notes.push(skip_note(&format!("{e:#}")));
        }
    }
}

fn kind_word(kind: ClaimKind) -> &'static str {
    match kind {
        ClaimKind::Path => "path",
        ClaimKind::Brief => "brief",
        ClaimKind::ChangesSymbol => "changes",
        ClaimKind::CreatesSymbol => "creates",
        ClaimKind::Consumer => "consumer",
    }
}

fn format_failure(failure: &ClaimFailure, plan_source: &str) -> VerifyError {
    let stage_id = (!failure.stage_id.is_empty()).then(|| failure.stage_id.clone());
    let kind = kind_word(failure.kind);
    let claim = strip_control(&failure.claim, &[]);
    let reason = strip_control(&failure.reason, &[]);
    let message = if failure.unit_id.is_empty() {
        let source = strip_control(plan_source, &[]);
        format!("plan text {source}: {kind} claim '{claim}' does not resolve: {reason}")
    } else {
        let unit = strip_control(&failure.unit_id, &[]);
        format!("unit '{unit}': {kind} claim '{claim}' does not resolve: {reason}")
    };
    VerifyError { stage_id, message }
}

fn format_consumer(warning: &ClaimWarning) -> String {
    let stage = strip_control(&warning.stage_id, &[]);
    let unit = strip_control(&warning.unit_id, &[]);
    let reason = strip_control(&warning.reason, &[]);
    format!("Stage '{stage}' unit '{unit}': {reason}")
}
