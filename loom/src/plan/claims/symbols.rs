//! Symbol claims (P3) and symbol matching (P5).

use std::cell::RefCell;
use std::collections::HashMap;

use anyhow::Result;

use super::paths::owned_by;
use super::{ClaimFailure, ClaimKind, StageUnits, TreeView};
use crate::plan::schema::UnitSpec;

pub(super) fn segments(sym: &str) -> Vec<&str> {
    sym.split("::")
        .flat_map(|part| part.split(['.', '#', '/']))
        .filter(|part| !part.is_empty())
        .collect()
}

pub(super) fn too_common(sym: &str) -> bool {
    sym.chars().count() < 8 && !sym.contains('_') && !sym.chars().skip(1).any(char::is_uppercase)
}

fn searchable(seg: &str) -> bool {
    !seg.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

pub(super) fn common_symbol(parts: &[&str]) -> bool {
    matches!(parts, [seg] if searchable(seg) && too_common(seg))
}

/// Files holding the last segment of a qualified symbol whose path has a component or stem
/// equal to the segment before it: `payments.refund` in `src/payments.py`. It only resolves a
/// `changes` symbol; `creates` and consumers read the content alone.
fn module_holders(tree: &dyn TreeView, parts: &[&str]) -> Result<Vec<String>> {
    let [.., qual, last] = parts else {
        return Ok(Vec::new());
    };
    let mut files = tree.files_holding_word(last)?;
    files.retain(|file| {
        file.split('/').any(|part| {
            part == *qual || part.rsplit_once('.').is_some_and(|(stem, _)| stem == *qual)
        })
    });
    Ok(files)
}

pub(super) fn holders(tree: &dyn TreeView, sym: &str) -> Result<Vec<String>> {
    let parts = segments(sym);
    let Some(last) = parts.last() else {
        return Ok(Vec::new());
    };
    if !parts.iter().all(|seg| searchable(seg)) {
        return Ok(Vec::new());
    }

    let mut files = tree.files_holding_word(last)?;
    if let [.., qual, _] = parts.as_slice() {
        let qualifiers = tree.files_holding_word(qual)?;
        files.retain(|file| qualifiers.binary_search(file).is_ok());
    }
    files.dedup();
    Ok(files)
}

pub(super) fn checked<'a, 's>(
    plan: &'a [StageUnits<'a>],
    only_stage: Option<&'s str>,
) -> impl Iterator<Item = &'a StageUnits<'a>> + use<'a, 's> {
    plan.iter()
        .filter(move |stage| only_stage.is_none_or(|id| stage.stage_id == id))
}

pub(super) struct HolderCache<'t> {
    tree: &'t dyn TreeView,
    files: RefCell<HashMap<String, Vec<String>>>,
}

impl<'t> HolderCache<'t> {
    pub(super) fn new(tree: &'t dyn TreeView) -> Self {
        Self {
            tree,
            files: RefCell::new(HashMap::new()),
        }
    }

    pub(super) fn get(&self, sym: &str) -> Result<Vec<String>> {
        if let Some(files) = self.files.borrow().get(sym) {
            return Ok(files.clone());
        }
        let files = holders(self.tree, sym)?;
        self.files
            .borrow_mut()
            .insert(sym.to_string(), files.clone());
        Ok(files)
    }
}

pub(super) fn counted(
    mut files: Vec<String>,
    excluded: &[String],
    plan: &[StageUnits<'_>],
) -> Vec<String> {
    files.retain(|file| {
        !excluded.contains(file) && !plan.iter().any(|stage| owned_by(file, stage.exempt_paths))
    });
    files
}

fn same_symbol(parts: &[&str], other: &[&str]) -> bool {
    !parts.is_empty()
        && parts.last() == other.last()
        && match (parts, other) {
            ([.., qual, _], [.., other_qual, _]) => qual == other_qual,
            _ => true,
        }
}

fn created_by_another_unit<'a>(
    parts: &[&str],
    unit: &UnitSpec,
    mut stages: impl Iterator<Item = &'a StageUnits<'a>>,
) -> bool {
    stages.any(|stage| {
        stage.units.iter().any(|other| {
            !std::ptr::eq(other, unit)
                && other.creates.iter().any(|sym| {
                    let created = segments(sym);
                    created.iter().all(|seg| searchable(seg)) && same_symbol(parts, &created)
                })
        })
    })
}

/// Why `sym` is not new: a counted file outside the unit's `owns` and every waive holds it. At
/// stage start the files the stage's units own do not count: after a retry they hold the
/// stage's own commits.
fn creates_failure_reason(
    sym: &str,
    files: &[String],
    unit: &UnitSpec,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
) -> Option<String> {
    let siblings: Vec<String> = only_stage
        .into_iter()
        .flat_map(|id| checked(plan, Some(id)))
        .flat_map(|stage| stage.units)
        .flat_map(|unit| unit.owns.iter().cloned())
        .collect();
    let mut outside = files.iter().filter(|file| {
        !owned_by(file, &unit.owns)
            && !owned_by(file, &siblings)
            && !plan
                .iter()
                .flat_map(|stage| stage.waive)
                .any(|waive| owned_by(file, std::slice::from_ref(&waive.path)))
    });
    let first = outside.next()?;
    let more = match outside.count() {
        0 => String::new(),
        count => format!(" (+{count} more)"),
    };
    Some(format!(
        "{sym} already exists in {first}{more} outside the unit's owns"
    ))
}

fn failure_reason(
    sym: &str,
    kind: ClaimKind,
    unit: &UnitSpec,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    excluded: &[String],
    cache: &HolderCache<'_>,
) -> Result<Option<String>> {
    let parts = segments(sym);
    if common_symbol(&parts) {
        return Ok(None);
    }
    if !parts.iter().all(|seg| searchable(seg)) {
        return Ok(Some(
            "symbol holds whitespace or a control character".to_string(),
        ));
    }
    let files = counted(cache.get(sym)?, excluded, plan);
    if kind == ClaimKind::CreatesSymbol {
        return Ok(creates_failure_reason(sym, &files, unit, plan, only_stage));
    }
    let resolves = !files.is_empty()
        || created_by_another_unit(&parts, unit, checked(plan, only_stage))
        || !counted(module_holders(cache.tree, &parts)?, excluded, plan).is_empty();
    Ok((!resolves).then(|| format!("no tracked file holds {sym} as a whole word")))
}

pub(super) fn resolve_symbols(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    excluded: &[String],
) -> Result<Vec<ClaimFailure>> {
    let cache = HolderCache::new(tree);
    let mut failures = Vec::new();
    for stage in checked(plan, only_stage) {
        for unit in stage.units {
            let changes = unit
                .changes
                .iter()
                .map(|sym| (sym, ClaimKind::ChangesSymbol));
            let creates = unit
                .creates
                .iter()
                .map(|sym| (sym, ClaimKind::CreatesSymbol));
            for (sym, kind) in changes.chain(creates) {
                if let Some(reason) =
                    failure_reason(sym, kind, unit, plan, only_stage, excluded, &cache)?
                {
                    failures.push(ClaimFailure {
                        kind,
                        stage_id: stage.stage_id.to_string(),
                        unit_id: unit.id.clone(),
                        claim: sym.clone(),
                        reason,
                    });
                }
            }
        }
    }
    Ok(failures)
}
