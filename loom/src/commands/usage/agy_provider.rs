//! Agy worker usage as provider rows. Loom's own native-worker journal is the
//! source: one `Usage` event per answered prompt, attributed to its stage.

use std::collections::HashSet;

use super::native_threads::{NativeThreads, StageUsage};
use super::provider_normalization::project_basename;
use super::provider_types::{
    Attribution, NormalizedEvent, ProvenanceStatus, Provider, ProviderDiagnostics,
    ProviderTokenVector, SourceKind, StageAttributionState,
};
use super::time_range::TimeRange;

pub(super) fn normalize(
    threads: &NativeThreads,
    range: &TimeRange,
    selected_stages: Option<&HashSet<String>>,
) -> (Vec<NormalizedEvent>, ProviderDiagnostics) {
    let mut diagnostics = ProviderDiagnostics {
        unreadable_files: threads.unreadable_agy_files,
        missing_roots: usize::from(threads.root_absent()),
        ..ProviderDiagnostics::default()
    };
    let mut invocations = HashSet::new();
    let mut rows = Vec::new();
    for usage in &threads.agy_usage {
        let selected = selected_stages.is_none_or(|stages| stages.contains(&usage.stage_id));
        if !selected || !range.includes(usage.row.at) {
            continue;
        }
        invocations.insert(usage.row.invocation_id.as_str());
        let tokens = token_vector(usage);
        if usage.row.thought > usage.row.output {
            diagnostics.invalid_thinking_rows += 1;
        }
        rows.push(row(usage, tokens));
    }
    diagnostics.files_seen = invocations.len();
    (rows, diagnostics)
}

fn token_vector(usage: &StageUsage) -> ProviderTokenVector {
    let row = &usage.row;
    let input = row
        .input
        .saturating_add(row.cache_read)
        .saturating_add(row.cache_write);
    ProviderTokenVector {
        input_tokens: Some(input),
        fresh_input_tokens: Some(row.input),
        cache_creation_input_tokens: Some(row.cache_write),
        cache_read_input_tokens: Some(row.cache_read),
        cache_write_5m_input_tokens: None,
        cache_write_1h_input_tokens: None,
        output_tokens: Some(row.output),
        // Thought is part of output; a larger value cannot be, so it stays unknown.
        thinking_output_tokens: (row.thought <= row.output).then_some(row.thought),
        resident_input_tokens: Some(input),
        total_tokens: Some(input.saturating_add(row.output)),
    }
}

fn row(usage: &StageUsage, tokens: ProviderTokenVector) -> NormalizedEvent {
    let source = &usage.row;
    let provenance = if tokens.is_zero() {
        ProvenanceStatus::ZeroUsage
    } else {
        ProvenanceStatus::MeasuredCanonical
    };
    NormalizedEvent {
        provider: Provider::Agy,
        event_timestamp: source.at,
        source_kind: SourceKind::AgyNative,
        request_id: Some(format!("{}:{}", source.invocation_id, source.turn_id)),
        source_ordinal: usize::try_from(source.seq).unwrap_or(usize::MAX),
        model: if source.model.is_empty() {
            "unknown".to_owned()
        } else {
            source.model.clone()
        },
        project: project_basename(Some(&source.workspace_root)),
        tokens,
        attribution: Attribution {
            scope: "main".to_owned(),
            role: Some("agy".to_owned()),
            stage_id: Some(usage.stage_id.clone()),
            loom_session_id: None,
            stage_state: StageAttributionState::Known,
        },
        provenance,
        observation_count: 1,
        changed_usage_fields: 0,
        first_observed_in_range: false,
        true_fresh_start: None,
        tool_names: Vec::new(),
        codex_thread_id: None,
        codex_thread_conflict: false,
    }
}

#[cfg(test)]
#[path = "agy_provider_tests.rs"]
mod tests;
