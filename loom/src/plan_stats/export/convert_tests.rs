use chrono::{DateTime, TimeDelta, Utc};
use serde_json::json;

use super::*;
use crate::agy::AGY_MODELS;
use crate::claude::CLAUDE_MODELS;
use crate::codex::CODEX_MODELS;
use crate::language::evidence::LanguageEvidence;
use crate::plan_stats::record::{GateCriterion, SCHEMA_VERSION};
use crate::tokens::TokenUsage;

const MARK: &str = "SENTINEL";

fn record() -> PlanStatsRecord {
    PlanStatsRecord {
        schema_version: SCHEMA_VERSION,
        plan_id: MARK.into(),
        plan_name: MARK.into(),
        project: Some(MARK.into()),
        started_at: DateTime::UNIX_EPOCH,
        ended_at: DateTime::UNIX_EPOCH + TimeDelta::seconds(60),
        wall_secs: 60,
        execution_secs: 20,
        totals: TokenUsage::default(),
        stages: vec![stage_record(MARK)],
        models: Vec::new(),
        languages: None,
        working: None,
        waits: None,
        native_children_unreported: None,
    }
}

fn stage_record(kind: &str) -> StageStats {
    StageStats {
        id: MARK.into(),
        name: MARK.into(),
        stage_type: kind.into(),
        status: MARK.into(),
        started_at: Some(DateTime::UNIX_EPOCH),
        completed_at: Some(DateTime::UNIX_EPOCH + TimeDelta::seconds(20)),
        execution_secs: 20,
        model: Some(MARK.into()),
        effort: Some(MARK.into()),
        phases: Vec::new(),
        tokens: TokenUsage::default(),
        review_rounds: None,
        gates: None,
    }
}

fn model_record(lane: &str, model: &str, effort: &str, agents: u32) -> ModelStats {
    ModelStats {
        lane: lane.into(),
        model: model.into(),
        effort: Some(effort.into()),
        agents,
        tokens: TokenUsage::default(),
    }
}

fn gate_record() -> GateStats {
    GateStats {
        runs: 0,
        failed: 0,
        wall_secs: 0,
        runs_first: 0,
        runs_continued: 0,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 0,
        criteria_run: 0,
        criteria_cached: 0,
        criteria_held: 0,
        criteria_answered: 0,
        held_pass_secs: 0,
        reruns_by_name: 0,
        tests_by_name: 0,
        reruns_whole: 0,
        reruns_unproven: None,
        slowest: vec![GateCriterion {
            label: MARK.into(),
            secs: 9,
            runs: 2,
        }],
        retired_kept: Some(11),
    }
}

#[test]
fn every_listed_model_maps_to_its_lane_and_a_tier() {
    for (name, expected_lane, models) in [
        (CLAUDE_LANE, ExportLane::Claude, CLAUDE_MODELS),
        (CODEX_LANE, ExportLane::Codex, CODEX_MODELS),
        (AGY_LANE, ExportLane::Agy, AGY_MODELS),
    ] {
        let lane = lane(name);
        assert_eq!(lane, expected_lane);
        for model in models {
            assert_ne!(tier(lane, model), ExportTier::Other, "{model}");
        }
    }
}

#[test]
fn a_model_name_maps_by_whole_segment_and_is_never_copied() {
    use ExportLane::{Agy, Claude, Codex};
    use ExportTier::{Neon, Other, Sol, Sonnet};

    for (lane, model, expected) in [
        (Codex, "gpt-6.2-sol", Sol),
        (Claude, "claude-sonnet-5-5", Sonnet),
        (Claude, "sonnet[1m]", Sonnet),
        (Claude, "SENTINEL-model-sonnet", Sonnet),
        (Claude, "unknown", Other),
        (Claude, "other", Other),
        (Claude, "", Other),
        (Codex, "solar", Other),
        (Agy, "NEON/helium", Neon),
        (Codex, "opus_sol-astra", Sol),
    ] {
        assert_eq!(tier(lane, model), expected, "{model}");
    }
    let rows = workers(&[model_record(CLAUDE_LANE, "SENTINEL-model-sonnet", MARK, 1)]);
    assert_eq!(
        serde_json::to_value(rows).unwrap(),
        json!([{ "lane": "claude", "tier": "sonnet", "agents": 1 }])
    );
}

#[test]
fn a_tier_word_of_another_lane_is_other() {
    assert_eq!(tier(ExportLane::Codex, "sonnet"), ExportTier::Other);
    assert_eq!(tier(ExportLane::Claude, "terra"), ExportTier::Other);
    assert_eq!(
        tier(ExportLane::Other, "sonnet-sol-neon"),
        ExportTier::Other
    );
}

#[test]
fn unknown_names_map_to_other() {
    assert_eq!(stage_type("x"), ExportStageType::Other);
    assert_eq!(stage_status("x"), ExportStageStatus::Other);
    assert_eq!(lane("x"), ExportLane::Other);
    assert_eq!(os_family("plan9"), OsFamily::Other);
    assert_eq!(
        stage_type("integration-verify"),
        ExportStageType::IntegrationVerify
    );
    assert_eq!(
        stage_status("needs-adjudication"),
        ExportStageStatus::NeedsAdjudication
    );
    assert_eq!(stage_status("verified"), ExportStageStatus::Completed);
    assert_eq!(stage_status("pending"), ExportStageStatus::WaitingForDeps);
}

#[test]
fn version_core_is_parsed_and_the_rest_marks_development() {
    for (text, major, minor, patch, development) in [
        ("1.2.3", 1, 2, 3, false),
        ("v1.2.3", 1, 2, 3, false),
        ("0.4.1-dev.3+abc1234", 0, 4, 1, true),
        ("v1.2.3+build", 1, 2, 3, true),
        ("1.2", 0, 0, 0, true),
        ("1.2.3.4", 0, 0, 0, true),
        ("x", 0, 0, 0, true),
        ("4294967296.0.0", 0, 0, 0, true),
    ] {
        assert_eq!(
            version_of(text),
            LoomVersion {
                major,
                minor,
                patch,
                development
            },
            "{text}"
        );
    }
}

#[test]
fn phase_secs_sum_closed_spans_and_ignore_open_ones() {
    let start = DateTime::UNIX_EPOCH;
    let spans = [
        (Phase::Contract, Some(1_100)),
        (Phase::Executing, Some(2_900)),
        (Phase::Adjudication, Some(3_900)),
        (Phase::Retry, Some(4_900)),
        (Phase::Waiting, Some(5_900)),
        (Phase::Executing, Some(7_900)),
        (Phase::Executing, Some(-5_000)),
        (Phase::Executing, None),
    ]
    .map(|(phase, millis)| PhaseSpan {
        phase,
        started_at: start,
        ended_at: millis.map(|millis| start + TimeDelta::milliseconds(millis)),
    });
    assert_eq!(
        phase_secs(&spans),
        PhaseSecs {
            contract: 1,
            executing: 9,
            adjudication: 3,
            retry: 4,
            waiting: 5
        }
    );
}

#[test]
fn a_stage_without_recorded_gates_has_no_gates_key() {
    let value = serde_json::to_value(plan(&record())).unwrap();
    let stage = value["stages"][0].as_object().unwrap();
    assert!(!stage.contains_key("gates"), "{stage:?}");
}

#[test]
fn gates_drop_slowest_and_clamp_negative_figures() {
    let record = GateStats {
        runs: 15,
        failed: 2,
        wall_secs: -10,
        runs_first: 1,
        runs_continued: 2,
        runs_confirming: 3,
        runs_forced: 4,
        runs_answered: 5,
        wait_secs: -8,
        criteria_run: 14,
        criteria_cached: 6,
        criteria_held: 7,
        criteria_answered: 8,
        held_pass_secs: -3,
        reruns_by_name: 9,
        tests_by_name: 10,
        reruns_whole: 11,
        reruns_unproven: Some(3),
        ..gate_record()
    };
    assert_eq!(
        serde_json::to_value(gates(&record)).unwrap(),
        json!({
            "runs": 15, "failed": 2, "wall_secs": 0, "criteria_run": 14, "criteria_cached": 6,
            "classes": {
                "runs_first": 1, "runs_continued": 2, "runs_confirming": 3, "runs_forced": 4,
                "runs_answered": 5, "wait_secs": 0, "criteria_held": 7, "criteria_answered": 8,
                "held_pass_secs": 0, "reruns_by_name": 9, "tests_by_name": 10,
                "reruns_whole": 11, "reruns_unproven": 3,
            }
        })
    );
}

#[test]
fn an_unrecorded_unproven_counter_stays_absent() {
    let mut record = GateStats {
        runs: 1,
        runs_first: 1,
        ..gate_record()
    };
    for count in [None, Some(0), Some(3)] {
        record.reruns_unproven = count;
        let classes = serde_json::to_value(gates(&record).classes.unwrap()).unwrap();
        assert_eq!(
            classes.get("reruns_unproven").and_then(Value::as_u64),
            count.map(u64::from)
        );
        assert_eq!(classes.get("reruns_unproven").is_some(), count.is_some());
    }
}

#[test]
fn gates_without_run_classes_leave_the_class_counters_out() {
    let mut record = GateStats {
        runs: 3,
        criteria_run: 7,
        ..gate_record()
    };
    let exported = gates(&record);
    assert_eq!(exported.classes, None);
    assert_eq!(exported.runs, 3);
    assert_eq!(exported.criteria_run, 7);
    let json = serde_json::to_value(exported).unwrap();
    assert!(json.get("classes").is_none());
    assert!(json.get("wait_secs").is_none());

    record.runs_first = 3;
    record.wait_secs = 9;
    let classes = gates(&record).classes.unwrap();
    assert_eq!(classes.runs_first, 3);
    assert_eq!(classes.wait_secs, 9);

    let measured_zero = serde_json::to_value(gates(&gate_record()).classes.unwrap()).unwrap();
    let counters = measured_zero.as_object().unwrap();
    assert_eq!(counters.len(), 12);
    assert!(counters.values().all(|count| count.as_u64() == Some(0)));
}

#[test]
fn workers_are_summed_by_lane_and_tier_and_sorted() {
    let mut record = record();
    record.models = vec![
        model_record(AGY_LANE, "neon", "medium", 5),
        model_record(CLAUDE_LANE, "unknown", "low", 1),
        model_record(CODEX_LANE, "gpt-6.2-sol", "high", 4),
        model_record(CLAUDE_LANE, "sonnet[1m]", "low", 1),
        model_record(CLAUDE_LANE, "claude-sonnet", "high", 2),
        model_record(CLAUDE_LANE, "haiku", "low", 6),
    ];
    let rows: Vec<_> = plan(&record)
        .workers
        .into_iter()
        .map(|row| (row.lane, row.tier, row.agents))
        .collect();
    assert_eq!(
        rows,
        [
            (ExportLane::Claude, ExportTier::Haiku, 6),
            (ExportLane::Claude, ExportTier::Sonnet, 3),
            (ExportLane::Claude, ExportTier::Other, 1),
            (ExportLane::Codex, ExportTier::Sol, 4),
            (ExportLane::Agy, ExportTier::Neon, 5),
        ]
    );
}

#[test]
fn every_project_kind_maps_to_a_language() {
    use LanguageEvidence::*;

    for evidence in [
        Rust, TypeScript, JavaScript, Python, Go, Java, Kotlin, Scala, CSharp, Ruby, Php, Swift,
        Elixir, Cpp, Dart,
    ] {
        assert_ne!(
            language(evidence.project_kind()),
            ExportLanguage::Other,
            "{evidence:?}"
        );
    }
}

#[test]
fn a_stored_language_outside_the_set_is_other_once() {
    let mut record = record();
    record.languages = Some(vec![
        "planted-one".into(),
        "rust".into(),
        "planted-two".into(),
    ]);
    assert_eq!(
        plan(&record).languages,
        Some(vec![ExportLanguage::Rust, ExportLanguage::Other])
    );
}

#[test]
fn unrecorded_review_rounds_and_languages_stay_absent() {
    let mut record = record();
    let exported = plan(&record);
    assert_eq!(exported.languages, None);
    assert_eq!(exported.stages[0].review_rounds, None);
    let json = serde_json::to_value(exported).unwrap();
    assert!(json.get("languages").is_none());
    assert!(json["stages"][0].get("review_rounds").is_none());

    record.languages = Some(vec![]);
    record.stages[0].review_rounds = Some(0);
    let exported = plan(&record);
    assert_eq!(exported.languages, Some(vec![]));
    assert_eq!(exported.stages[0].review_rounds, Some(0));
    let value = serde_json::to_value(exported).unwrap();
    assert_eq!(value["languages"], json!([]));
    assert_eq!(value["stages"][0]["review_rounds"], 0);
}

#[test]
fn stage_counts_match_the_stage_rows() {
    use ExportStageType::*;

    let mut record = record();
    record.wall_secs = -1;
    record.execution_secs = -2;
    record.stages = [
        "knowledge",
        "standard",
        "integration-verify",
        "x",
        "knowledge-distill",
        "standard",
    ]
    .map(stage_record)
    .into();
    record.stages[0].execution_secs = -3;
    let exported = plan(&record);
    assert_eq!(exported.wall_secs, 0);
    assert_eq!(exported.execution_secs, 0);
    assert_eq!(exported.stages[0].execution_secs, 0);
    assert_eq!(
        exported
            .stages
            .iter()
            .map(|stage| stage.stage_type)
            .collect::<Vec<_>>(),
        [
            Knowledge,
            Standard,
            IntegrationVerify,
            Other,
            KnowledgeDistill,
            Standard
        ]
    );
    assert_eq!(
        exported.stage_counts,
        StageCounts {
            standard: 2,
            knowledge: 1,
            integration_verify: 1,
            knowledge_distill: 1,
            other: 1
        }
    );
}

fn assert_strings_are_other(value: &Value) -> usize {
    match value {
        Value::String(text) => {
            assert_eq!(text, "other");
            1
        }
        Value::Array(values) => values.iter().map(assert_strings_are_other).sum(),
        Value::Object(fields) => fields.values().map(assert_strings_are_other).sum(),
        _ => 0,
    }
}

#[test]
fn a_plan_serialises_only_closed_strings() {
    let mut record = record();
    record.models = vec![model_record(MARK, MARK, MARK, 1)];
    record.languages = Some(vec![MARK.into()]);
    record.stages[0].gates = Some(gate_record());
    record.stages[0].phases = vec![PhaseSpan {
        phase: Phase::Contract,
        started_at: DateTime::<Utc>::UNIX_EPOCH,
        ended_at: Some(DateTime::UNIX_EPOCH + TimeDelta::seconds(5)),
    }];
    let value = serde_json::to_value(plan(&record)).unwrap();
    assert_eq!(assert_strings_are_other(&value), 5);
    assert!(!value.to_string().contains(MARK));
}

#[test]
fn a_stage_without_phase_spans_has_no_phase_secs_key() {
    let value = serde_json::to_value(plan(&record())).unwrap();
    let stage = value["stages"][0].as_object().unwrap();
    assert!(!stage.contains_key("phase_secs"), "{stage:?}");

    let mut spanned = record();
    spanned.stages[0].phases = vec![PhaseSpan {
        phase: Phase::Executing,
        started_at: DateTime::UNIX_EPOCH,
        ended_at: None,
    }];
    let value = serde_json::to_value(plan(&spanned)).unwrap();
    assert_eq!(value["stages"][0]["phase_secs"]["executing"], 0);
}

#[test]
fn the_waits_reach_the_export_field_for_field() {
    let sum = |secs, count| WaitSum { secs, count };
    let provider = |base: u64| ProviderWaitStats {
        behind_limit: sum(base + 1, base + 2),
        behind_ceiling: sum(base + 3, base + 4),
        shifted_leading: base + 5,
        shifted_no_room: base + 6,
        shifted_unavailable: base + 7,
    };
    let mut record = record();
    record.waits = Some(WaitStats {
        stages: sum(1, 2),
        claude: provider(10),
        codex: provider(20),
        agy: provider(30),
    });
    record.native_children_unreported = Some(41);
    let exported = plan(&record);

    let expected_sum = |secs, count| ExportWaitSum { secs, count };
    let expected_provider = |base: u64| ExportProviderWaits {
        behind_limit: expected_sum(base + 1, base + 2),
        behind_ceiling: expected_sum(base + 3, base + 4),
        shifted_leading: base + 5,
        shifted_no_room: base + 6,
        shifted_unavailable: base + 7,
    };
    assert_eq!(
        exported.waits,
        Some(ExportWaits {
            stages: expected_sum(1, 2),
            claude: expected_provider(10),
            codex: expected_provider(20),
            agy: expected_provider(30),
        })
    );
    assert_eq!(exported.native_children_unreported, Some(41));
}
