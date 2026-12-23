//! `loom usage` - a read-only analyser over Claude Code's own JSONL
//! transcripts, reporting what agent sessions actually consume, in tokens.
//!
//! Loom spawns and orchestrates Claude Code sessions but has no view into
//! what they cost -- this command reads the same transcripts `loom
//! subagents` watches and turns them into a token report. The unit
//! throughout is tokens, never a price: transcripts don't carry billing
//! rates, and baking in a stale rate table would make the report wrong in a
//! way a reader can't detect. `transcript::parse` handles the two traps in
//! the source data before this module ever sees a token count: one API
//! response is written across several JSONL lines sharing a `message.id`
//! (the last complete usage vector is counted once), and a transcript's last line may be a
//! partial write (dropped rather than mis-parsed).

mod accounting;
#[cfg(test)]
mod agy_contract_tests;
mod agy_provider;
mod args;
mod bounded_lines;
mod claude_provider;
mod claude_usage;
mod codex_provider;
mod codex_scope;
mod codex_tokens;
mod comparison;
mod comparison_eval;
mod comparison_latency;
mod comparison_net;
mod comparison_quality;
mod comparison_quota;
mod comparison_schema;
mod comparison_token;
mod comparison_validation;
mod completeness;
#[cfg(test)]
mod cross_surface_tests;
mod discovery;
mod json;
mod native_threads;
mod parent_spawns;
mod provider;
mod provider_normalization;
mod provider_report;
mod provider_types;
mod quota;
mod quota_history;
mod receipt_provider;
mod report_types;
mod run_evidence;
mod run_evidence_stages;
mod sections;
#[cfg(test)]
mod sidecar_attribution_tests;
mod spawn_join;
mod stream_types;
mod time_range;
mod transcript;
mod transcript_attachment;
mod transcript_content;
mod transcript_merge;
// `pub(crate)`, not private: `transcript_types::SYNTHETIC_MODEL` is the
// canonical model-sentinel constant shared with `commands::subagents`, a
// sibling module tree that a plain `mod` declaration would not reach.
pub(crate) mod transcript_types;
mod work_dirs;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Result};

use crate::provider_data::codex_discovery;

pub use args::{ProviderSelection, UsageArgs};
use native_threads::{CountScope, NativeThreads};
use work_dirs::{project_work_dir, usage_work_dir};

/// Parses every discovered transcript, warning on and skipping any file that
/// fails to parse rather than failing the whole report.
fn parse_all(
    files: &[discovery::DiscoveredFile],
    range: &time_range::TimeRange,
    work_dir: Option<&Path>,
) -> Vec<transcript::Transcript> {
    let started_agent_types = crate::provider_data::ledger::StartedAgentTypeIndex::load(work_dir);
    let requested_models = spawn_join::RequestedModels::load(work_dir);
    let mut parent_spawns = parent_spawns::ParentSpawns::new(work_dir);
    let mut transcripts = Vec::with_capacity(files.len());
    for file in files {
        let metadata = file
            .agent_id
            .as_deref()
            .and_then(|agent_id| started_agent_types.get_metadata(agent_id, &file.session_id));
        match transcript::parse(file, range) {
            Ok(mut transcript) => {
                if let Some(metadata) = metadata {
                    transcript.agent_type = Some(metadata.agent_type);
                    transcript.stage_id = metadata.stage_id;
                    transcript.loom_session_id = metadata.loom_session_id;
                    transcript.requested_model = file
                        .agent_id
                        .as_deref()
                        .and_then(|agent_id| {
                            requested_models.requested_model(agent_id, &file.session_id)
                        })
                        .map(str::to_owned);
                }
                parent_spawns.fill_fallbacks(&mut transcript, file);
                transcripts.push(transcript);
            }
            Err(error) => eprintln!("loom usage: skipping {}: {error:#}", file.path.display()),
        }
    }
    transcripts
}

pub fn execute(args: UsageArgs) -> Result<()> {
    if args.quota {
        quota::print_model_budget(crate::commands::common::work_dir_path().ok().as_deref());
        return Ok(());
    }
    if let Some(artifact) = args.compare.as_deref() {
        let exit_code = comparison::compare(artifact, &args)?;
        if exit_code != 0 {
            std::process::exit(exit_code);
        }
        return Ok(());
    }
    if let Some(declaration) = args.run_evidence.as_deref() {
        return run_evidence::produce(&args, declaration);
    }
    ensure!(
        !(args.all && args.forward_receipts_root.is_some()),
        "--forward-receipts-root cannot be used with --all"
    );
    let range =
        time_range::TimeRange::parse(args.since(), args.until.as_deref(), chrono::Utc::now())?;
    let work_dir = usage_work_dir(args.project.as_deref(), args.all);
    let mut normalized = normalize_usage(&args, args.provider(), range, work_dir.as_deref())?;
    attach_quota_history(
        &mut normalized.ledger,
        args.provider(),
        work_dir.as_deref(),
        range,
    );
    let report = sections::build(
        &normalized.claude_transcripts,
        args.windows(),
        normalized.ledger,
    );

    render_usage_report(&report, args.json)
}

fn normalize_usage(
    args: &UsageArgs,
    selection: ProviderSelection,
    range: time_range::TimeRange,
    work_dir: Option<&Path>,
) -> Result<provider::NormalizedProviderEvents> {
    let root = forward_receipts_root(
        args.all,
        args.forward_receipts_root.as_deref(),
        args.project.as_deref(),
        work_dir,
    )?;
    let (selected_stages, selection_unavailable) = session_stage_filter(args, work_dir)?;
    let count = CountScope::new(selection, range, selected_stages.as_ref());
    let codex_root = args.codex_root.as_deref();
    let native_threads = NativeThreads::load_with_codex_root(root, codex_root, &count);
    let claude = discover_claude(args, selection, range, work_dir, selected_stages.as_ref())?;
    let codex = match selection.includes(provider_types::Provider::Codex) {
        true => codex_discovery::discover(codex_root),
        false => codex_discovery::CodexDiscovery::default(),
    };
    // An unresolved plan has no trustworthy thread set to claim Codex rows.
    let scope = codex_scope::CodexScope::for_selection(
        args.all || selection_unavailable,
        &native_threads,
        &range,
        selected_stages.as_ref(),
    );
    let (agy_rows, agy_diagnostics) =
        normalize_agy(selection, &native_threads, &range, selected_stages.as_ref());
    Ok(provider::normalize_provider_events(
        provider::ProviderEventInput {
            selection,
            range,
            claude_transcripts: claude.transcripts,
            claude_discovered_files: claude.discovered,
            claude_missing_roots: claude.missing_roots,
            claude_sessions: claude.sessions,
            codex_files: &codex.files,
            codex_missing_roots: codex.missing_roots,
            codex_unreadable_files: codex_unreadable(&codex, &native_threads),
            codex_scope: &scope,
            receipts_root: args.receipts_root.as_deref(),
            selected_stages: selected_stages.as_ref(),
            selection_unavailable,
            agy_rows,
            agy_diagnostics,
        },
    ))
}

/// Unreadable Codex inputs: unreadable discovery directories plus unreadable
/// native-thread files that are not agy's (those are reported with agy).
fn codex_unreadable(
    codex: &codex_discovery::CodexDiscovery,
    native_threads: &native_threads::NativeThreads,
) -> usize {
    codex.unreadable_directories
        + native_threads
            .unreadable_files
            .saturating_sub(native_threads.unreadable_agy_files)
}

/// Agy native-worker rows of the selection; empty when agy is not selected.
fn normalize_agy(
    selection: ProviderSelection,
    native_threads: &native_threads::NativeThreads,
    range: &time_range::TimeRange,
    selected_stages: Option<&std::collections::HashSet<String>>,
) -> (
    Vec<provider_types::NormalizedEvent>,
    provider_types::ProviderDiagnostics,
) {
    if selection.includes(provider_types::Provider::Agy) {
        agy_provider::normalize(native_threads, range, selected_stages)
    } else {
        Default::default()
    }
}

struct ClaudeInput {
    transcripts: Vec<transcript::Transcript>,
    discovered: usize,
    missing_roots: usize,
    sessions: completeness::SessionInventory,
}

fn discover_claude(
    args: &UsageArgs,
    selection: ProviderSelection,
    range: time_range::TimeRange,
    work_dir: Option<&Path>,
    selected_stages: Option<&HashSet<String>>,
) -> Result<ClaudeInput> {
    let included = selection.includes(provider_types::Provider::Claude);
    let options = discovery::DiscoveryOptions {
        range,
        claude_root: args.claude_root.clone(),
        project: args.project.clone(),
        all: args.all,
        selected_stages: selected_stages.cloned(),
    };
    let missing_roots = usize::from(included && discovery::root_is_missing(&options));
    let files = if included {
        discovery::discover(&options)?
    } else {
        Vec::new()
    };
    let sessions = if included && !args.all {
        let read: Vec<PathBuf> = files.iter().map(|file| file.path.clone()).collect();
        completeness::missed_claude_transcripts(work_dir, &read, &range, selected_stages)
    } else {
        completeness::SessionInventory::default()
    };
    Ok(ClaudeInput {
        transcripts: parse_all(&files, &range, work_dir),
        discovered: files.len(),
        missing_roots,
        sessions,
    })
}

/// The stages whose session records count toward missed transcripts: the
/// `--stage`, the `--plan`'s stages (none when the plan cannot be resolved),
/// or every stage.
fn session_stage_filter(
    args: &UsageArgs,
    work_dir: Option<&Path>,
) -> Result<(Option<HashSet<String>>, bool)> {
    let plan_stages = args
        .plan
        .as_deref()
        .map(|plan| discovery::plan_stage_ids(plan, work_dir))
        .transpose()?;
    let unavailable = matches!(plan_stages, Some(None));
    let plan_stages = plan_stages.map(|stages| stages.unwrap_or_default());
    match (&args.stage, plan_stages) {
        (Some(stage), Some(stages)) => Ok((
            Some(stages.into_iter().filter(|id| id == stage).collect()),
            unavailable,
        )),
        (Some(stage), None) => Ok((Some(HashSet::from([stage.clone()])), false)),
        (None, stages) => Ok((stages, unavailable)),
    }
}

fn forward_receipts_root<'a>(
    all: bool,
    explicit: Option<&'a Path>,
    project: Option<&Path>,
    work_dir: Option<&'a Path>,
) -> Result<Option<&'a Path>> {
    if all {
        return Ok(None);
    }
    if let Some(explicit) = explicit {
        let expected = project
            .and_then(project_work_dir)
            .or_else(|| work_dir.map(Path::to_path_buf));
        ensure!(
            expected
                .as_deref()
                .is_some_and(|root| roots_match(explicit, root)),
            "--forward-receipts-root must be the selected project's Loom state root"
        );
    }
    Ok(explicit.or(work_dir))
}

fn roots_match(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => std::path::absolute(left)
            .ok()
            .zip(std::path::absolute(right).ok())
            .is_some_and(|(left, right)| left == right),
    }
}

fn attach_quota_history(
    ledger: &mut provider_types::ProviderLedger,
    selection: ProviderSelection,
    work_root: Option<&Path>,
    range: time_range::TimeRange,
) {
    let providers = [
        provider_types::Provider::Claude,
        provider_types::Provider::Codex,
        provider_types::Provider::Agy,
    ]
    .into_iter()
    .filter(|provider| selection.includes(*provider))
    .map(|provider| provider_quota_history(provider, work_root, range))
    .collect();
    ledger.quota_history = Some(quota_history::QuotaHistorySection::new(providers));
}

fn provider_quota_history(
    provider: provider_types::Provider,
    work_root: Option<&Path>,
    range: time_range::TimeRange,
) -> quota_history::ProviderQuotaHistory {
    let Some(work_root) = work_root else {
        return quota_history::ProviderQuotaHistory::unavailable(provider);
    };
    let history = crate::quota::read_history(
        work_root,
        provider.name(),
        range.since.timestamp(),
        range.until.map(|until| until.timestamp()),
    );
    quota_history::ProviderQuotaHistory::from_read(provider, history)
}

fn render_usage_report(report: &sections::Report, json_output: bool) -> Result<()> {
    if json_output {
        return json::print(report);
    }
    sections::render(report);
    Ok(())
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "forward_root_tests.rs"]
mod forward_root_tests;

#[cfg(test)]
mod attribution_contract_tests;
#[cfg(test)]
mod bounded_read_contract_tests;
#[cfg(test)]
#[path = "comparison_tests.rs"]
mod comparison_tests;

#[cfg(test)]
mod codex_scope_children_contract_tests;
