//! Contracts for the compiled-plans doctrine: units replace the worker table,
//! the reason for a lane above the floor sits in `why`, claims and `waive`
//! replace the foundation worker, regenerated paths force no stage edge, the
//! contract writer works beside the implementers, a plan with one standard stage
//! has no integration-verify stage, and the conversion reference that the units
//! error names exists.
//!
//! Retired phrases are built with `concat!` split inside the phrase, so a search
//! of this directory for the retired wording finds nothing here.

use std::path::{Path, PathBuf};

use super::test_prose::{collapse_whitespace, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL};
use crate::plan_check::report::verify_text;

const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const AUTHORING_DETAIL: &str =
    include_str!("../../../../skills/loom-plan-writer/references/authoring-detail.md");
const GROUNDING_PROTOCOLS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/grounding-protocols.md");
const V2_CONTRACTS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/v2-contracts.md");
const BOOKEND_STAGES: &str =
    include_str!("../../../../skills/loom-plan-writer/references/bookend-stages.md");
const CONTRACT_RULES_SOURCE: &str = include_str!("contract/rules.rs");
const V2_SECTION_SOURCE: &str = include_str!("v2_section.rs");

const CONVERSION_REFERENCE: &str = "references/converting-worker-tables.md";
const WORKER_TABLE_HEADER: &str = concat!("Files owned ", "| Shared context");

/// A version 2 plan for a Python service whose one standard stage has no units.
/// Every other field is valid, so schema validation reaches the unit rules.
const PLAN_WITHOUT_UNITS: &str = r#"# PLAN: Store

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Bootstrap"
      summary: "Re-verifies knowledge."
      stage_type: knowledge
      working_dir: "."
      dependencies: []
      acceptance: ["loom knowledge check --strict"]
    - id: store
      name: "Store"
      summary: "Loads the store from disk."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      implementers: ["claude"]
      files: ["src/store/*.py", "tests/store/test_load.py"]
      contracts:
        - id: loads-store
          file: "tests/store/test_load.py"
          test: "test_loads_store"
          runner: pytest
          scenario: "loads one entry"
          rejects: "returns empty"
      acceptance:
        - command: "pytest"
          exclusive: true
      code_review:
        dimensions: ["correctness", "security", "architecture"]
    - id: knowledge-distill
      name: "Distill"
      summary: "Curates knowledge."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["store"]
      acceptance: ["loom knowledge check --strict"]
```

<!-- END loom METADATA -->
"#;

/// Whether `text` holds `phrase`, ignoring how either is wrapped.
fn holds(text: &str, phrase: &str) -> bool {
    collapse_whitespace(text).contains(&collapse_whitespace(phrase))
}

#[track_caller]
fn require(label: &str, text: &str, phrases: &[&str]) {
    for phrase in phrases {
        assert!(
            holds(text, phrase),
            "{label} lacks the required phrase: {phrase}"
        );
    }
}

#[track_caller]
fn require_any(label: &str, text: &str, phrases: &[&str]) {
    assert!(
        phrases.iter().any(|phrase| holds(text, phrase)),
        "{label} holds none of: {phrases:?}"
    );
}

#[track_caller]
fn retire(label: &str, text: &str, phrases: &[&str]) {
    for phrase in phrases {
        assert!(
            !holds(text, phrase),
            "{label} still holds the retired phrase: {phrase}"
        );
    }
}

/// One paragraph (a run of lines between blank lines) holds every phrase.
#[track_caller]
fn require_together(label: &str, text: &str, phrases: &[&str]) {
    assert!(
        text.split("\n\n")
            .any(|block| phrases.iter().all(|phrase| holds(block, phrase))),
        "{label} has no paragraph that holds all of: {phrases:?}"
    );
}

/// The bodies of the yaml fences of a markdown text, nested ones included.
fn yaml_fences(text: &str) -> Vec<String> {
    let mut fences = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        match open.as_mut() {
            Some(_) if trimmed == "```" => fences.extend(open.take()),
            Some(body) => {
                body.push_str(line);
                body.push('\n');
            }
            None if trimmed == "```yaml" => open = Some(String::new()),
            None => {}
        }
    }
    fences
}

/// Rust source with its string-literal line continuations joined, so a sentence
/// that a literal wraps reads as one run of words.
fn joined_literals(source: &str) -> String {
    source.replace("\\\n", " ")
}

fn plan_writer_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate sits in the repository")
        .join("skills/loom-plan-writer")
}

#[test]
fn units_replace_worker_tables() {
    for (label, text) in [
        ("SKILL.md", PLAN_WRITER_SKILL),
        ("authoring-detail.md", AUTHORING_DETAIL),
    ] {
        assert!(
            yaml_fences(text)
                .iter()
                .any(|body| body.contains("units:") && body.contains("lane: haiku")),
            "{label} has no yaml fence with a units block and a haiku lane"
        );
        retire(
            label,
            text,
            &[
                WORKER_TABLE_HEADER,
                concat!("TABLE naming ", "every worker"),
            ],
        );
    }
}

#[test]
fn lane_why_rule_is_taught() {
    // The unit key `why`, in backticks: a Tier cell's `(why: <reason>)` is no match.
    require_together("SKILL.md", PLAN_WRITER_SKILL, &["above the floor", "`why`"]);
    require_together("SKILL.md", PLAN_WRITER_SKILL, &["codex luna", "mechanical"]);
    retire(
        "SKILL.md",
        PLAN_WRITER_SKILL,
        &[concat!("Every row ", "starts at haiku")],
    );
}

#[test]
fn claims_replace_foundation_worker() {
    for (label, text) in [
        ("SKILL.md", PLAN_WRITER_SKILL),
        ("grounding-protocols.md", GROUNDING_PROTOCOLS),
    ] {
        require(label, text, &["waive", "loom stage units amend"]);
        retire(
            label,
            text,
            &[
                concat!("is a FOUNDATION ", "STEP"),
                concat!("a foundation ", "step within"),
            ],
        );
    }
}

#[test]
fn regenerated_paths_are_taught() {
    for (label, text) in [
        ("SKILL.md", PLAN_WRITER_SKILL),
        ("v2-contracts.md", V2_CONTRACTS),
    ] {
        require(label, text, &["regenerated", "web/dist"]);
        require_any(label, text, &["uv.lock", "Cargo.lock"]);
        require_any(label, text, &["go generate", "openapi"]);
        retire(label, text, &[concat!("no stage owns ", "a ledger on")]);
    }
}

#[test]
fn contract_writer_works_beside() {
    retire(
        "contract/rules.rs",
        &joined_literals(CONTRACT_RULES_SOURCE),
        &[concat!("implementation ", "session after")],
    );

    let v2_section = joined_literals(V2_SECTION_SOURCE);
    retire(
        "v2_section.rs",
        &v2_section,
        &[concat!("A contract ", "session wrote")],
    );
    require(
        "v2_section.rs",
        &v2_section,
        &["do not wait for the writer", "works beside you in this"],
    );

    retire(
        "v2-contracts.md",
        V2_CONTRACTS,
        &[concat!("starts the ", "implementation")],
    );
    require("v2-contracts.md", V2_CONTRACTS, &["companion"]);
}

#[test]
fn one_stage_plan_needs_no_iv() {
    for (label, text) in [
        ("SKILL.md", PLAN_WRITER_SKILL),
        ("bookend-stages.md", BOOKEND_STAGES),
    ] {
        require(label, text, &["exactly one standard stage"]);
    }
    retire(
        "SKILL.md",
        PLAN_WRITER_SKILL,
        &[
            concat!("integration-verify   ", "(ALWAYS"),
            concat!("Bookends ", "ordered"),
        ],
    );
}

#[test]
fn stage_session_staffs_from_units() {
    require(
        "loom-orchestration/SKILL.md",
        ORCHESTRATION_SKILL,
        &["units section"],
    );
    retire(
        "loom-orchestration/SKILL.md",
        ORCHESTRATION_SKILL,
        &[concat!("With an ", "`EXECUTION PLAN`")],
    );
    require(
        "loom-lead-engineer.md",
        LEAD_ENGINEER_AGENT,
        &["units section", "share a design decision"],
    );
}

#[test]
fn conversion_reference_states_its_rules() {
    // Read at run time: include_str! would not compile before the file exists.
    let path = plan_writer_dir().join(CONVERSION_REFERENCE);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("the skill does not ship {CONVERSION_REFERENCE}: {e}"));

    require(
        CONVERSION_REFERENCE,
        &text,
        &[
            "Never guess an order",
            "ask the author",
            "IN_PROGRESS-",
            "loom plan verify --strict",
            "Remove the table",
            "Never widen",
            "the diff",
            "Do not commit",
            "pytest",
            "bun test",
            "go test",
        ],
    );
    retire(CONVERSION_REFERENCE, &text, &[WORKER_TABLE_HEADER]);
    require("SKILL.md", PLAN_WRITER_SKILL, &[CONVERSION_REFERENCE]);
}

#[test]
fn verify_names_an_existing_reference() {
    let report = verify_text(None, Path::new("PLAN.md"), PLAN_WITHOUT_UNITS);
    // One error: the rest of the plan is valid, so the missing units caused it.
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    let message = &report.errors[0].message;
    assert!(message.contains("at least one unit"), "{message}");
    assert!(message.contains("/loom-plan-writer"), "{message}");

    let reference = message
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .find(|word| word.starts_with("references/") && word.ends_with(".md"))
        .unwrap_or_else(|| panic!("the error names no reference file: {message}"));
    assert!(
        plan_writer_dir().join(reference).is_file(),
        "the error names {reference}, which the skill does not ship"
    );
    require("SKILL.md", PLAN_WRITER_SKILL, &[reference]);
}
