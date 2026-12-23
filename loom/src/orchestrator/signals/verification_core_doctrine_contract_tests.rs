//! Contracts for the verification-core doctrine: worker tests run through
//! `loom test`, review coverage per file, concurrent checks with the exclusive
//! mark, the check ceiling and its waiting figure, the statistics export, the
//! read-only control directories and the report lines of `loom test`.
//!
//! Retired phrases are built with `concat!` split inside the phrase, so a search
//! of this directory for the retired wording finds nothing here.

use super::cache::{generate_integration_verify_stable_prefix, generate_stable_prefix};
use super::section_formatters::format_merge_handback_section;
use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, CODE_REVIEWER_AGENT, ORCHESTRATION_SKILL,
    PLAN_WRITER_SKILL,
};
use super::v2_section::append_v2_section;
use crate::assets::AGENTS_MD_TEMPLATE;
use crate::fs::permissions::constants::HOOK_SUBAGENT_PREAMBLE;
use crate::models::stage::{Stage, StageType};
use crate::native_worker::prompt::WORKER_PREAMBLE;

const README: &str = include_str!("../../../../README.md");
const TESTING_SKILL: &str = include_str!("../../../../skills/loom-testing/SKILL.md");
const SENIOR_ENGINEER_AGENT: &str =
    include_str!("../../../../agents/loom-senior-software-engineer.md");
const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const CODEX_IMPLEMENTERS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/codex-implementers.md");
const V2_CONTRACTS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/v2-contracts.md");
const SANDBOX: &str = include_str!("../../../../skills/loom-plan-writer/references/sandbox.md");
/// The guard message a subagent reads when it runs a git command.
const COMMIT_FILTER: &str = include_str!("../../hooks/guard/git/commit_filter/mod.rs");
/// The builder of the lines and exit codes `loom test` reports.
const TEST_REPORT: &str = include_str!("../../commands/test/report.rs");

const TEST_COMMAND: &str = "loom test -- <command>";
const FIRST_BULLET: &str = "- Run the tests of the code YOU wrote";
const LAST_BULLET: &str = "- A subagent never runs the stage's full gate";
/// The size of the preamble's test-rule block, which may not grow.
const PREAMBLE_BLOCK_MAX_BYTES: usize = 765;
const CEILING_KEY: &str = "ceilings.check_commands";

type Surface = (&'static str, String);

fn surface(label: &'static str, text: &str) -> Surface {
    (label, text.to_string())
}

/// Every phrase appears, whitespace collapsed, in every surface.
fn require(surfaces: &[Surface], phrases: &[&str]) {
    for (label, text) in surfaces {
        let text = collapse_whitespace(text);
        for phrase in phrases {
            assert!(
                text.contains(phrase),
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
            assert!(
                !text.contains(phrase),
                "{label} still holds the retired phrase: {phrase}"
            );
        }
    }
}

/// Whether a markdown line starts a block of its own: a list item, a table row,
/// a heading or a code fence.
fn starts_block(line: &str) -> bool {
    let line = line.trim_start();
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let numbered = digits > 0 && line[digits..].starts_with(". ");
    numbered
        || ["- ", "|", "#", "```"]
            .iter()
            .any(|start| line.starts_with(start))
}

/// The paragraphs, list items and table rows of `markdown`, in order, each with
/// its whitespace collapsed.
fn blocks(markdown: &str) -> Vec<String> {
    let mut blocks = vec![String::new()];
    for line in markdown.lines() {
        if line.trim().is_empty() || starts_block(line) {
            blocks.push(String::new());
        }
        if let Some(block) = blocks.last_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    blocks
        .iter()
        .map(|block| collapse_whitespace(block))
        .filter(|block| !block.is_empty())
        .collect()
}

/// The README block that starts with `start`, and the block after it.
fn readme_block(start: &str) -> (String, String) {
    let mut found = blocks(README)
        .into_iter()
        .skip_while(|block| !block.starts_with(start));
    let block = found
        .next()
        .unwrap_or_else(|| panic!("README.md has no block that starts with: {start}"));
    (block, found.next().unwrap_or_default())
}

fn v2_stage() -> Stage {
    Stage {
        id: "doctrine".to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    }
}

/// The `## Review Gate` section `append_v2_section` renders for a standard stage.
fn review_gate() -> Surface {
    let work_dir = tempfile::tempdir().expect("create a temporary work dir");
    let mut signal = String::new();
    append_v2_section(&mut signal, &v2_stage(), work_dir.path());
    let (_, body) = signal
        .split_once("## Review Gate\n")
        .expect("append_v2_section renders a `## Review Gate` section");
    let body = body.split("\n## ").next().unwrap_or(body);
    surface("the Review Gate section of append_v2_section", body)
}

/// The handback section of a version 2 stage a merge resolver gave back.
fn handback() -> Surface {
    let mut stage = v2_stage();
    stage.merge.handback_refusal = Some("criterion 1 failed".to_string());
    let section = format_merge_handback_section(&stage).expect("the stage has a refusal");
    surface("format_merge_handback_section", &section)
}

/// The preamble's test-rule block: the first bullet through the full-gate
/// bullet, with its final newline.
fn preamble_test_block() -> &'static str {
    let start = HOOK_SUBAGENT_PREAMBLE
        .find(FIRST_BULLET)
        .unwrap_or_else(|| panic!("HOOK_SUBAGENT_PREAMBLE lacks the bullet: {FIRST_BULLET}"));
    let block = &HOOK_SUBAGENT_PREAMBLE[start..];
    let last = block
        .find(LAST_BULLET)
        .unwrap_or_else(|| panic!("HOOK_SUBAGENT_PREAMBLE lacks the bullet: {LAST_BULLET}"));
    let end = ["\n\n", "\n- "]
        .iter()
        .filter_map(|stop| block[last..].find(stop))
        .min()
        .map_or(block.len(), |offset| last + offset + 1);
    &block[..end]
}

#[test]
fn worker_test_runs_use_loom_test_on_every_surface() {
    let mut surfaces = vec![
        surface("HOOK_SUBAGENT_PREAMBLE", HOOK_SUBAGENT_PREAMBLE),
        ("generate_stable_prefix", generate_stable_prefix()),
        surface("WORKER_PREAMBLE", WORKER_PREAMBLE),
        surface("AGENTS.md.template", AGENTS_MD_TEMPLATE),
        surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        surface("README.md", README),
        surface("skills/loom-testing/SKILL.md", TESTING_SKILL),
    ];
    require(&surfaces, &[TEST_COMMAND]);

    let block = preamble_test_block();
    assert!(
        block.contains(TEST_COMMAND) && block.len() <= PREAMBLE_BLOCK_MAX_BYTES,
        "the test-rule block of HOOK_SUBAGENT_PREAMBLE names `{TEST_COMMAND}` in at most \
         {PREAMBLE_BLOCK_MAX_BYTES} bytes; it has {}:\n{block}",
        block.len()
    );
    let iv_prefix = (
        "generate_integration_verify_stable_prefix",
        generate_integration_verify_stable_prefix(),
    );
    retire(std::slice::from_ref(&iv_prefix), &[FIRST_BULLET]);

    surfaces.extend([
        iv_prefix,
        surface("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        surface("references/codex-implementers.md", CODEX_IMPLEMENTERS),
        surface("loom-senior-software-engineer.md", SENIOR_ENGINEER_AGENT),
        surface("agents/loom-lead-engineer.md", LEAD_ENGINEER_AGENT),
        surface("the commit filter's messages", COMMIT_FILTER),
    ]);
    retire(
        &surfaces,
        &[
            concat!("Run the tests for the code ", "YOU wrote"),
            concat!("Run the tests for the code ", "you wrote"),
            concat!("subagent-", "verify-guard"),
            concat!("test their code and ", "module"),
            concat!("Test workers' code and ", "module"),
            concat!(
                "The orchestrator runs the unit's ",
                "tests after it returns"
            ),
        ],
    );
}

#[test]
fn review_coverage_doctrine_agrees_on_every_surface() {
    let mut surfaces = vec![
        review_gate(),
        surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        surface("references/v2-contracts.md", V2_CONTRACTS),
        surface("README.md", README),
    ];
    require(&surfaces, &["every changed file is covered by"]);
    surfaces.push(surface("agents/loom-code-reviewer.md", CODE_REVIEWER_AGENT));
    require(&surfaces, &["due for review"]);

    let handback = handback();
    require(
        std::slice::from_ref(&handback),
        &["needs every changed file covered by a review round"],
    );
    surfaces.push(handback);
    retire(
        &surfaces,
        &[
            concat!("never satisfies the ", "gate"),
            concat!("never satisfies the ", "review gate"),
            concat!("full-change ", "review round"),
            concat!("matches the ", "worktree"),
            concat!("matches the ", "tree"),
            concat!("matches the ", "current state"),
            concat!("matches the ", "current worktree"),
            concat!("matches the ", "current change fingerprint"),
            concat!("changed since the ", "previous round"),
            concat!("scoped round ", "do not count"),
            concat!("scoped rounds ", "do not count"),
        ],
    );
}

#[test]
fn check_concurrency_doctrine_states_the_mark_and_the_limits() {
    const MARK: &str = "exclusive: true";
    let mut surfaces = vec![
        surface("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
        surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        surface("README.md", README),
    ];
    require(
        &surfaces,
        &["`setup` prefixes each criterion", "run one at a time"],
    );
    surfaces.push(surface("references/sandbox.md", SANDBOX));
    require(
        &surfaces,
        &[MARK, "wait for a slot counts against no timeout"],
    );

    let near_the_mark = |block: &String, runner: &str| {
        block.match_indices(MARK).any(|(mark, _)| {
            block
                .match_indices(runner)
                .any(|(at, _)| at.abs_diff(mark) <= 700)
        })
    };
    assert!(
        blocks(PLAN_WRITER_SKILL).iter().any(|block| {
            ["pytest", "go test", "bun test"]
                .iter()
                .all(|runner| near_the_mark(block, runner))
        }),
        "skills/loom-plan-writer/SKILL.md has no paragraph that holds `{MARK}` and names pytest, \
         go test and bun test within 700 bytes of it"
    );
    retire(
        &surfaces,
        &[
            concat!("two host ", "jobs"),
            concat!("DEFAULT_", "SLOTS"),
            concat!("jobs at ", "once"),
        ],
    );
}

#[test]
fn check_ceiling_doctrine_names_the_key_and_the_figure() {
    // `readme_block` panics when the configuration table has no row for the key.
    readme_block(&format!("| `{CEILING_KEY}`"));

    let (config, _) = readme_block("1. **`loom config`.**");
    let (dashboard, _) = readme_block("The dashboard header has a settings button");
    let sentence = dashboard
        .split_once("The dashboard edits ")
        .and_then(|(_, rest)| rest.split(". ").next())
        .expect("README.md has the sentence that starts `The dashboard edits`");
    let sections = sentence
        .split_once(':')
        .map(|(sections, _)| sections)
        .expect("the dashboard sentence lists the sections before a colon");
    assert!(
        sections.contains("`ceilings`"),
        "the dashboard sentence of README.md lists the sections without `ceilings`: {sections}"
    );
    let figure = "how long gate jobs waited";
    require(
        &[
            ("the `loom config` paragraph of README.md", config),
            surface("the dashboard sentence of README.md", sentence),
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        ],
        &[CEILING_KEY, figure],
    );
    retire(
        &[
            surface("README.md", README),
            surface("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        ],
        &[
            concat!("forty-four base ", "configuration keys"),
            concat!("Forty-one of the ", "forty-three keys"),
        ],
    );
}

#[test]
fn stats_export_doctrine_states_the_closed_export() {
    const EXPORT: &str = "loom stats export --out <file>";
    let (_, after_finished_plan) = readme_block("**Finished plan.**");
    let command_line = README
        .lines()
        .find(|line| line.trim_start().starts_with(EXPORT))
        .unwrap_or_else(|| panic!("the command list of README.md has no line for `{EXPORT}`"));
    require(
        &[
            (
                "the README.md paragraph after `Finished plan`",
                after_finished_plan,
            ),
            surface("the command list of README.md", command_line),
        ],
        &[
            EXPORT,
            "loom sends nothing",
            "never replaces an existing file",
        ],
    );
}

#[test]
fn confinement_doctrine_states_the_read_only_control_directories() {
    let phrases = [
        ".loom-test/",
        ".claude/",
        "except `.loom/cache/`",
        "Read-only file system",
    ];
    for (label, text) in [("references/sandbox.md", SANDBOX), ("README.md", README)] {
        require(&[surface(label, text)], &phrases);
        assert!(
            blocks(text)
                .iter()
                .any(|block| phrases.iter().all(|phrase| block.contains(phrase))),
            "{label} has no one paragraph that holds all of: {phrases:?}"
        );
    }
}

#[test]
fn loom_test_report_lines_match_the_code() {
    const HEAD: &str = "Test job: ";
    let quoting: String = blocks(README)
        .into_iter()
        .filter(|block| block.contains(HEAD))
        .collect::<Vec<_>>()
        .join("\n");
    let lines = [
        "exited ",
        "timed out after ",
        "refused: ",
        "cancelled: ",
        "pending (",
    ];
    for line in lines {
        assert!(
            quoting.contains(&format!("`{HEAD}{line}")) || quoting.contains(&format!("`{line}")),
            "README.md quotes no `loom test` report line: {HEAD}{line}"
        );
        assert!(
            TEST_REPORT.contains(&format!("\"{HEAD}{line}")),
            "the report builder prints no line: {HEAD}{line}"
        );
    }
    // Every quoted first line, up to its first placeholder, is one the code prints.
    for quoted in quoting.split('`').filter(|span| span.starts_with(HEAD)) {
        let literal = quoted.split('<').next().unwrap_or(quoted);
        assert!(
            TEST_REPORT.contains(&format!("\"{literal}")),
            "README.md quotes a report line the command does not print: {quoted}"
        );
    }
    for code in ["124", "125", "75"] {
        assert!(
            quoting
                .split(|c: char| !c.is_ascii_digit())
                .any(|number| number == code),
            "README.md does not name the `loom test` exit code {code}"
        );
        assert!(
            TEST_REPORT.contains(&format!(": i32 = {code};")),
            "the report builder has no exit code {code}"
        );
    }
}
