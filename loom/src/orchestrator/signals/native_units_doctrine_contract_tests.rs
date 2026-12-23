//! Pins the doctrine of the native-units-and-admission plan on every surface that
//! must carry it: the stage session spawns what the daemon's queue names, the daemon
//! starts every native unit and applies the ladder, and no text promises a bound.
//!
//! The retired sentences are searched in pieces: each is assembled with `concat!`,
//! so a search for the old wording finds nothing in this file.

use std::path::Path;

use super::format::format_signal_content;
use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL,
};
use super::tests::{create_test_session, create_test_stage, create_test_worktree};
use super::types::EmbeddedContext;
use super::units_section::append_units_section;
use crate::agy::AgyLane;
use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers};

const README: &str = include_str!("../../../../README.md");
const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const AGENTS_MD_TEMPLATE: &str = include_str!("../../../../AGENTS.md.template");
const SUBAGENT_PREAMBLE: &str = include_str!("../../../../loom-hooks/_subagent-preamble.txt");
const CODEX_IMPLEMENTERS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/codex-implementers.md");
const AGY_IMPLEMENTERS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/agy-implementers.md");
const PARALLELIZATION: &str =
    include_str!("../../../../skills/loom-plan-writer/references/parallelization.md");
const STAGE_SIZING: &str =
    include_str!("../../../../skills/loom-plan-writer/references/stage-sizing.md");
const AUTHORING_DETAIL: &str =
    include_str!("../../../../skills/loom-plan-writer/references/authoring-detail.md");

const CODEX_HEADING: &str = "## Codex Implementers";
const AGY_HEADING: &str = "## Agy Implementers";
const QUEUE_SENTENCE: &str = "spawn what the queue names, as named";
const QUEUE_WATCH: &str = "loom subagents watch --queue";
const CODEX_REASON: &str = "codex CLI not found";
const AGY_REASON: &str = "agy is not signed in for loom";

/// Wording of the session-side native start, its chains, caps, waves and routing.
/// Matching is case-sensitive on whitespace-collapsed text.
const RETIRED: &[&str] = &[
    concat!("loom subagents start ", "--provider"),
    concat!("--after ", "codex:"),
    concat!("--after ", "agy:"),
    concat!("CHAIN a unit's ", "ordered jobs"),
    concat!("at most 6 ", "running workers"),
    concat!("up to 6 ", "workers at once"),
    concat!("Up to 6 ", "jobs run at once"),
    concat!("Up to 6 ", "units at once"),
    concat!("At most 6 ", "units run at once"),
    concat!("none of ", "the 6 slots"),
    concat!("32 ", "queued"),
    concat!("6 running ", "and 32 queued"),
    concat!("is refused (exit 3). ", "Fixes go to a Claude worker"),
    concat!("full (unscoped) ", "review round"),
    concat!("native worker <unit-id> ", "admitted as"),
    concat!("start it only after ", "`loom request status`"),
    concat!("directs ", "the choice"),
    concat!("directs ", "lane choice"),
    concat!("when Claude is ", "at 75% or more"),
    concat!("at most one ", "routing line"),
    concat!("With Claude under ", "pressure, recommend"),
    concat!("`Routing:` ", "line"),
    concat!("--worker claude:<agent-id> ", "--worker codex"),
    concat!("per Claude subagent ", "in the wave"),
    concat!("WAIT with ", "ONE background"),
    concat!("waves follow ", "real dependencies"),
    concat!("Never slice a list ", "of jobs into waves"),
    concat!("Never slice a list ", "into waves"),
    concat!("PARALLEL ", "FAN-OUT"),
    concat!("reroutes terra- and ", "sol-tier work to sonnet"),
    concat!("--effort ", "xhigh"),
    concat!("start N ", "codex units"),
    concat!("only the stage's main agent ", "can start one"),
];

/// Retired by an earlier plan on the four surfaces that carried them.
const RETIRED_FIRST_IMPLEMENTATIONS: &[&str] = &[
    concat!("write first ", "implementations only"),
    concat!("writes first ", "implementations only"),
];

/// Every doctrine file, whitespace-collapsed, with the name failures print.
fn surfaces() -> Vec<(&'static str, String)> {
    [
        ("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        ("AGENTS.md.template", AGENTS_MD_TEMPLATE),
        ("_subagent-preamble.txt", SUBAGENT_PREAMBLE),
        ("orchestration SKILL.md", ORCHESTRATION_SKILL),
        ("plan-writer SKILL.md", PLAN_WRITER_SKILL),
        ("README.md", README),
        ("loom-lead-engineer.md", LEAD_ENGINEER_AGENT),
        ("codex-implementers.md", CODEX_IMPLEMENTERS),
        ("agy-implementers.md", AGY_IMPLEMENTERS),
        ("parallelization.md", PARALLELIZATION),
        ("stage-sizing.md", STAGE_SIZING),
        ("authoring-detail.md", AUTHORING_DETAIL),
    ]
    .into_iter()
    .map(|(name, text)| (name, collapse_whitespace(text)))
    .collect()
}

/// The section under `heading` in a rendered stage signal, up to the next `## `,
/// whitespace-collapsed.
fn section(
    heading: &str,
    lanes: &[Implementer],
    codex_lane: CodexLane,
    agy_lane: AgyLane,
) -> String {
    let implementers = Implementers::new(lanes.to_vec());
    let mut stage = create_test_stage();
    stage.implementers = implementers.clone();
    let context = EmbeddedContext {
        implementers,
        codex_lane,
        agy_lane,
        ..EmbeddedContext::default()
    };
    let signal = format_signal_content(
        &create_test_session(),
        &stage,
        &create_test_worktree(),
        &[],
        None,
        None,
        &context,
    );
    let at = signal
        .find(heading)
        .unwrap_or_else(|| panic!("signal has no {heading:?} section:\n{signal}"));
    let rest = &signal[at..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    collapse_whitespace(&rest[..end])
}

fn codex_unavailable() -> CodexLane {
    CodexLane::Unavailable(CODEX_REASON.into())
}

fn agy_unavailable() -> AgyLane {
    AgyLane::Unavailable(AGY_REASON.into())
}

/// The sections of a lane that is available: (label, upper-case lane name, text).
fn available_sections() -> Vec<(&'static str, &'static str, String)> {
    use Implementer::{Agy, Claude, Codex};
    let codex =
        |lanes: &[Implementer]| section(CODEX_HEADING, lanes, CodexLane::Native, agy_unavailable());
    vec![
        ("codex native alone", "CODEX", codex(&[Codex])),
        ("codex native with claude", "CODEX", codex(&[Codex, Claude])),
        (
            "agy native alone",
            "AGY",
            section(AGY_HEADING, &[Agy], codex_unavailable(), AgyLane::Native),
        ),
        (
            "agy native with codex native",
            "AGY",
            section(
                AGY_HEADING,
                &[Codex, Agy],
                CodexLane::Native,
                AgyLane::Native,
            ),
        ),
    ]
}

/// The sections of a lane that is unavailable: (label, reason, text).
fn unavailable_sections() -> Vec<(&'static str, &'static str, String)> {
    use Implementer::{Agy, Claude, Codex};
    vec![
        (
            "codex unavailable",
            CODEX_REASON,
            section(
                CODEX_HEADING,
                &[Codex, Claude],
                codex_unavailable(),
                AgyLane::Native,
            ),
        ),
        (
            "agy unavailable",
            AGY_REASON,
            section(
                AGY_HEADING,
                &[Agy, Claude],
                CodexLane::Native,
                agy_unavailable(),
            ),
        ),
    ]
}

/// All six rendered native sections.
fn native_sections() -> Vec<(&'static str, String)> {
    available_sections()
        .into_iter()
        .chain(unavailable_sections())
        .map(|(label, _, text)| (label, text))
        .collect()
}

/// The `## Units` section of a stage with two units, whitespace-collapsed.
fn rendered_units_section() -> String {
    let mut stage = create_test_stage();
    stage.unit_record.units = serde_json::from_value(serde_json::json!([
        {
            "id": "u-parser",
            "owns": ["src/parser.txt"],
            "brief": "briefs/u-parser.md",
            "lane": "haiku",
        },
        {
            "id": "u-report",
            "owns": ["src/report.txt"],
            "brief": "briefs/u-report.md",
            "after": ["u-parser"],
            "lane": "codex terra",
        },
    ]))
    .expect("two valid units");
    let mut content = String::new();
    append_units_section(&mut content, &stage, Path::new("no-such-work-dir"));
    for id in ["u-parser", "u-report"] {
        assert!(content.contains(id), "units section lacks {id}:\n{content}");
    }
    collapse_whitespace(&content)
}

fn assert_holds(name: &str, text: &str, needles: &[&str]) {
    let missing: Vec<_> = needles.iter().filter(|n| !text.contains(**n)).collect();
    assert!(missing.is_empty(), "{name} lacks {missing:?}");
}

fn assert_lacks(name: &str, text: &str, needles: &[&str]) {
    let present: Vec<_> = needles.iter().filter(|n| text.contains(**n)).collect();
    assert!(present.is_empty(), "{name} still holds {present:?}");
}

/// Every `at most <digits>` followed, within three words of the same sentence, by a
/// word that starts with `worker`, `unit` or `job`.
fn worker_bounds(text: &str) -> Vec<String> {
    let raw: Vec<&str> = text.split_whitespace().collect();
    let words: Vec<String> = raw
        .iter()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .collect();
    let mut found = Vec::new();
    for at in 0..words.len().saturating_sub(3) {
        let count = &words[at + 2];
        let is_count = !count.is_empty() && count.chars().all(|c| c.is_ascii_digit());
        if words[at] != "at" || words[at + 1] != "most" || !is_count {
            continue;
        }
        for next in at + 3..words.len().min(at + 6) {
            if ["worker", "unit", "job"]
                .iter()
                .any(|noun| words[next].starts_with(noun))
            {
                found.push(raw[at..=next].join(" "));
                break;
            }
            if raw[next].ends_with(['.', ';']) {
                break;
            }
        }
    }
    found
}

/// Every `machine-wide` with `worker`, `unit`, `job` or `ceiling` within 40 characters.
fn machine_wide_bounds(text: &str) -> Vec<String> {
    const PHRASE: &str = "machine-wide";
    let text = text.to_lowercase();
    text.match_indices(PHRASE)
        .filter_map(|(at, _)| {
            let mut before: Vec<char> = text[..at].chars().rev().take(40).collect();
            before.reverse();
            let before: String = before.into_iter().collect();
            let after: String = text[at + PHRASE.len()..].chars().take(40).collect();
            ["worker", "unit", "job", "ceiling"]
                .iter()
                .any(|noun| before.contains(noun) || after.contains(noun))
                .then(|| format!("{before}{PHRASE}{after}"))
        })
        .collect()
}

/// The units renderer returns early for a stage whose record holds no units, so the
/// stage here holds two, each with an id, a lane and an owned path; the claims file
/// is absent, which leaves both units free to start.
#[test]
fn queue_sentence_on_every_staffing_surface() {
    let skill = collapse_whitespace(ORCHESTRATION_SKILL);
    let units = rendered_units_section();
    for (name, text) in [
        ("orchestration SKILL.md", skill.as_str()),
        ("units section", units.as_str()),
    ] {
        assert_holds(name, text, &[QUEUE_SENTENCE]);
    }
    assert_holds(
        "orchestration SKILL.md",
        &skill,
        &[
            QUEUE_WATCH,
            "Exit 7",
            "Exit 8",
            "loom subagents start --unit-id",
        ],
    );
}

/// Preconditions: each lane is licensed by the stage, so its section renders.
#[test]
fn retired_start_commands_are_absent_from_every_surface() {
    let mut hits = Vec::new();
    for (name, text) in surfaces().into_iter().chain(native_sections()) {
        for phrase in RETIRED.iter().filter(|p| text.contains(**p)) {
            hits.push(format!("{name}: {phrase}"));
        }
    }
    for (name, text) in [
        ("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        ("orchestration SKILL.md", ORCHESTRATION_SKILL),
        ("plan-writer SKILL.md", PLAN_WRITER_SKILL),
        ("codex-implementers.md", CODEX_IMPLEMENTERS),
    ] {
        let text = collapse_whitespace(text);
        for phrase in RETIRED_FIRST_IMPLEMENTATIONS {
            if text.contains(phrase) {
                hits.push(format!("{name}: {phrase}"));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "retired phrases remain:\n{}",
        hits.join("\n")
    );
}

/// Preconditions: the lane is licensed by the stage and available.
#[test]
fn native_sections_say_the_daemon_starts_every_unit() {
    for (label, upper, text) in available_sections() {
        let starter = format!("THE DAEMON STARTS EVERY {upper} UNIT");
        assert_holds(
            label,
            &text,
            &[
                &starter,
                "loom subagents start --unit-id <unit-id> --brief",
                "loom subagents probe --provider",
                "loom subagents status --worker",
            ],
        );
        assert_lacks(
            label,
            &text,
            &["--model", "--effort", "--after", "subagent_type"],
        );
    }
}

/// Preconditions: the lane is licensed by the stage and unavailable with a reason.
#[test]
fn unavailable_lane_leaves_the_placement_to_the_daemon() {
    for (label, reason, text) in unavailable_sections() {
        assert_holds(
            label,
            &text,
            &[
                "UNAVAILABLE",
                reason,
                "another licensed provider",
                "Claude at the equivalent rung",
            ],
        );
        assert_lacks(
            label,
            &text,
            &[
                "loom subagents start",
                "loom-software-engineer",
                "loom-software-developer",
                "subagent_type",
                "sonnet",
            ],
        );
    }
}

/// Preconditions: none; both texts are read as shipped.
#[test]
fn ladder_paragraph_states_what_the_code_applies() {
    for (name, text) in [
        ("orchestration SKILL.md", ORCHESTRATION_SKILL),
        ("README.md", README),
    ] {
        assert_holds(
            name,
            &collapse_whitespace(text),
            &[
                "one rung up on its own provider",
                "luna, terra, sol, astra",
                "never at codex astra",
                "no provider has a count bound by default",
                "ceilings.shift_percent",
                "ceilings.claude_workers",
                "ceilings.codex_workers",
                "ceilings.agy_workers",
                "0 is none",
            ],
        );
    }
}

/// Preconditions: none; the plan-writer skill is matched in lower case.
#[test]
fn plan_writer_says_lane_start_and_after_order() {
    assert_holds(
        "plan-writer SKILL.md",
        &collapse_whitespace(PLAN_WRITER_SKILL).to_lowercase(),
        &[
            "a unit's lane is where it starts",
            "`after` is the only order",
            "no lane is first or default",
            "gpt-6-luna for mechanical work only",
            "luna, terra, sol, astra",
            "one rung up",
        ],
    );
    let codex = collapse_whitespace(CODEX_IMPLEMENTERS);
    assert_holds(
        "codex-implementers.md",
        &codex,
        &[
            "luna, terra, sol, astra",
            "one rung up",
            "`after` is the only order",
        ],
    );
    assert_lacks("codex-implementers.md", &codex, &["xhigh"]);
    assert_lacks("agy-implementers.md", AGY_IMPLEMENTERS, &["xhigh"]);
}

/// Preconditions: none. Each key must have a row in a settings table: a key that only
/// a sentence mentions is not documented.
#[test]
fn readme_documents_ceiling_keys_and_queue_watch() {
    for key in [
        "`ceilings.claude_workers`",
        "`ceilings.codex_workers`",
        "`ceilings.agy_workers`",
        "`ceilings.shift_percent`",
        "`ceilings.max_parallel`",
        "`native.codex_subagents`",
        "`native.agy_subagents`",
    ] {
        assert!(
            README
                .lines()
                .any(|line| line.starts_with('|') && line.contains(key)),
            "README.md has no settings row for {key}"
        );
    }
    assert_holds(
        "README.md",
        &collapse_whitespace(README),
        &[QUEUE_WATCH, "loom subagents probe --provider codex|agy"],
    );
    assert!(
        README
            .lines()
            .any(|line| line.trim_end() == "### Admission and ceilings"),
        "README.md has no section on admission and ceilings"
    );
}

/// Preconditions: none; the orchestration skill must carry the needles and the template must
/// lack the tier flag, both read as installed.
#[test]
fn orchestration_skill_carries_the_queue_needles() {
    let skill = collapse_whitespace(ORCHESTRATION_SKILL);
    assert_holds(
        "orchestration SKILL.md",
        &skill,
        &[
            QUEUE_SENTENCE,
            QUEUE_WATCH,
            "loom subagents start --unit-id <id> --brief <absolute path>",
            "it starts each on the lane its unit names",
            "1500 s deadline",
            "one rung up",
            "gpt-6-luna for mechanical work only",
        ],
    );
    assert_lacks(
        "CLAUDE.md.template",
        &collapse_whitespace(CLAUDE_MD_TEMPLATE),
        &[concat!("--model <ti", "er>")],
    );
}

/// Preconditions: none; the agent text is read as installed.
#[test]
fn lead_engineer_leaves_native_start_to_the_daemon() {
    let text = collapse_whitespace(LEAD_ENGINEER_AGENT);
    assert_holds(
        "loom-lead-engineer.md",
        &text,
        &["Never start a native Codex or agy unit; the daemon starts them."],
    );
    assert_lacks(
        "loom-lead-engineer.md",
        &text,
        &["only the stage's main agent can"],
    );
}

/// Preconditions: the scanners find a bound and pass a lead's limit on its own team.
#[test]
fn no_surface_promises_a_machine_bound() {
    assert_eq!(
        worker_bounds("runs At most 4 running native jobs.").len(),
        1
    );
    assert!(worker_bounds("a lead has at most 3 subagents. Units run.").is_empty());
    assert_eq!(machine_wide_bounds("a machine-wide ceiling").len(), 1);

    let mut hits = Vec::new();
    for (name, text) in surfaces().into_iter().chain(native_sections()) {
        let lower = text.to_lowercase();
        let phrases = ["per machine", "on this machine at once"]
            .into_iter()
            .filter(|phrase| lower.contains(phrase))
            .map(String::from);
        for hit in worker_bounds(&text)
            .into_iter()
            .chain(machine_wide_bounds(&text))
            .chain(phrases)
        {
            hits.push(format!("{name}: {hit}"));
        }
    }
    assert!(
        hits.is_empty(),
        "texts that promise a bound:\n{}",
        hits.join("\n")
    );
}
