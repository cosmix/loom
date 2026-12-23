use serde_json::Value;

use super::*;

// Each table also defines a match that becomes non-exhaustive if its enum grows.
macro_rules! pinned_enum {
    ($table:ident, $name:ident, $kind:ident, { $($variant:ident => $text:literal),+ $(,)? }) => {
        const $table: &[($kind, &str)] = &[$(($kind::$variant, $text)),+];

        fn $name(value: $kind) -> &'static str {
            match value {
                $($kind::$variant => $text),+
            }
        }
    };
}

pinned_enum!(OS_FAMILIES, os_name, OsFamily, {
    Linux => "linux",
    Macos => "macos",
    Freebsd => "freebsd",
    Other => "other",
});
pinned_enum!(STAGE_TYPES, stage_type_name, ExportStageType, {
    Standard => "standard",
    Knowledge => "knowledge",
    IntegrationVerify => "integration-verify",
    KnowledgeDistill => "knowledge-distill",
    Other => "other",
});
pinned_enum!(STAGE_STATUSES, stage_status_name, ExportStageStatus, {
    WaitingForDeps => "waiting-for-deps",
    Queued => "queued",
    Executing => "executing",
    WaitingForInput => "waiting-for-input",
    Blocked => "blocked",
    Completed => "completed",
    NeedsHandoff => "needs-handoff",
    Skipped => "skipped",
    MergeConflict => "merge-conflict",
    CompletedWithFailures => "completed-with-failures",
    MergeBlocked => "merge-blocked",
    NeedsHumanReview => "needs-human-review",
    NeedsAdjudication => "needs-adjudication",
    Other => "other",
});
pinned_enum!(LANES, lane_name, ExportLane, {
    Claude => "claude",
    Codex => "codex",
    Agy => "agy",
    Other => "other",
});
pinned_enum!(TIERS, tier_name, ExportTier, {
    Haiku => "haiku",
    Sonnet => "sonnet",
    Opus => "opus",
    Fable => "fable",
    Luna => "luna",
    Terra => "terra",
    Sol => "sol",
    Astra => "astra",
    Helium => "helium",
    Neon => "neon",
    Carbon => "carbon",
    Other => "other",
});
pinned_enum!(LANGUAGES, language_name, ExportLanguage, {
    Rust => "rust",
    Typescript => "typescript",
    Javascript => "javascript",
    Python => "python",
    Golang => "golang",
    Java => "java",
    Kotlin => "kotlin",
    Scala => "scala",
    Csharp => "csharp",
    Ruby => "ruby",
    Php => "php",
    Swift => "swift",
    Elixir => "elixir",
    Cpp => "cpp",
    Dart => "dart",
    Other => "other",
});

const FIELD_NAMES: &[&str] = &[
    "format_version",
    "exporter",
    "archive",
    "plans",
    "loom_version",
    "os",
    "ceilings",
    "major",
    "minor",
    "patch",
    "development",
    "check_commands",
    "skipped",
    "truncated",
    "wall_secs",
    "execution_secs",
    "stage_counts",
    "stages",
    "workers",
    "languages",
    "standard",
    "knowledge",
    "integration_verify",
    "knowledge_distill",
    "other",
    "stage_type",
    "status",
    "phase_secs",
    "review_rounds",
    "gates",
    "contract",
    "executing",
    "adjudication",
    "retry",
    "waiting",
    "lane",
    "tier",
    "agents",
    "runs",
    "failed",
    "criteria_run",
    "criteria_cached",
    "classes",
    "runs_first",
    "runs_continued",
    "runs_confirming",
    "runs_forced",
    "runs_answered",
    "wait_secs",
    "criteria_held",
    "criteria_answered",
    "held_pass_secs",
    "reruns_by_name",
    "tests_by_name",
    "reruns_whole",
    "reruns_unproven",
    "waits",
    "native_children_unreported",
    "claude",
    "codex",
    "agy",
    "behind_limit",
    "behind_ceiling",
    "shifted_leading",
    "shifted_no_room",
    "shifted_unavailable",
    "secs",
    "count",
];

fn assert_enum<T: Serialize + Copy>(table: &[(T, &str)], name: fn(T) -> &'static str) {
    assert_eq!(table.last().unwrap().1, "other");
    for &(variant, text) in table {
        assert_eq!(name(variant), text);
        assert_eq!(serde_json::to_value(variant).unwrap(), text);
    }
}

#[test]
fn the_serialised_lists_are_pinned() {
    assert_enum(OS_FAMILIES, os_name);
    assert_enum(STAGE_TYPES, stage_type_name);
    assert_enum(STAGE_STATUSES, stage_status_name);
    assert_enum(LANES, lane_name);
    assert_enum(TIERS, tier_name);
    assert_enum(LANGUAGES, language_name);
}

fn names<'a, T>(table: &'a [(T, &'static str)]) -> impl Iterator<Item = &'static str> + 'a {
    table.iter().map(|&(_, name)| name)
}

fn assert_closed_json(value: &Value, strings: &[&str]) {
    match value {
        Value::String(text) => assert!(strings.contains(&text.as_str()), "{text}"),
        Value::Array(values) => {
            for value in values {
                assert_closed_json(value, strings);
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields {
                assert!(FIELD_NAMES.contains(&key.as_str()), "{key}");
                assert_closed_json(value, strings);
            }
        }
        Value::Number(number) => assert!(number.is_u64(), "{number}"),
        Value::Null => panic!("an unrecorded field is written as null"),
        Value::Bool(_) => {}
    }
}

fn recorded_gates() -> ExportGates {
    ExportGates {
        runs: 5,
        failed: 1,
        wall_secs: 20,
        criteria_run: 10,
        criteria_cached: 1,
        classes: Some(ExportRunClasses {
            runs_first: 1,
            runs_continued: 1,
            runs_confirming: 1,
            runs_forced: 1,
            runs_answered: 1,
            wait_secs: 5,
            criteria_held: 1,
            criteria_answered: 1,
            held_pass_secs: 2,
            reruns_by_name: 1,
            tests_by_name: 2,
            reruns_whole: 1,
            reruns_unproven: Some(1),
        }),
    }
}

fn maximal_plan() -> ExportPlan {
    let stages = STAGE_STATUSES
        .iter()
        .zip(STAGE_TYPES.iter().cycle())
        .enumerate()
        .map(|(index, (&(status, _), &(stage_type, _)))| ExportStage {
            stage_type,
            status,
            execution_secs: 21,
            phase_secs: Some(PhaseSecs {
                contract: 5,
                executing: 20,
                adjudication: 5,
                retry: 1,
                waiting: 5,
            }),
            review_rounds: Some(1),
            gates: (index == 0).then(recorded_gates),
        })
        .collect();
    let workers = TIERS
        .iter()
        .zip(LANES.iter().cycle())
        .map(|(&(tier, _), &(lane, _))| ExportWorker {
            lane,
            tier,
            agents: 1,
        })
        .collect();
    ExportPlan {
        wall_secs: 600,
        execution_secs: 294,
        stage_counts: StageCounts {
            standard: 3,
            knowledge: 3,
            integration_verify: 3,
            knowledge_distill: 3,
            other: 2,
        },
        stages,
        workers,
        languages: Some(LANGUAGES.iter().map(|&(language, _)| language).collect()),
        waits: Some(recorded_waits()),
        native_children_unreported: Some(1),
    }
}

fn recorded_waits() -> ExportWaits {
    let zero = ExportWaitSum { secs: 0, count: 0 };
    let provider = ExportProviderWaits {
        behind_limit: zero.clone(),
        behind_ceiling: zero.clone(),
        shifted_leading: 0,
        shifted_no_room: 0,
        shifted_unavailable: 0,
    };
    ExportWaits {
        stages: ExportWaitSum { secs: 10, count: 1 },
        claude: provider.clone(),
        codex: provider.clone(),
        agy: provider,
    }
}

#[test]
fn every_string_of_a_maximal_export_is_in_the_closed_sets() {
    let strings: Vec<_> = names(OS_FAMILIES)
        .chain(names(STAGE_TYPES))
        .chain(names(STAGE_STATUSES))
        .chain(names(LANES))
        .chain(names(TIERS))
        .chain(names(LANGUAGES))
        .collect();
    let plan = maximal_plan();
    let mut without_languages = plan.clone();
    without_languages.languages = None;
    without_languages.waits = None;
    without_languages.native_children_unreported = None;
    let mut export = StatsExport {
        format_version: FORMAT_VERSION,
        exporter: Exporter {
            loom_version: LoomVersion {
                major: 1,
                minor: 2,
                patch: 3,
                development: true,
            },
            os: OsFamily::Other,
            ceilings: Ceilings { check_commands: 4 },
        },
        archive: ExportArchive {
            plans: 2,
            skipped: 0,
            truncated: false,
        },
        plans: vec![plan, without_languages],
    };
    for &(os, _) in OS_FAMILIES {
        export.exporter.os = os;
        assert_closed_json(&serde_json::to_value(&export).unwrap(), &strings);
    }
}

#[test]
fn the_export_types_hold_no_free_text() {
    let types = include_str!("types.rs")
        .split("#[cfg(test)]")
        .next()
        .unwrap();
    for line in types
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
    {
        for forbidden in [
            "String", "PathBuf", "Path", "HashMap", "BTreeMap", "Cow", "&str", "Box<str>",
        ] {
            assert!(!line.contains(forbidden), "{forbidden} in {line}");
        }
    }
}
