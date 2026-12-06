//! `loom knowledge bootstrap`: build a repository's knowledge base.
//!
//! The command scaffolds `<docs root>/loom/knowledge/`, brings the catalog and the
//! source graph current, partitions the repository into directory
//! clusters (`clusters::Cluster`), and briefs one interactive Claude session that
//! writes knowledge through the `loom knowledge` CLI. A session that signals
//! completion leaves a receipt (`receipt::Receipt`), so `--refresh` explores only the
//! clusters that changed since.

mod clusters;
mod graph;
mod prompt;
mod receipt;
mod repo;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests_clusters.rs"]
mod tests_clusters;
#[cfg(test)]
#[path = "tests_receipt.rs"]
mod tests_receipt;

use std::borrow::Cow;
use std::path::Path;
use std::process::ExitStatus;

use anyhow::{bail, Context, Result};
use colored::Colorize;

use crate::claude::{remove_if_exists, ClaudeOutcome, ExitAction, AGENT_TEAMS_ENV};
use crate::cli::BootstrapArgs;
use crate::context::graph_store::ResolvedGraph;
use crate::context::store::ContextStore;
use crate::fs::docs_root::DocsRoot;
use crate::fs::knowledge::{templates, KnowledgeDir, KnowledgeFile};
use crate::models::stage::StageType;
use crate::user_config::UserConfig;
use clusters::Cluster;
use prompt::PlanSummary;
use receipt::{ClusterStatus, Receipt, RefreshPlan, RECEIPT_FILENAME};
use repo::{
    acquire_run_lock, ensure_loom_ignored, guard_not_in_stage, resolve_repo_root, BOOTSTRAP_DIR,
};

/// A cluster the session must explore, with its status against the receipt.
struct WorkItem<'a> {
    cluster: &'a Cluster,
    status: ClusterStatus,
}

/// What the steps after planning share.
struct Session<'a> {
    repo_root: &'a Path,
    docs_root: &'a DocsRoot,
    knowledge_root: &'a Path,
    store: &'a ContextStore,
    /// `ResolvedGraph::base_revision` of the graph the clusters came from.
    source_revision: &'a str,
    coverage: &'a str,
}

/// Entry point for `loom knowledge bootstrap`.
pub(crate) fn execute(args: BootstrapArgs) -> Result<()> {
    guard_not_in_stage()?;
    let repo_root = resolve_repo_root()?;
    ensure_loom_ignored(&repo_root)?;
    let _run_lock = acquire_run_lock(&repo_root)?;

    let docs_root = crate::fs::docs_root::docs_root_for(&repo_root)?;
    let knowledge = scaffold(&repo_root)?;
    let (knowledge_root, store) = crate::context::retrieve::resolve_roots(&repo_root)?;
    refresh_derived(&store, &knowledge_root)?;

    let graph = graph::load_current_graph(&repo_root)?;
    let coverage = crate::context::CoverageReport::of(&graph).to_string();
    println!("{coverage}");

    let session = Session {
        repo_root: &repo_root,
        docs_root: &docs_root,
        knowledge_root: &knowledge_root,
        store: &store,
        source_revision: &graph.base_revision,
        coverage: &coverage,
    };
    plan_and_run(&session, &knowledge, &graph, &args)
}

/// Partition, compare against the receipt, report, and brief the session
/// unless nothing needs exploring.
fn plan_and_run(
    session: &Session<'_>,
    knowledge: &KnowledgeDir,
    graph: &ResolvedGraph,
    args: &BootstrapArgs,
) -> Result<()> {
    let facts = clusters::file_facts(graph, session.docs_root);
    let clusters = clusters::partition(&facts, &clusters::fan_in(graph));
    let gaps = tier1_gaps(knowledge)?;
    let receipt = Receipt::load(session.knowledge_root)?;
    if args.refresh && receipt.is_none() {
        println!("no receipt; running a full bootstrap");
    }
    let plan = receipt::refresh_plan(&clusters, receipt.as_ref());
    let work = work_set(&clusters, &plan, args.refresh);
    let summary = PlanSummary {
        repo_root: session.repo_root,
        source_revision: session.source_revision,
        coverage: session.coverage,
        refresh: args.refresh,
        clusters: &clusters,
        plan: &plan,
        work: &work,
        gaps: &gaps,
    };
    print!("{}", prompt::render_report(&summary));

    if args.structural_only {
        println!("structural-only: no model run");
        return Ok(());
    }
    if work.is_empty() && gaps.is_empty() && plan.removed.is_empty() {
        println!("{}", current_message(receipt.as_ref()));
        return Ok(());
    }
    launch(
        session,
        &clusters,
        args,
        &prompt::render_brief(&summary, session.docs_root),
    )
}

/// Create `<docs root>/loom/knowledge/` or fill in its missing tier-1 files.
/// Safe on an existing directory: `initialize` never overwrites a file.
fn scaffold(repo_root: &Path) -> Result<KnowledgeDir> {
    let knowledge = KnowledgeDir::new(repo_root)?;
    let shown = knowledge
        .root()
        .strip_prefix(repo_root)
        .unwrap_or(knowledge.root())
        .display()
        .to_string();
    let fresh = !knowledge.exists();
    knowledge
        .initialize()
        .with_context(|| format!("failed to scaffold {shown}/"))?;
    if fresh {
        println!("scaffolded {shown}/");
    }
    Ok(knowledge)
}

/// `loom knowledge sync`'s sequence, always including the source graph:
/// bootstrap's `--structural-only` means "no model", and the clusters need
/// the graph.
fn refresh_derived(store: &ContextStore, knowledge_root: &Path) -> Result<()> {
    KnowledgeDir::from_root(knowledge_root).refresh_index();
    let outcome = crate::context::refresh::refresh(store, knowledge_root, false)
        .context("failed to rebuild the context catalog and source graph")?;
    super::sync::print_human(&outcome);
    Ok(())
}

/// Tier-1 files whose content is still exactly their template.
fn tier1_gaps(knowledge: &KnowledgeDir) -> Result<Vec<KnowledgeFile>> {
    let mut gaps = Vec::new();
    for &file in KnowledgeFile::all() {
        let content = knowledge.read(file)?;
        if content.trim() == templates::default_content(file).trim() {
            gaps.push(file);
        }
    }
    Ok(gaps)
}

/// Every cluster, or with `refresh` only the new and changed ones.
/// `plan.statuses` is in `clusters` order (`receipt::refresh_plan`).
fn work_set<'a>(clusters: &'a [Cluster], plan: &RefreshPlan, refresh: bool) -> Vec<WorkItem<'a>> {
    clusters
        .iter()
        .zip(&plan.statuses)
        .map(|(cluster, (_, status))| WorkItem {
            cluster,
            status: *status,
        })
        .filter(|item| !refresh || item.status != ClusterStatus::Unchanged)
        .collect()
}

fn current_message(receipt: Option<&Receipt>) -> String {
    match receipt {
        Some(receipt) => format!(
            "knowledge is current (receipt {}, revision {})",
            receipt.completed_at, receipt.source_revision
        ),
        None => "knowledge is current".to_string(),
    }
}

/// Write the brief, then print the command (`--dry-run`) or run the session.
fn launch(
    session: &Session<'_>,
    clusters: &[Cluster],
    args: &BootstrapArgs,
    brief_text: &str,
) -> Result<()> {
    let dir = session.repo_root.join(BOOTSTRAP_DIR);
    let pid = std::process::id();
    let brief = dir.join(format!("brief-{pid}.md"));
    let marker = dir.join(format!("claude-{pid}.done"));
    std::fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    std::fs::write(&brief, brief_text)
        .with_context(|| format!("failed to write brief {}", brief.display()))?;

    let (model, effort) = resolve_model_effort(args, &UserConfig::load());
    let argv = prompt::claude_args(&brief, &marker, &model, &effort, session.docs_root);
    if args.dry_run {
        println!("brief: {}", brief.display());
        println!("{AGENT_TEAMS_ENV}=1 claude {}", shell_quote_argv(&argv));
        return Ok(());
    }

    let outcome = spawn_session(session.repo_root, &argv, &marker);
    remove_brief(&brief);
    let outcome = outcome?;
    finalize(session);
    conclude(outcome, session, clusters, &model, &effort)
}

/// `argv` shell-quoted and space-joined, so the multi-line
/// `--append-system-prompt` value and the positional prompt can be pasted
/// into a shell as one command.
fn shell_quote_argv(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| shell_escape::escape(Cow::from(arg.as_str())))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The `--model`/`--effort` flags, else the knowledge stage defaults from
/// `user`.
fn resolve_model_effort(args: &BootstrapArgs, user: &UserConfig) -> (String, String) {
    let model = args
        .model
        .clone()
        .unwrap_or_else(|| user.stage_model(StageType::Knowledge).to_string());
    let effort = args.effort.clone().unwrap_or_else(|| {
        user.stage_reasoning_effort(StageType::Knowledge)
            .to_string()
    });
    (model, effort)
}

fn spawn_session(repo_root: &Path, argv: &[String], marker: &Path) -> Result<ClaudeOutcome> {
    let claude_path = crate::claude::find_claude_path()
        .context("claude not found; install Claude Code or use --structural-only")?;
    crate::claude::run_foreground(&claude_path, repo_root, argv, marker)
}

/// Best-effort: the brief is scratch under the gitignored
/// `.loom/work/bootstrap/`, and a leftover never affects `--refresh`.
fn remove_brief(brief: &Path) {
    if let Err(error) = remove_if_exists(brief) {
        eprintln!("warning: {error:#}");
    }
}

/// Pick up the session's writes. Best-effort: the session already ran, and
/// a stale cache must not cost it its receipt.
fn finalize(session: &Session<'_>) {
    if let Err(error) = refresh_derived(session.store, session.knowledge_root) {
        eprintln!("warning: refresh after the session failed: {error:#}");
    }
    match crate::fs::knowledge::catalog::build(session.knowledge_root) {
        Ok(catalog) => println!(
            "knowledge issues: {} (run loom knowledge check for details)",
            catalog.issues.len()
        ),
        Err(error) => eprintln!("warning: failed to build the knowledge catalog: {error:#}"),
    }
}

/// Write the receipt only when the session touched its marker.
fn conclude(
    outcome: ClaudeOutcome,
    session: &Session<'_>,
    clusters: &[Cluster],
    model: &str,
    effort: &str,
) -> Result<()> {
    let status = match outcome {
        ClaudeOutcome::Completed => {
            Receipt::from_clusters(clusters, session.source_revision, model, effort)
                .save(session.knowledge_root)?;
            println!(
                "receipt: {}{RECEIPT_FILENAME} (commit it with the knowledge)",
                session.docs_root.knowledge_prefix()
            );
            return Ok(());
        }
        ClaudeOutcome::Exited(status) => status,
    };
    match crate::claude::classify_exit(status) {
        ExitAction::Continue => {
            println!(
                "{} session ended without signalling completion; receipt not written",
                "!".yellow().bold()
            );
            Ok(())
        }
        ExitAction::Abort | ExitAction::Warn => bail!(
            "claude exited with {}; receipt not written",
            describe_exit(status)
        ),
    }
}

fn describe_exit(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("code {code}"),
        (None, Some(signal)) => format!("signal {signal}"),
        (None, None) => status.to_string(),
    }
}
