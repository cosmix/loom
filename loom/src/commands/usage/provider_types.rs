use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub(crate) use super::report_types::{
    FreshStartSummary, StageAttributionSummary, ToolCounts, TurnoverRatios,
};
use super::stream_types::StreamTokenTotals;

pub(crate) const PROVIDER_LEDGER_SCHEMA_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Provider {
    Claude,
    Codex,
}

impl Provider {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SourceKind {
    ClaudeTranscript,
    CodexDirect,
    CodexFallback,
    ExecutionReceipt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ProvenanceStatus {
    MeasuredCanonical,
    DuplicateExact,
    AmbiguousConflict,
    FallbackCoverage,
    Synthetic,
    ZeroUsage,
    UnknownUsage,
}

impl ProvenanceStatus {
    pub(crate) fn is_measured(self) -> bool {
        self == Self::MeasuredCanonical
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum StageAttributionState {
    Known,
    Unknown,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Attribution {
    pub(crate) scope: String,
    pub(crate) role: Option<String>,
    pub(crate) stage_id: Option<String>,
    pub(crate) loom_session_id: Option<String>,
    pub(crate) stage_state: StageAttributionState,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProviderTokenVector {
    pub(crate) input_tokens: Option<u64>,
    pub(crate) fresh_input_tokens: Option<u64>,
    pub(crate) cache_creation_input_tokens: Option<u64>,
    pub(crate) cache_read_input_tokens: Option<u64>,
    pub(crate) cache_write_5m_input_tokens: Option<u64>,
    pub(crate) cache_write_1h_input_tokens: Option<u64>,
    pub(crate) output_tokens: Option<u64>,
    pub(crate) thinking_output_tokens: Option<u64>,
    pub(crate) resident_input_tokens: Option<u64>,
    pub(crate) total_tokens: Option<u64>,
}

impl ProviderTokenVector {
    pub(crate) fn is_zero(&self) -> bool {
        [
            self.input_tokens,
            self.cache_creation_input_tokens,
            self.cache_read_input_tokens,
            self.cache_write_5m_input_tokens,
            self.cache_write_1h_input_tokens,
            self.output_tokens,
            self.thinking_output_tokens,
        ]
        .into_iter()
        .flatten()
        .all(|value| value == 0)
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct NormalizedEvent {
    pub(crate) provider: Provider,
    pub(crate) event_timestamp: DateTime<Utc>,
    pub(crate) source_kind: SourceKind,
    pub(crate) request_id: Option<String>,
    pub(crate) source_ordinal: usize,
    pub(crate) model: String,
    pub(crate) project: String,
    pub(crate) tokens: ProviderTokenVector,
    pub(crate) attribution: Attribution,
    pub(crate) provenance: ProvenanceStatus,
    pub(crate) observation_count: usize,
    pub(crate) changed_usage_fields: usize,
    pub(crate) first_observed_in_range: bool,
    pub(crate) true_fresh_start: Option<bool>,
    pub(crate) tool_names: Vec<String>,
    #[serde(skip)]
    pub(crate) codex_thread_id: Option<String>,
    #[serde(skip)]
    pub(crate) codex_thread_conflict: bool,
    #[serde(skip)]
    pub(crate) forward_candidate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) forward_receipt: Option<super::forward_join::ForwardMetadata>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub(crate) struct MeasuredTotal {
    pub(crate) value: u64,
    pub(crate) measured_rows: usize,
    pub(crate) unknown_rows: usize,
}

impl MeasuredTotal {
    pub(crate) fn add(&mut self, value: Option<u64>) {
        match value {
            Some(value) => {
                self.value = self.value.saturating_add(value);
                self.measured_rows += 1;
            }
            None => self.unknown_rows += 1,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ProviderTotals {
    pub(crate) fresh_input: MeasuredTotal,
    pub(crate) cache_creation: MeasuredTotal,
    pub(crate) cache_read: MeasuredTotal,
    pub(crate) cache_write_5m: MeasuredTotal,
    pub(crate) cache_write_1h: MeasuredTotal,
    pub(crate) output: MeasuredTotal,
    pub(crate) thinking_or_reasoning_output: MeasuredTotal,
    pub(crate) resident_input: MeasuredTotal,
}

impl ProviderTotals {
    pub(crate) fn add(&mut self, tokens: &ProviderTokenVector) {
        self.fresh_input.add(tokens.fresh_input_tokens);
        self.cache_creation.add(tokens.cache_creation_input_tokens);
        self.cache_read.add(tokens.cache_read_input_tokens);
        self.cache_write_5m.add(tokens.cache_write_5m_input_tokens);
        self.cache_write_1h.add(tokens.cache_write_1h_input_tokens);
        self.output.add(tokens.output_tokens);
        self.thinking_or_reasoning_output
            .add(tokens.thinking_output_tokens);
        self.resident_input.add(tokens.resident_input_tokens);
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct CoverageCounts {
    pub(crate) measured_requests: usize,
    pub(crate) measured_responses: usize,
    pub(crate) synthetic_rows: usize,
    pub(crate) zero_rows: usize,
    pub(crate) unknown_usage_rows: usize,
    pub(crate) duplicate_exact_rows: usize,
    pub(crate) ambiguous_rows: usize,
    pub(crate) fallback_coverage_rows: usize,
}

macro_rules! provider_diagnostics {
    (
        before: [$($(#[$bm:meta])* $b:ident),* $(,)?],
        streams: [$s1:ident, $s2:ident],
        after: [$($(#[$am:meta])* $a:ident),* $(,)?]
    ) => {
        #[derive(Debug, Clone, Default, Serialize)]
        pub(crate) struct ProviderDiagnostics {
            $($(#[$bm])* pub(crate) $b: usize,)*
            pub(crate) $s1: StreamTokenTotals,
            pub(crate) $s2: StreamTokenTotals,
            $($(#[$am])* pub(crate) $a: usize,)*
        }

        impl ProviderDiagnostics {
            pub(crate) fn merge(&mut self, other: Self) {
                $(self.$b += other.$b;)*
                self.$s1.merge(other.$s1);
                self.$s2.merge(other.$s2);
                $(self.$a += other.$a;)*
            }
        }
    };
}

provider_diagnostics!(
    before: [
        files_seen,
        missing_roots,
        unreadable_files,
        malformed_rows,
        missing_timestamp_rows,
        invalid_thinking_rows,
        invalid_token_rows,
        invalid_cache_relations,
        total_token_mismatches,
        streamed_messages,
        stream_first_last_changes,
        stream_changed_fields,
    ],
    streams: [stream_first_observed, stream_terminal_observed],
    after: [
        fallback_duplicate_snapshots,
        mixed_schema_files,
        unknown_fallback_relations,
        receipt_files_seen,
        malformed_receipts,
        unsupported_receipt_versions,
        unattributable_receipts,
        forward_receipt_files_seen,
        malformed_forward_receipts,
        truncated_forward_receipt_files,
        missing_forward_receipt_roots,
        forward_receipt_scope_unavailable,
        forward_identity_absent,
        forward_identity_ambiguous,
        forward_identity_conflicts,
        /// Session records of the selected work that name a transcript the report
        /// did not read.
        missed_session_transcripts,
        /// Session records (or the session directory) that could not be read.
        unreadable_session_records,
        /// Codex rows removed because no forward receipt of this project names
        /// their thread.
        foreign_codex_rows,
        /// Receipt threads in the window that no kept Codex row carries.
        missing_forward_threads,
        /// In-window forward receipts that carry no thread id.
        unthreaded_forward_receipts,
        /// 1 when the receipts could not be read, so the Codex scope is unknown.
        codex_scope_unavailable,
        /// Rollout files whose thread could not be established for this selection.
        codex_unknown_file_identity,
        /// Threads claimed by more than one stage in a stage selection.
        ambiguous_forward_threads,
        /// Execution receipts without stage identity excluded from a stage selection.
        unscoped_execution_receipts,
        selection_unavailable,
    ]
);

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Distribution {
    pub(crate) count: usize,
    pub(crate) min: Option<u64>,
    pub(crate) p50: Option<u64>,
    pub(crate) p95: Option<u64>,
    pub(crate) max: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct GroupTotals {
    pub(crate) key: String,
    pub(crate) responses: usize,
    pub(crate) totals: ProviderTotals,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ProviderGroupings {
    pub(crate) models: Vec<GroupTotals>,
    pub(crate) projects: Vec<GroupTotals>,
    pub(crate) scopes: Vec<GroupTotals>,
    pub(crate) roles: Vec<GroupTotals>,
    pub(crate) days: Vec<GroupTotals>,
    pub(crate) iso_weeks: Vec<GroupTotals>,
    pub(crate) stages: Vec<GroupTotals>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ProviderReport {
    pub(crate) provider: Provider,
    pub(crate) coverage: CoverageCounts,
    pub(crate) totals: ProviderTotals,
    pub(crate) fallback_coverage_totals: ProviderTotals,
    pub(crate) groupings: ProviderGroupings,
    pub(crate) request_length_distribution: Distribution,
    pub(crate) resident_context_distribution: Distribution,
    pub(crate) fresh_starts: FreshStartSummary,
    pub(crate) tools: ToolCounts,
    pub(crate) stage_attribution: StageAttributionSummary,
    pub(crate) turnover: TurnoverRatios,
    pub(crate) diagnostics: ProviderDiagnostics,
    pub(crate) completeness: super::completeness::Completeness,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ProviderLedger {
    pub(crate) schema_version: u16,
    pub(crate) range: TimeRangeView,
    pub(crate) providers: Vec<ProviderReport>,
    pub(crate) rows: Vec<NormalizedEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) quota_history: Option<super::quota_history::QuotaHistorySection>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct TimeRangeView {
    pub(crate) since: DateTime<Utc>,
    pub(crate) until: Option<DateTime<Utc>>,
}
