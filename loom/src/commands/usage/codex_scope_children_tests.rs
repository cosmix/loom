use std::path::{Path, PathBuf};

use chrono::TimeZone;
use sha2::{Digest, Sha256};

use super::*;
use crate::commands::usage::agy_provider;
use crate::commands::usage::completeness::{assess, notes, CompletenessState};
use crate::commands::usage::native_threads::UnreportedChildren;
use crate::commands::usage::provider_types::{
    Attribution, CoverageCounts, ProvenanceStatus, ProviderTokenVector, StageAttributionState,
};

const STAGE: &str = "orders-api";

/// The child's start; its millisecond part tells an exact cutoff from one of
/// whole seconds.
fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 14, 10, 10, 0).unwrap() + Duration::milliseconds(900)
}

fn range() -> TimeRange {
    TimeRange {
        since: start() - Duration::minutes(10),
        until: None,
    }
}

/// A row of 100 input and 20 output tokens, written in directory `project`.
fn row(thread: &str, at: DateTime<Utc>, project: &str) -> NormalizedEvent {
    NormalizedEvent {
        provider: Provider::Codex,
        event_timestamp: at,
        source_kind: SourceKind::CodexFallback,
        request_id: None,
        source_ordinal: 0,
        model: "gpt".to_owned(),
        project: project.to_owned(),
        tokens: ProviderTokenVector {
            resident_input_tokens: Some(100),
            output_tokens: Some(20),
            ..ProviderTokenVector::default()
        },
        attribution: Attribution {
            scope: "main".to_owned(),
            role: None,
            stage_id: None,
            loom_session_id: None,
            stage_state: StageAttributionState::Unknown,
        },
        provenance: ProvenanceStatus::MeasuredCanonical,
        observation_count: 1,
        changed_usage_fields: 0,
        first_observed_in_range: false,
        true_fresh_start: None,
        tool_names: Vec::new(),
        codex_thread_id: Some(thread.to_owned()),
        codex_thread_conflict: false,
    }
}

fn thread_ids(rows: &[NormalizedEvent]) -> Vec<&str> {
    rows.iter()
        .filter_map(|row| row.codex_thread_id.as_deref())
        .collect()
}

/// An index of `STAGE` with the worker thread-a and its child thread-a-c.
fn index() -> NativeThreads {
    let thread = |id: &str, not_before| StageThread {
        thread_id: id.to_owned(),
        observed_at: start(),
        stage_id: STAGE.to_owned(),
        not_before,
    };
    let mut index = NativeThreads::default();
    index.threads.push(thread("thread-a", None));
    index.threads.push(thread("thread-a-c", Some(start())));
    index.stages.push(STAGE.to_owned());
    index
}

fn scope(index: &NativeThreads) -> CodexScope {
    let stages = HashSet::from([STAGE.to_owned()]);
    CodexScope::for_selection(false, index, &range(), Some(&stages))
}

#[test]
fn a_childs_rows_are_kept() {
    let mut rows = vec![
        row("thread-a", start(), STAGE),
        row("thread-a-c", start(), STAGE),
        row("thread-a-c", start() + Duration::minutes(3), STAGE),
    ];

    let outcome = apply(&scope(&index()), &mut rows);

    assert_eq!(thread_ids(&rows), ["thread-a", "thread-a-c", "thread-a-c"]);
    assert_eq!(outcome, ScopeOutcome::default());
}

#[test]
fn a_childs_replayed_rows_are_dropped_and_counted() {
    let before = start() - Duration::milliseconds(800);
    let mut rows = vec![
        row("thread-a", before, STAGE),
        // constructed: no observed version replays figures
        row("thread-a-c", before, STAGE),
        row("thread-a-c", start() + Duration::milliseconds(1), STAGE),
    ];

    let outcome = apply(&scope(&index()), &mut rows);

    assert_eq!(thread_ids(&rows), ["thread-a", "thread-a-c"]);
    let expected = ScopeOutcome {
        replayed_rows: 1,
        ..ScopeOutcome::default()
    };
    assert_eq!(outcome, expected);
}

#[test]
fn a_rollout_of_an_unnamed_thread_stays_foreign() {
    let mut rows = vec![
        row("thread-a", start(), STAGE),
        row("thread-a-c", start(), STAGE),
        row("thread-x", start(), STAGE),
    ];

    let outcome = apply(&scope(&index()), &mut rows);

    assert_eq!(thread_ids(&rows), ["thread-a", "thread-a-c"]);
    assert_eq!(outcome.foreign_rows, 1);
    assert_eq!(outcome.replayed_rows, 0);
}

#[test]
fn a_foreign_row_in_a_stage_worktree_is_shown_as_unattributed() {
    for selected in [Some(HashSet::from([STAGE.to_owned()])), None] {
        for (project, expected) in [(STAGE, (1, 120)), ("other-project", (0, 0))] {
            let scope = CodexScope::for_selection(false, &index(), &range(), selected.as_ref());
            let mut rows = vec![
                row("thread-a", start(), STAGE),
                row("thread-x", start(), project),
            ];

            let outcome = apply(&scope, &mut rows);

            assert_eq!(thread_ids(&rows), ["thread-a"]);
            assert_eq!(outcome.foreign_rows, 1);
            let unattributed = (outcome.unattributed_rows, outcome.unattributed_tokens);
            assert_eq!(unattributed, expected);
        }
    }
}

#[test]
fn a_fallback_row_beside_direct_rows_adds_no_unattributed_tokens() {
    let mut fallback = row("thread-x", start(), STAGE);
    fallback.provenance = ProvenanceStatus::FallbackCoverage;
    let mut rows = vec![row("thread-x", start(), STAGE), fallback];

    let outcome = apply(&scope(&index()), &mut rows);

    assert_eq!(outcome.unattributed_rows, 2);
    assert_eq!(outcome.unattributed_tokens, 120);
}

#[test]
fn the_report_names_unreported_children_and_replay() {
    let mut index = index();
    let silent = UnreportedChildren { codex: 1, agy: 4 };
    index.unreported_children = BTreeMap::from([(STAGE.to_owned(), silent)]);
    let mut rows = vec![
        row("thread-a", start(), STAGE),
        // constructed: no observed version replays figures
        row("thread-a-c", start() - Duration::minutes(2), STAGE),
        row("thread-a-c", start() - Duration::minutes(1), STAGE),
        row("thread-a-c", start(), STAGE),
        row("thread-x", start(), STAGE),
    ];
    let mut diagnostics = ProviderDiagnostics::default();
    apply(&scope(&index), &mut rows).copy_to(&mut diagnostics);

    let expected = [
        "1 subagent(s) of native workers reported no token figures of their own; their tokens \
         are not in these totals",
        "2 rollout row(s) a subagent replayed from its parent's history were not counted",
        "1 row(s), 120 tokens, of Codex rollouts written in a stage worktree belong to no unit \
         or reported subagent; they are in no unit's total",
    ];
    assert_eq!(notes(&diagnostics), expected);
    let completeness = assess(&CoverageCounts::default(), &diagnostics);
    assert_eq!(completeness.state, CompletenessState::Partial);
    assert_eq!(completeness.reasons, ["subagent-tokens-unreported"]);

    ScopeOutcome::default().copy_to(&mut diagnostics);
    assert!(notes(&diagnostics).is_empty());
    let completeness = assess(&CoverageCounts::default(), &diagnostics);
    assert_eq!(completeness.state, CompletenessState::Measured);
}

/// An agy invocation of `STAGE` with one child and no usage of it.
fn seed_agy_child(work: &Path) {
    use crate::native_worker::model::{
        NativeEvent, NativeManifest, Provider as WorkerProvider, NATIVE_DEADLINE_SECS,
    };
    use crate::native_worker::store::{create_invocation, EventLog};

    let manifest = NativeManifest {
        v: 1,
        stage_id: STAGE.into(),
        unit_id: "unit-agy".into(),
        invocation_id: "inv-0123456789abcdef0123456789abcdef".into(),
        owner_session_id: "session-1".into(),
        workspace_root: work.to_path_buf(),
        brief_path: PathBuf::from("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: WorkerProvider::Agy,
        subagents: true,
        subagents_off: None,
    };
    let dir = create_invocation(work, &manifest, b"brief").unwrap();
    let child = NativeEvent::Child {
        id: "agy-child".into(),
        title: None,
        parent: None,
        live: true,
    };
    EventLog::open(&dir).unwrap().append(child).unwrap();
}

#[test]
fn an_agy_child_without_figures_is_in_the_agy_report() {
    let work = tempfile::tempdir().unwrap();
    seed_agy_child(work.path());
    let index = NativeThreads::load(Some(work.path()));

    for (stage, unreported) in [(STAGE, 1), ("other", 0)] {
        let stages = HashSet::from([stage.to_owned()]);
        let (_, diagnostics) = agy_provider::normalize(&index, &range(), Some(&stages));
        assert_eq!(diagnostics.unreported_child_tokens, unreported, "{stage}");
        let scope = CodexScope::for_selection(false, &index, &range(), Some(&stages));
        assert_eq!(apply(&scope, &mut Vec::new()).unreported_children, 0);
    }
}
