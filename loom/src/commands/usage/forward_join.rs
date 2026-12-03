use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::provider_types::{
    NormalizedEvent, Provider, ProviderDiagnostics, ProviderLedger, SourceKind,
};
use super::transcript::{Entry, Scope, Transcript};
use crate::models::forward_receipt::{
    ForwardBackend, ForwardIdentity, ForwardReceipt, ForwardState,
};

#[path = "forward_join_receipts.rs"]
mod receipts;

const FORWARDER_TYPE: &str = "loom-codex-forwarder";
const FORWARDER_SENTINEL: &str = "LOOM-CODEX-FORWARD-ONLY";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ForwardMetadata {
    pub(crate) receipt_id: String,
    pub(crate) backend: ForwardBackend,
    #[serde(skip)]
    pub(crate) backend_id: String,
    pub(crate) state: ForwardState,
}

impl From<&ForwardReceipt> for ForwardMetadata {
    fn from(receipt: &ForwardReceipt) -> Self {
        Self {
            receipt_id: receipt.receipt_id.clone(),
            backend: receipt.backend,
            backend_id: receipt.backend_id.clone(),
            state: receipt.state,
        }
    }
}

/// One loaded forward receipt, reduced to what the Codex scope needs.
#[derive(Debug, Clone)]
pub(crate) struct ReceiptThread {
    pub(crate) thread_id: Option<String>,
    pub(crate) observed_at: DateTime<Utc>,
    pub(crate) stage_id: String,
}

enum Candidate {
    Unique(ForwardMetadata),
    Ambiguous,
}

pub(crate) struct ForwardJoin {
    by_receipt_id: HashMap<String, ForwardMetadata>,
    by_thread_id: HashMap<String, Candidate>,
    load_diagnostics: ProviderDiagnostics,
    receipt_threads: Vec<ReceiptThread>,
}

impl ForwardJoin {
    pub(crate) fn load(root: Option<&Path>) -> Self {
        let mut load_diagnostics = ProviderDiagnostics::default();
        let receipts = receipts::load_root(root, &mut load_diagnostics);
        let mut result = Self {
            by_receipt_id: HashMap::new(),
            by_thread_id: HashMap::new(),
            load_diagnostics,
            receipt_threads: Vec::new(),
        };
        for receipt in receipts {
            result.receipt_threads.push(ReceiptThread {
                thread_id: receipt_thread_id(&receipt),
                observed_at: receipt.observed_at,
                stage_id: receipt.identity.stage_id.clone(),
            });
            let metadata = ForwardMetadata::from(&receipt);
            result
                .by_receipt_id
                .insert(receipt.receipt_id.clone(), metadata.clone());
            if let Some(thread_id) = receipt_thread_id(&receipt) {
                insert_candidate(&mut result.by_thread_id, thread_id, metadata);
            }
        }
        if let Some(root) = root {
            let natives = receipts::native_threads(root, &mut result.load_diagnostics);
            result.receipt_threads.extend(natives);
        }
        result
    }

    pub(crate) fn receipt_threads(&self) -> &[ReceiptThread] {
        &self.receipt_threads
    }

    /// False when the receipts could not be read completely, so no thread set
    /// built from them can be trusted to name every project thread.
    pub(crate) fn scope_available(&self) -> bool {
        let load = &self.load_diagnostics;
        load.forward_receipt_scope_unavailable == 0
            && load.missing_forward_receipt_roots == 0
            && load.truncated_forward_receipt_files == 0
            && load.unreadable_files == 0
    }

    pub(crate) fn join_transcript(&self, transcript: &mut Transcript) {
        transcript.forward_candidate = is_forwarder(transcript);
        transcript.forward_receipt = None;
        let Some((agent_id, stage_id, loom_session_id)) = transcript_identity(transcript) else {
            return;
        };
        let mut matches = HashMap::<String, ForwardMetadata>::new();
        for tool_use_id in completed_tool_uses(transcript) {
            let Ok(identity) = ForwardIdentity::new(
                &transcript.session_id,
                agent_id,
                tool_use_id,
                stage_id,
                loom_session_id,
            ) else {
                continue;
            };
            if let Some(metadata) = self.by_receipt_id.get(&identity.receipt_id()) {
                matches.insert(metadata.receipt_id.clone(), metadata.clone());
            }
        }
        transcript.forward_candidate |= !matches.is_empty();
        if matches.len() == 1 {
            transcript.forward_receipt = matches.into_values().next();
        }
    }

    pub(crate) fn join_ledger(&self, ledger: &mut ProviderLedger) {
        let mut claude = ProviderDiagnostics::default();
        let mut codex = ProviderDiagnostics::default();
        for row in &mut ledger.rows {
            let failure = self.join_row(row);
            let diagnostics = match row.provider {
                Provider::Claude => &mut claude,
                Provider::Codex => &mut codex,
            };
            record_failure(diagnostics, failure);
        }
        for report in &mut ledger.providers {
            report.diagnostics.merge(self.load_diagnostics.clone());
            match report.provider {
                Provider::Claude => report.diagnostics.merge(claude.clone()),
                Provider::Codex => report.diagnostics.merge(codex.clone()),
            }
        }
    }

    fn join_row(&self, row: &mut NormalizedEvent) -> JoinFailure {
        if row.provider == Provider::Claude {
            return self.join_claude_row(row);
        }
        if !matches!(
            row.source_kind,
            SourceKind::CodexDirect | SourceKind::CodexFallback
        ) {
            return JoinFailure::None;
        }
        row.forward_receipt = None;
        if row.codex_thread_conflict {
            return JoinFailure::Conflict;
        }
        let Some(thread_id) = row.codex_thread_id.as_deref() else {
            return JoinFailure::Absent;
        };
        match self.by_thread_id.get(thread_id) {
            Some(Candidate::Unique(metadata)) => {
                row.forward_receipt = Some(metadata.clone());
                JoinFailure::None
            }
            Some(Candidate::Ambiguous) => JoinFailure::Ambiguous,
            None => JoinFailure::Absent,
        }
    }

    fn join_claude_row(&self, row: &mut NormalizedEvent) -> JoinFailure {
        let Some(receipt_id) = row
            .forward_receipt
            .as_ref()
            .map(|metadata| metadata.receipt_id.clone())
        else {
            return if row.forward_candidate {
                JoinFailure::Absent
            } else {
                JoinFailure::None
            };
        };
        match self.by_receipt_id.get(&receipt_id) {
            Some(metadata) => {
                row.forward_receipt = Some(metadata.clone());
                JoinFailure::None
            }
            None => {
                row.forward_receipt = None;
                JoinFailure::Absent
            }
        }
    }
}

#[derive(Clone, Copy)]
enum JoinFailure {
    None,
    Absent,
    Ambiguous,
    Conflict,
}

fn record_failure(diagnostics: &mut ProviderDiagnostics, failure: JoinFailure) {
    match failure {
        JoinFailure::None => {}
        JoinFailure::Absent => diagnostics.forward_identity_absent += 1,
        JoinFailure::Ambiguous => diagnostics.forward_identity_ambiguous += 1,
        JoinFailure::Conflict => diagnostics.forward_identity_conflicts += 1,
    }
}

fn insert_candidate(
    candidates: &mut HashMap<String, Candidate>,
    key: String,
    metadata: ForwardMetadata,
) {
    use std::collections::hash_map::Entry;
    match candidates.entry(key) {
        Entry::Vacant(entry) => {
            entry.insert(Candidate::Unique(metadata));
        }
        Entry::Occupied(mut entry) => {
            entry.insert(Candidate::Ambiguous);
        }
    }
}

fn receipt_thread_id(receipt: &ForwardReceipt) -> Option<String> {
    match receipt.backend {
        ForwardBackend::Companion => receipt.codex_thread_id.clone(),
        ForwardBackend::Direct => Some(receipt.backend_id.clone()),
    }
}

fn transcript_identity(transcript: &Transcript) -> Option<(&str, &str, &str)> {
    if transcript.scope != Scope::Subagent {
        return None;
    }
    Some((
        transcript.agent_id.as_deref()?,
        transcript.stage_id.as_deref()?,
        transcript.loom_session_id.as_deref()?,
    ))
}

fn is_forwarder(transcript: &Transcript) -> bool {
    transcript.scope == Scope::Subagent
        && (transcript.agent_type.as_deref() == Some(FORWARDER_TYPE)
            || transcript
                .first_user_entry
                .as_ref()
                .is_some_and(|entry| entry.text.contains(FORWARDER_SENTINEL)))
}

fn completed_tool_uses(transcript: &Transcript) -> Vec<&str> {
    let mut pending = HashSet::<&str>::new();
    let mut completed = Vec::new();
    for entry in &transcript.entries {
        match entry {
            Entry::Assistant(request) => {
                pending.extend(request.tool_uses.iter().map(|tool| tool.id.as_str()));
            }
            Entry::User(user) => {
                let Some(tool_use_id) = user.tool_use_id.as_deref() else {
                    continue;
                };
                if pending.remove(tool_use_id) && !completed.contains(&tool_use_id) {
                    completed.push(tool_use_id);
                }
            }
        }
    }
    completed
}

#[cfg(test)]
#[path = "forward_join_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "forward_join_native_tests.rs"]
mod native_tests;
