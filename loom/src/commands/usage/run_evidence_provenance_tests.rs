//! Accounting provenance and stage ordering of the run-evidence producer.
//! A child of `run_evidence_tests.rs` (size limit), whose fixtures it reuses.

use super::*;
use crate::commands::usage::comparison_eval;
use crate::commands::usage::provider_report;
use crate::commands::usage::provider_types::{ProviderDiagnostics, ProviderReport};

/// A provider report with no rows: `Partial` when `damaged`, else `Measured`.
fn report(provider: Provider, damaged: bool) -> ProviderReport {
    let diagnostics = ProviderDiagnostics {
        malformed_rows: usize::from(damaged),
        ..ProviderDiagnostics::default()
    };
    provider_report::build(provider, &[], diagnostics)
}

fn claude_ledger(providers: Vec<ProviderReport>) -> ProviderLedger {
    let measured = ProvenanceStatus::MeasuredCanonical;
    ProviderLedger {
        providers,
        ..ledger(vec![row(Provider::Claude, measured, Some(1))])
    }
}

#[test]
fn a_partial_report_of_an_assigned_provider_reads_partial() {
    let assigned = BTreeSet::from([Provider::Claude]);
    let damaged = report(Provider::Claude, true);
    assert_eq!(damaged.completeness.state, CompletenessState::Partial);
    let ledger = claude_ledger(vec![damaged]);
    let tokens = provider_tokens(&ledger, &assigned);

    assert_eq!(
        accounting_provenance(&ledger, &assigned, &tokens),
        AccountingProvenance::Partial
    );
}

#[test]
fn a_partial_report_of_an_unassigned_provider_does_not_change_provenance() {
    let assigned = BTreeSet::from([Provider::Claude]);
    let foreign = report(Provider::Codex, true);
    assert_eq!(foreign.completeness.state, CompletenessState::Partial);
    let ledger = claude_ledger(vec![report(Provider::Claude, false), foreign]);
    let tokens = provider_tokens(&ledger, &assigned);

    assert_eq!(
        accounting_provenance(&ledger, &assigned, &tokens),
        AccountingProvenance::Measured
    );
}

/// A measured Codex row with 40 of `input` cached, writing `write` to cache.
fn codex_row(input: u64, write: Option<u64>) -> NormalizedEvent {
    let measured = ProvenanceStatus::MeasuredCanonical;
    let mut event = row(Provider::Codex, measured, Some(1));
    event.tokens.input_tokens = Some(input);
    event.tokens.fresh_input_tokens = Some(input - 40 - write.unwrap_or(0));
    event.tokens.cache_creation_input_tokens = write;
    event.tokens.cache_read_input_tokens = Some(40);
    event.tokens.resident_input_tokens = Some(input);
    event.tokens.total_tokens = Some(input + 1);
    event
}

/// The comparison reasons for a pair whose two runs both carry `tokens`.
fn codex_comparison_reasons(tokens: &ProviderTokenVector) -> Vec<&'static str> {
    let mut artifact: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/token_optimization/comparison/valid_improvement.json"
    ))
    .unwrap();
    for side in ["baseline", "candidate"] {
        let run = &mut artifact["pairs"][0][side];
        run["assignments"][0]["provider"] = serde_json::json!("codex");
        run["quota_observations"] = serde_json::Value::Null;
        run["provider_tokens"] = serde_json::json!({ "codex": tokens });
    }
    comparison_eval::evaluate(serde_json::from_value(artifact).unwrap()).reason_codes
}

#[test]
fn codex_rows_with_and_without_a_cache_write_sum_to_a_valid_vector() {
    let assigned = BTreeSet::from([Provider::Codex]);
    let rows = vec![codex_row(100, Some(10)), codex_row(60, None)];
    let tokens = provider_tokens(&ledger(rows), &assigned);
    let summed = &tokens[&Provider::Codex];

    assert_eq!(summed.cache_creation_input_tokens, Some(10));
    assert_eq!(summed.fresh_input_tokens, Some(70));
    assert!(!codex_comparison_reasons(summed).contains(&"invalid-token-vector"));
    let silent = provider_tokens(&ledger(vec![codex_row(60, None)]), &assigned);
    assert_eq!(silent[&Provider::Codex].cache_creation_input_tokens, None);
}

/// Creates two stages, each with one open finding, in `order`.
fn finding_ids_created_in(order: [&str; 2]) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    for id in order {
        let created = stage(
            id,
            &[],
            "2026-10-14T06:12:00Z",
            "2026-10-14T06:20:00Z",
            0,
            0,
        );
        create_stage(&created, dir.path()).unwrap();
        write_round(dir.path(), id, &round_with("F-1-1", "major")).unwrap();
    }
    stage_evidence(dir.path(), &day())
        .unwrap()
        .unresolved_findings
        .into_iter()
        .map(|finding| finding.finding_id)
        .collect()
}

#[test]
fn findings_follow_stage_id_order_whatever_the_creation_order() {
    let expected = vec!["stage-a:F-1-1", "stage-b:F-1-1"];

    assert_eq!(finding_ids_created_in(["stage-a", "stage-b"]), expected);
    assert_eq!(finding_ids_created_in(["stage-b", "stage-a"]), expected);
}

#[test]
fn a_straddle_abort_names_the_lowest_straddling_stage_id() {
    for order in [["stage-s", "stage-l"], ["stage-l", "stage-s"]] {
        let dir = TempDir::new().unwrap();
        for id in order {
            let (start, end) = if id == "stage-s" {
                ("2026-10-13T23:50:00Z", "2026-10-14T00:10:00Z")
            } else {
                ("2026-10-14T23:50:00Z", "2026-10-15T00:10:00Z")
            };
            create_stage(&stage(id, &[], start, end, 0, 0), dir.path()).unwrap();
        }
        let error = stage_evidence(dir.path(), &day())
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.contains("stage-l") && error.contains("--until"),
            "{error}"
        );
    }
}

/// A measured agy row: 530 input of which 400 read and 30 written, 50 output.
fn agy_row() -> NormalizedEvent {
    let mut event = row(Provider::Agy, ProvenanceStatus::MeasuredCanonical, Some(50));
    event.source_kind = SourceKind::AgyNative;
    event.tokens = ProviderTokenVector {
        input_tokens: Some(530),
        fresh_input_tokens: Some(100),
        cache_creation_input_tokens: Some(30),
        cache_read_input_tokens: Some(400),
        output_tokens: Some(50),
        thinking_output_tokens: Some(20),
        resident_input_tokens: Some(530),
        total_tokens: Some(580),
        ..ProviderTokenVector::default()
    };
    event
}

#[test]
fn three_provider_rows_sum_and_compare() {
    let assigned = BTreeSet::from([Provider::Claude, Provider::Codex, Provider::Agy]);
    let measured = ProvenanceStatus::MeasuredCanonical;
    let rows = vec![
        row(Provider::Claude, measured, Some(1)),
        codex_row(100, Some(10)),
        agy_row(),
    ];
    let tokens = provider_tokens(&ledger(rows), &assigned);

    assert_eq!(tokens.len(), 3);
    let agy = &tokens[&Provider::Agy];
    assert_eq!(agy.cache_creation_input_tokens, Some(30));
    assert_eq!(agy.fresh_input_tokens, Some(100));
    let mut artifact: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/token_optimization/comparison/valid_improvement.json"
    ))
    .unwrap();
    for side in ["baseline", "candidate"] {
        let run = &mut artifact["pairs"][0][side];
        run["assignments"] = ["claude", "codex", "agy"]
            .iter()
            .map(|provider| serde_json::json!({"provider": provider, "model": "m", "effort": "high"}))
            .collect();
        run["quota_observations"] = serde_json::Value::Null;
        run["provider_tokens"] = serde_json::to_value(&tokens).unwrap();
    }
    let reasons = comparison_eval::evaluate(serde_json::from_value(artifact).unwrap()).reason_codes;
    assert!(!reasons.contains(&"invalid-token-vector"));
}
