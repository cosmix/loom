//! The background session that sorts a batch of one feature's findings: its brief, its opening and
//! the data it decides on.

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use serde::Serialize;

use crate::plan::parser::parse_plan_metadata;
use crate::plan_session::kind::SessionDir;
use crate::planning::discover::read_doc;
use crate::planning::findings::{self, Finding, Ledger};
use crate::planning::kinds::is_feature_name;
use crate::planning::paths::symlink_component;
use crate::planning::project::Project;
use crate::planning::run_review::reference_location;
use crate::planning::runtime::RuntimePaths;
use crate::planning::slug::PlanState;

/// The most entries one session is given.
const MAX_BATCH: usize = 40;

/// Which entries a sort run covers and what it decides about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    /// Group, grade and settle the entries not yet sorted.
    Unsorted,
    /// Re-examine open entries, sorted or not, to close what has been fixed since.
    Recheck,
}

impl SortMode {
    fn describe(self) -> &'static str {
        match self {
            Self::Unsorted => "sort. Group, grade and settle each batch entry.",
            Self::Recheck => {
                "recheck. Re-examine each batch entry, sorted or not, mainly to close what a \
                 finished plan fixed."
            }
        }
    }
}

/// `<runtime>/drafts/findings-sort-<session>.json`, the session-private result file.
pub fn result_path(runtime: &RuntimePaths, session: &str) -> PathBuf {
    runtime.drafts.join(format!("findings-sort-{session}.json"))
}

pub(super) fn opening_message(feature: &str) -> String {
    format!(
        "loom plan: sort findings.\nFeature: {feature}.\nLoad the skill loom-plan:sort-findings."
    )
}

pub(super) fn display_name(feature: &str) -> String {
    format!("Sorting findings: {feature}")
}

#[derive(Serialize)]
struct SortData<'a> {
    batch: Vec<BatchEntry<'a>>,
    groups: Vec<GroupData<'a>>,
    plans: Vec<PlanData<'a>>,
}

#[derive(Serialize)]
struct BatchEntry<'a> {
    id: &'a str,
    text: &'a str,
    #[serde(rename = "where")]
    where_: Option<&'a str>,
    where_exists: Option<bool>,
    source: Option<&'a str>,
}

#[derive(Serialize)]
struct GroupData<'a> {
    id: &'a str,
    title: &'a str,
    summary: &'a str,
    importance: &'static str,
}

#[derive(Serialize)]
struct PlanData<'a> {
    slug: &'a str,
    state: PlanState,
    stages: Vec<String>,
    resolves: &'a [String],
}

/// The brief of the session in `session_dir`, whose name is the session id. The ledger is read as
/// it stands now.
pub(super) fn brief(
    project: &Project,
    runtime: &RuntimePaths,
    session_dir: &SessionDir,
    feature: &str,
    ids: &[String],
    mode: SortMode,
) -> Result<String> {
    ensure!(is_feature_name(feature), "invalid feature name {feature:?}");
    ensure!(
        ids.len() <= MAX_BATCH,
        "a findings sort takes at most {MAX_BATCH} entries, not {}",
        ids.len()
    );
    let session = session_dir
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .context("the session directory has no session id")?;
    let ledger_rel = findings::ledger_path(feature, &project.tree.docs_root);
    let text = read_doc(&project.root, &ledger_rel)
        .with_context(|| format!("reading {}", ledger_rel.display()))?;
    let ledger = findings::parse(&text);
    let data = SortData {
        batch: batch(&project.root, &ledger, ids),
        groups: groups(&ledger),
        plans: plans(project, feature),
    };
    let data = serde_json::to_string_pretty(&data).context("serializing the sort data")?;
    // The data goes in last, so a placeholder written in a finding is never replaced.
    Ok(include_str!("text/sort_brief.md")
        .replace("{{FEATURE}}", feature)
        .replace("{{MODE}}", mode.describe())
        .replace("{{LEDGER}}", &ledger_rel.display().to_string())
        .replace(
            "{{RESULT}}",
            &result_path(runtime, session).display().to_string(),
        )
        .replace("{{DATA}}", &data))
}

fn batch<'a>(root: &Path, ledger: &'a Ledger, ids: &[String]) -> Vec<BatchEntry<'a>> {
    ledger
        .findings
        .iter()
        .filter(|finding| ids.contains(&finding.id))
        .map(|finding| entry(root, finding))
        .collect()
}

fn entry<'a>(root: &Path, finding: &'a Finding) -> BatchEntry<'a> {
    BatchEntry {
        id: &finding.id,
        text: &finding.text,
        where_: finding.where_.as_deref(),
        where_exists: finding
            .where_
            .as_deref()
            .and_then(|where_| where_exists(root, where_)),
        source: finding.source.as_deref(),
    }
}

/// Whether the place `Where:` names is in the tree. `None` when the value is no path the server can
/// check (a `plan › stage` value, an absolute or `..` path, or one through a symlink), which a sort
/// must never read as gone.
fn where_exists(root: &Path, where_: &str) -> Option<bool> {
    let (path, _) = reference_location(where_)?;
    let relative = Path::new(path.trim_start_matches("./"));
    matches!(symlink_component(root, relative), Ok(None)).then(|| root.join(relative).exists())
}

fn groups(ledger: &Ledger) -> Vec<GroupData<'_>> {
    ledger
        .groups
        .iter()
        .map(|group| GroupData {
            id: &group.id,
            title: &group.title,
            summary: &group.summary,
            importance: group.importance.as_str(),
        })
        .collect()
}

/// The feature's plans. A plan without readable stage metadata lists no stages.
fn plans<'a>(project: &'a Project, feature: &str) -> Vec<PlanData<'a>> {
    project
        .tree
        .plans
        .values()
        .filter(|plan| plan.feature.as_deref() == Some(feature))
        .map(|plan| PlanData {
            slug: &plan.slug,
            state: plan.state,
            stages: read_doc(&project.root, &plan.path)
                .and_then(|text| parse_plan_metadata(&text))
                .map(|metadata| metadata.loom.stages.into_iter().map(|s| s.id).collect())
                .unwrap_or_default(),
            resolves: project.resolves.get(&plan.slug).map_or(&[], Vec::as_slice),
        })
        .collect()
}
