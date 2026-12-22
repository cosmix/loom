//! What the freeze job binds and reports, and its contract-run loop.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::freeze::{outcome, verdict_line, REPORTS_FILE};
use super::freeze_base_lay::Overlay;
use super::freeze_memo::run_memoized;
use super::freeze_prepare::prepare_planned;
use super::{store, CriterionOutcome, JobRecord};
use crate::daemon::ContractRunReport;
use crate::models::stage::Stage;
use crate::plan::schema::ContractSpec;
use crate::stage_service::contracts::Site;
use crate::utils::sha256_hex;
use crate::verify::contracts::freeze::{
    run_prepared, FreezeBinding, PreparedContract, RunRules, FILES_MOVED_MARK,
};
use crate::verify::contracts::site::ContractSite;

/// Where the contracts run: the root of the base checkout, and the stage's
/// working directory in it.
pub(super) struct RunDirs {
    pub(super) root: PathBuf,
    pub(super) working_dir: PathBuf,
}

/// The stage's working directory from the repository root, "" at the root.
pub(super) fn prefix_of(site: &Site) -> Result<String> {
    let inside = (site.working_dir.strip_prefix(&site.worktree_root))
        .context("the stage's working directory is outside its worktree")?;
    let inside = inside
        .to_str()
        .context("the working directory is not UTF-8")?;
    Ok(inside.to_string())
}

/// `path`, relative to the working directory `prefix`, from the repository root.
pub(super) fn from_repo_root(prefix: &str, path: &str) -> String {
    if prefix.is_empty() {
        path.to_string()
    } else {
        format!("{prefix}/{path}")
    }
}

/// The inverse of [`from_repo_root`].
pub(super) fn from_working_dir<'a>(prefix: &str, path: &'a str) -> &'a str {
    if prefix.is_empty() {
        return path;
    }
    let beneath = path.strip_prefix(prefix);
    beneath
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(path)
}

/// `<job dir>/contract-reports.json`: what the run was bound to (the stage
/// base, the files the freeze will record and the stage's contract
/// definitions), and what it proved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ContractReports {
    pub(super) binding: FreezeBinding,
    contracts_digest: String,
    pub(super) reports: Vec<ContractRunReport>,
    /// The directory each contract ran from, by its id, as the checkout
    /// resolved it and relative to the repository root: the worktree, where an
    /// implementer can add a runner's config, may answer otherwise.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) run_dirs: BTreeMap<String, String>,
}

impl ContractReports {
    /// The binding of `overlays`, read from a stage whose working directory is
    /// `prefix` and whose effective contracts are `contracts`, and of the
    /// `removed` harness files, relative to `prefix`; no reports yet.
    pub(super) fn unrun(
        prefix: &str,
        base: String,
        overlays: &[Overlay],
        removed: BTreeSet<String>,
        contracts: &[ContractSpec],
    ) -> Result<Self> {
        let name = |file: &Overlay| from_working_dir(prefix, &file.path).to_string();
        let files = overlays.iter().map(|f| (name(f), f.sha256.clone()));
        let executable = overlays.iter().filter(|f| f.executable).map(name);
        let binding = FreezeBinding {
            base,
            files: files.collect(),
            executable: executable.collect(),
            removed,
        };
        let contracts = serde_json::to_vec(contracts).context("cannot serialize the contracts")?;
        Ok(Self {
            binding,
            contracts_digest: sha256_hex(&contracts),
            reports: Vec::new(),
            run_dirs: BTreeMap::new(),
        })
    }

    /// Leave these reports in `record`'s job directory for its application.
    pub(super) fn save(&self, work_dir: &Path, record: &JobRecord) -> Result<()> {
        let bytes =
            serde_json::to_vec_pretty(self).context("cannot serialize the contract reports")?;
        store::save_job_file(work_dir, &record.stage_id, &record.id, REPORTS_FILE, &bytes)
    }

    pub(super) fn load(work_dir: &Path, record: &JobRecord) -> Result<Self> {
        let bytes = store::load_job_file(work_dir, &record.stage_id, &record.id, REPORTS_FILE)?
            .with_context(|| format!("{REPORTS_FILE} is missing"))?;
        serde_json::from_slice(&bytes).with_context(|| format!("{REPORTS_FILE} is malformed"))
    }

    /// How the binding `now` differs from this one, naming each part that
    /// moved. Reports are not part of a binding.
    pub(super) fn changes(&self, now: &Self) -> Option<String> {
        let mut found = Vec::new();
        let (was, is) = (&self.binding, &now.binding);
        if was.base != is.base {
            let (was, is) = (&was.base, &is.base);
            found.push(format!("the stage base moved from {was} to {is}"));
        }
        let changed = was.moved_paths(is);
        if !changed.is_empty() {
            found.push(format!("{FILES_MOVED_MARK} {}", changed.join(", ")));
        }
        if self.contracts_digest != now.contracts_digest {
            found.push("the stage's contract definitions changed".to_string());
        }
        (!found.is_empty()).then(|| found.join("; "))
    }
}

pub(super) fn contract_site_of(work_dir: &Path, stage: &Stage, site: &Site) -> ContractSite {
    let (root, working) = (site.worktree_root.clone(), site.working_dir.clone());
    ContractSite::resolved(work_dir.to_path_buf(), stage.clone(), root, working)
}

/// The contracts of one freeze job and how they run.
pub(super) struct ContractRuns<'a> {
    pub(super) contracts: &'a [ContractSpec],
    /// The stage's contracts before the writer's choices.
    pub(super) planned: &'a [ContractSpec],
    pub(super) dirs: &'a RunDirs,
    pub(super) rules: &'a RunRules<'a>,
    /// Fails when the checkout no longer holds what was laid in it. Asked after
    /// each run, before the next one reads what that run left.
    pub(super) intact: &'a dyn Fn() -> Result<()>,
}

/// Run every contract of `runs`; each is an outcome `contract:<id>` that
/// passes when the run is red, as the freeze requires, and is appended to the
/// job's progress the moment it is known. The red runs' reports and every
/// run's directory go into `bound`.
pub(super) fn run_contracts(
    work_dir: &Path,
    record: &JobRecord,
    runs: &ContractRuns<'_>,
    bound: &mut ContractReports,
    outcomes: &mut Vec<CriterionOutcome>,
) -> Result<()> {
    let dirs = runs.dirs;
    let reports = &mut bound.reports;
    let run_dirs = RefCell::new(&mut bound.run_dirs);
    run_memoized(
        runs.contracts,
        |contract| {
            let prepared = prepare_planned(&dirs.root, &dirs.working_dir, runs.planned, contract)?;
            let run_dir = prepared.run_dir().to_string();
            run_dirs.borrow_mut().insert(contract.id.clone(), run_dir);
            Ok(prepared)
        },
        PreparedContract::build_key,
        |contract, prepared| {
            let emit: fn(&str) = |line| println!("{line}");
            let ran = run_prepared(&dirs.root, contract, prepared, runs.rules, emit)?;
            (runs.intact)()?;
            Ok(ran)
        },
        |contract, verdict| {
            let (passed, summary) = match verdict.judged {
                Ok(report) => {
                    let line = verdict_line(&report, verdict.shared_from.as_deref());
                    reports.push(report);
                    (true, line)
                }
                Err(problem) => (false, problem),
            };
            let label = format!("contract:{}", contract.id);
            let done = outcome(label, passed, &summary);
            // Progress is a courtesy to the waiting writer: the final result
            // carries every outcome, so a failed append is logged only.
            let appended = store::append_progress(work_dir, &record.stage_id, &record.id, &done);
            if let Err(error) = appended {
                let error = format!("{error:#}");
                tracing::warn!(job = %record.id, error = %error, "cannot record contract progress");
            }
            outcomes.push(done);
        },
    )
}
