//! Contracts for the tail-and-shape doctrine (decisions E1 to E7): the shape and
//! worker rules, one worker per independent piece, the floor lanes, the gate that
//! runs itself, the one dispute wait, the replacement without contract ids, the
//! scoped acceptance and the logic probe beside the first review round.
//!
//! Retired phrases are built with `concat!` split inside the phrase, so a search
//! of this directory for the retired wording finds nothing here.

use super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_stable_prefix,
};
use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL,
};
use super::v2_section::append_v2_section;
use crate::models::stage::{Stage, StageType};

const README: &str = include_str!("../../../../README.md");
const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const CODE_REVIEW_SKILL: &str = include_str!("../../../../skills/loom-code-review/SKILL.md");
const AUTHORING_DETAIL: &str =
    include_str!("../../../../skills/loom-plan-writer/references/authoring-detail.md");
const GROUNDING_PROTOCOLS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/grounding-protocols.md");
const STAGE_SIZING: &str =
    include_str!("../../../../skills/loom-plan-writer/references/stage-sizing.md");
const CODEX_IMPLEMENTERS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/codex-implementers.md");
const V2_CONTRACTS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/v2-contracts.md");
const BOOKEND_STAGES: &str =
    include_str!("../../../../skills/loom-plan-writer/references/bookend-stages.md");
const PLAN_TEMPLATE: &str =
    include_str!("../../../../skills/loom-plan-writer/references/plan-template.md");
const VERIFICATION_RULES: &str =
    include_str!("../../../../skills/loom-plan-writer/references/verification-rules.md");
const LOGIC_PROBE: &str =
    include_str!("../../../../skills/loom-orchestration/references/logic-probe.md");

type Surface = (&'static str, String);

fn surface(label: &'static str, text: &str) -> Surface {
    (label, text.to_string())
}

/// Every phrase appears, whitespace collapsed, in every surface.
fn require(surfaces: &[Surface], phrases: &[&str]) {
    for (label, text) in surfaces {
        let text = collapse_whitespace(text);
        for phrase in phrases {
            let phrase = collapse_whitespace(phrase);
            assert!(
                text.contains(&phrase),
                "{label} lacks the required phrase: {phrase}"
            );
        }
    }
}

/// Every phrase appears, case-insensitively and whitespace collapsed, in every surface.
fn require_ignoring_case(surfaces: &[Surface], phrases: &[&str]) {
    for (label, text) in surfaces {
        let text = collapse_whitespace(text).to_lowercase();
        for phrase in phrases {
            let phrase = collapse_whitespace(phrase).to_lowercase();
            assert!(
                text.contains(&phrase),
                "{label} lacks the required phrase: {phrase}"
            );
        }
    }
}

/// No phrase appears, whitespace collapsed, in any surface.
fn retire(surfaces: &[Surface], phrases: &[&str]) {
    for (label, text) in surfaces {
        let text = collapse_whitespace(text);
        for phrase in phrases {
            let phrase = collapse_whitespace(phrase);
            assert!(
                !text.contains(&phrase),
                "{label} still holds the retired phrase: {phrase}"
            );
        }
    }
}

/// The `## Review Gate` section of a v2 stage signal of the given type: from
/// the heading line up to the next level-2 heading.
fn review_gate(stage_type: StageType, description: Option<&str>) -> String {
    let work_dir = tempfile::tempdir().expect("create a temporary work dir");
    let stage = Stage {
        id: "doctrine".to_string(),
        plan_version: 2,
        stage_type,
        description: description.map(str::to_string),
        ..Stage::default()
    };
    let mut signal = String::new();
    append_v2_section(&mut signal, &stage, work_dir.path());
    let start = signal
        .match_indices("## Review Gate\n")
        .map(|(index, _)| index)
        .find(|&index| index == 0 || signal[..index].ends_with('\n'))
        .expect("a v2 stage signal renders a `## Review Gate` section");
    let body = &signal[start + "## Review Gate\n".len()..];
    let end = body.find("\n## ").map_or(body.len(), |index| index + 1);
    body[..end].to_string()
}

fn standard_gate() -> Surface {
    (
        "the review gate of a standard stage",
        review_gate(StageType::Standard, None),
    )
}

fn iv_gate() -> Surface {
    (
        "the review gate of an integration-verify stage",
        review_gate(StageType::IntegrationVerify, None),
    )
}

fn stable_prefixes() -> [Surface; 3] {
    [
        ("generate_stable_prefix", generate_stable_prefix()),
        (
            "generate_integration_verify_stable_prefix",
            generate_integration_verify_stable_prefix(),
        ),
        (
            "generate_knowledge_distill_stable_prefix",
            generate_knowledge_distill_stable_prefix(),
        ),
    ]
}

#[test]
fn plan_writer_surfaces_state_the_shape_and_worker_rules() {
    require(
        &[surface(
            "skills/loom-plan-writer/SKILL.md",
            PLAN_WRITER_SKILL,
        )],
        &[
            "PLAN FOR THE SHORTEST CRITICAL PATH",
            "ONE WORKER PER INDEPENDENT PIECE",
            "skeleton stage",
            "dependency_why",
            "A stage owns one checkout",
            "the one place where a body may be a stub",
            "replaced by stage",
        ],
    );
    require(
        &[surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE)],
        &["A skeleton stage of a plan is the one exception"],
    );
    retire(
        &[
            surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
            surface("references/authoring-detail.md", AUTHORING_DETAIL),
            surface("references/grounding-protocols.md", GROUNDING_PROTOCOLS),
            surface("references/stage-sizing.md", STAGE_SIZING),
        ],
        &[
            concat!("STAGES ARE ", "EXPENSIVE"),
            concat!("Stage Necessity ", "Test"),
            concat!("AS FEW ", "SUBAGENTS"),
            concat!("1.25 ", "times"),
            concat!("Merge task ", "B"),
        ],
    );
}

#[test]
fn delegation_surfaces_state_one_worker_per_piece() {
    require_ignoring_case(
        &[
            surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        ],
        &["one worker per independent piece"],
    );
    retire(
        &[
            surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
            surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
        ],
        &[
            concat!("as FEW ", "subagents"),
            concat!("as few subagents ", "as possible"),
            concat!("Group small tasks into ", "ONE subagent"),
        ],
    );
    retire(
        &[surface("README.md", README)],
        &[concat!("as few workers as ", "the work allows")],
    );
    let lead = [surface("agents/loom-lead-engineer.md", LEAD_ENGINEER_AGENT)];
    retire(&lead, &[concat!("Group small tasks into ", "one member")]);
    require_ignoring_case(&lead, &["independent piece"]);
}

#[test]
fn floor_lanes_name_luna_and_helium_with_a_stated_reason() {
    let plan_writer = surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL);
    let orchestration = surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL);
    let template = surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE);
    let codex = surface("references/codex-implementers.md", CODEX_IMPLEMENTERS);
    require(
        std::slice::from_ref(&plan_writer),
        &[
            "`codex luna`",
            "`agy helium`",
            "mechanical work only",
            "above the floor has a non-empty `why`",
        ],
    );
    require(
        &[orchestration.clone(), template.clone()],
        &["gpt-6-luna for mechanical work only"],
    );
    require(
        &[plan_writer.clone(), orchestration.clone(), codex.clone()],
        &["luna, terra, sol, astra", "one rung up"],
    );
    require(
        std::slice::from_ref(&orchestration),
        &["one rung up on its own provider"],
    );
    require(
        std::slice::from_ref(&template),
        &["when the lower tiers fail or on explicit request"],
    );
    retire(
        &[plan_writer, orchestration, template, codex],
        &[
            concat!("gpt-6.3-astra or ", "gpt-6-luna"),
            concat!("Use gpt-6-luna ", "only"),
            concat!("`codex astra` or ", "`codex luna`"),
            concat!("`gpt-6.3-astra` or ", "`gpt-6-luna`"),
            concat!("write first implementations ", "only"),
            concat!("writes first implementations ", "only"),
            concat!("same pieces ", "as terra"),
        ],
    );
}

/// The surfaces that must hold none of the retired gate wording.
fn gate_surfaces() -> Vec<Surface> {
    let mut surfaces = vec![
        surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
        surface("references/v2-contracts.md", V2_CONTRACTS),
        surface("references/bookend-stages.md", BOOKEND_STAGES),
        surface("references/plan-template.md", PLAN_TEMPLATE),
        surface("README.md", README),
        standard_gate(),
        iv_gate(),
    ];
    surfaces.extend(stable_prefixes());
    surfaces
}

/// The retired gate wording: one full check run by hand next to the last
/// review, a refused earlier check, and a completion that keeps old results.
const GATE_RETIRED: [&str; 15] = [
    concat!("beside the final ", "review"),
    concat!("once beside ", "the final"),
    concat!("Never run a ", "second full"),
    concat!("no `loom check` ", "runs between"),
    concat!("refuses a full run ", "earlier"),
    concat!("loom refuses ", "it earlier"),
    concat!("ONCE, ", "beside"),
    concat!("criteria are re-checked ", "with"),
    concat!("the daemon starts ", "the full check"),
    concat!("runs again only ", "what a change"),
    concat!("the review runs ", "beside it"),
    concat!("as soon as the contract ", "tests compile"),
    concat!("Continue to the ", "re-review, then"),
    concat!("acceptance criteria pass ", "AGAIN"),
    concat!("Give reviewers the ", "check summaries"),
];

#[test]
fn gate_doctrine_agrees_on_every_surface() {
    require(
        &[
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
            ("generate_stable_prefix", generate_stable_prefix()),
        ],
        &[
            "The gate runs itself. When your last worker returns, the daemon starts the stage's gate.",
            "only the checks that failed run again",
            "--rerun",
        ],
    );
    require(
        &[standard_gate(), iv_gate()],
        &["review comes first and the gate after it"],
    );
    let iv_prefix = generate_integration_verify_stable_prefix();
    require(
        &[surface(
            "generate_integration_verify_stable_prefix",
            &iv_prefix,
        )],
        &["The daemon starts that gate with the session"],
    );
    retire(
        &[surface(
            "generate_integration_verify_stable_prefix",
            &iv_prefix,
        )],
        &["The gate runs itself"],
    );
    retire(&gate_surfaces(), &GATE_RETIRED);
    retire(
        &[surface("README.md", README)],
        &[
            concat!("The gate is one ", "`loom check`"),
            concat!("one `loom check` ", "is the gate"),
        ],
    );
}

#[test]
fn dispute_doctrine_waits_once_for_filing_and_verdict() {
    let mut waiting = vec![
        surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        standard_gate(),
        iv_gate(),
    ];
    waiting.extend(stable_prefixes());
    require(
        &waiting,
        &["reports a refused filing with the command to rerun"],
    );
    waiting.push(surface(
        "skills/loom-plan-writer/SKILL.md",
        PLAN_WRITER_SKILL,
    ));
    waiting.push(surface("references/v2-contracts.md", V2_CONTRACTS));
    retire(
        &waiting,
        &[
            concat!("Ending your turn ", "gets you replaced"),
            concat!("A session that ends its turn ", "instead is replaced"),
            concat!("then waits with `loom stage ", "verdict <stage-id>"),
            concat!("returns its ", "verdict"),
        ],
    );
    let held = [
        surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
        surface("references/v2-contracts.md", V2_CONTRACTS),
    ];
    require(&held, &["while the session that waited keeps waiting"]);
    retire(
        &[
            surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
            surface("references/v2-contracts.md", V2_CONTRACTS),
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
            surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
            surface("README.md", README),
        ],
        &[concat!("a failing rerun starts ", "a fresh session")],
    );
    retire(
        &[surface("README.md", README)],
        &[concat!("stays in `NeedsAdjudication` ", "with no session")],
    );
}

#[test]
fn contract_replacement_lists_no_ids() {
    let replacement_lines: Vec<&str> = ORCHESTRATION_SKILL
        .lines()
        .filter(|line| line.contains("dispute-contract") && line.contains("--replacement"))
        .collect();
    assert!(
        !replacement_lines.is_empty(),
        "skills/loom-orchestration/SKILL.md has no line carrying `dispute-contract` with \
         `--replacement`"
    );
    let listed_ids = concat!("--contract ", "<id>");
    for line in replacement_lines {
        assert!(
            !line.contains(listed_ids),
            "the orchestration skill's replacement step still lists contract ids: {line}"
        );
    }
    let prefix = [("generate_stable_prefix", generate_stable_prefix())];
    require(
        &prefix,
        &["(`--replacement <file>=<path>` for each frozen file you replace"],
    );
    retire(&prefix, &[concat!("repeat `--contract ", "<id>`")]);
}

#[test]
fn acceptance_doctrine_scopes_standard_stages_and_gives_three_ecosystems() {
    let surfaces = [
        surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
        surface("references/verification-rules.md", VERIFICATION_RULES),
    ];
    require(
        &surfaces,
        &[
            "checks scoped to what the stage touches",
            "integration-verify only",
            "covers every file the stage owns",
            "cargo test --lib",
            "bunx vitest run",
            "uv run pytest",
            "go test ./",
        ],
    );
    retire(
        &surfaces,
        &[
            concat!("Copy the repo's FULL canonical ", "gate VERBATIM"),
            concat!("must include every ", "repo-wide gate"),
        ],
    );
}

#[test]
fn logic_probe_runs_beside_the_first_review_round() {
    require(
        &[
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
            surface("references/logic-probe.md", LOGIC_PROBE),
        ],
        &["in the same message as", "into the fix worker's brief"],
    );
    let gate = (
        "the review gate of a standard stage with an INVARIANTS line",
        review_gate(
            StageType::Standard,
            Some("Rework the parser.\nINVARIANTS: every token is consumed once."),
        ),
    );
    require(
        std::slice::from_ref(&gate),
        &["in the same message as the first review round"],
    );
    retire(
        &[
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
            surface("references/logic-probe.md", LOGIC_PROBE),
            gate,
            surface("README.md", README),
            surface("skills/loom-code-review/SKILL.md", CODE_REVIEW_SKILL),
        ],
        &[
            concat!("before the first ", "review round"),
            concat!("before the first review ", "and the one"),
            concat!("into the first ", "reviewer brief"),
        ],
    );
}
