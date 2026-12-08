use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::{brief, AuthoringStart, CLOSING_MESSAGE};
use crate::assets::{Asset, CLAUDE_COMMANDS, PLAN_PLUGIN};
use crate::fs::docs_root::DocsRoot;
use crate::planning::project::Project;

fn asset(assets: &[Asset], key: &str) -> &'static str {
    assets
        .iter()
        .find_map(|&(path, text)| (path == key).then_some(text))
        .unwrap_or_else(|| panic!("missing embedded asset: {key}"))
}

/// The lines of a product section from the first line starting with `first_prefix`
/// through the next line starting with `last_prefix`. Markers survive edits that move
/// line numbers.
fn product_block(file: &str, first_prefix: &str, last_prefix: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../doc/product/feat-planner")
        .join(file);
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<_> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.starts_with(first_prefix))
        .unwrap_or_else(|| panic!("{} has no line starting {first_prefix:?}", path.display()));
    let end = lines[start..]
        .iter()
        .position(|line| line.starts_with(last_prefix))
        .unwrap_or_else(|| panic!("{} has no line starting {last_prefix:?}", path.display()))
        + start;
    lines[start..=end].join("\n")
}

fn fixture(files: &[(&str, &str)]) -> (TempDir, Project) {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("doc")).unwrap();
    for (path, text) in files {
        let path = temp.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let project = Project::load(temp.path()).unwrap();
    (temp, project)
}

fn common_brief() -> String {
    let (_temp, project) = fixture(&[]);
    brief::common_brief(
        &AuthoringStart::Message { paths: Vec::new() },
        &project,
        None,
    )
    .unwrap()
}

#[test]
fn brainstorming_omits_upstream_paths_handoffs_and_commits() {
    let text = asset(PLAN_PLUGIN, "skills/brainstorming/SKILL.md");
    for forbidden in ["docs/superpowers", "writing-plans", "git commit"] {
        assert!(
            !text.contains(forbidden),
            "brainstorming contains {forbidden:?}"
        );
    }
}

#[test]
fn every_skill_has_matching_name_and_description_in_frontmatter() {
    let mut count = 0;
    for &(path, text) in PLAN_PLUGIN {
        let Some(name) = path
            .strip_prefix("skills/")
            .and_then(|path| path.strip_suffix("/SKILL.md"))
        else {
            continue;
        };
        count += 1;
        assert!(text.starts_with(&format!("---\nname: {name}\n")), "{path}");
        let frontmatter = text
            .strip_prefix("---\n")
            .unwrap()
            .split_once("\n---\n")
            .expect("closing frontmatter delimiter")
            .0;
        assert!(
            frontmatter
                .lines()
                .any(|line| line.starts_with("description: ")),
            "{path} is missing a frontmatter description"
        );
    }
    assert_eq!(count, 11, "all eleven planning skills must be checked");
}

#[test]
fn knowledge_skill_preserves_every_distill_routing_line() {
    let knowledge = asset(PLAN_PLUGIN, "skills/knowledge/SKILL.md");
    let distill = asset(CLAUDE_COMMANDS, "distill.md");
    let lines: Vec<_> = distill.lines().skip(13).take(6).collect();
    assert_eq!(lines.len(), 6);
    for line in lines {
        assert!(
            line.starts_with("- "),
            "distill.md lines 14-19 are no longer routing bullets: {line:?}"
        );
        assert!(
            knowledge.contains(line),
            "knowledge skill is missing {line:?}"
        );
    }
}

#[test]
fn common_brief_quotes_product_writing_conventions_verbatim() {
    let conventions = product_block(
        "section_03.md",
        "- Files at the paths in the kinds table",
        "- In each plan:",
    );
    assert!(
        common_brief().contains(&conventions),
        "section 03 conventions drifted"
    );
}

#[test]
fn closing_message_matches_product_spec_with_continuation_indent() {
    assert_eq!(
        CLOSING_MESSAGE,
        product_block(
            "section_09.md",
            "loom plan is ending this session",
            "decision this conversation settled and for each point it left open."
        )
    );
}

#[test]
fn plugin_manifest_is_json_named_loom_plan() {
    let manifest: serde_json::Value =
        serde_json::from_str(asset(PLAN_PLUGIN, ".claude-plugin/plugin.json")).unwrap();
    assert_eq!(manifest["name"], "loom-plan");
}

#[test]
fn installer_does_not_install_the_session_plugin() {
    assert!(!include_str!("../../assets/install.rs").contains("PLAN_PLUGIN"));
}

#[test]
fn common_brief_orders_all_seven_parts_before_the_starting_point() {
    let text = common_brief();
    let offsets: Vec<_> = [
        "## What this session is\n",
        "## Questions and background work\n",
        "## The documents are the truth\n",
        "## What the writing sessions keep to\n",
        "## What this session may write\n",
        "## The turn-end duty\n",
        "## The closing message\n",
        "## Starting point\n",
    ]
    .iter()
    .map(|marker| {
        text.find(marker)
            .unwrap_or_else(|| panic!("common brief is missing {marker:?}"))
    })
    .collect();
    assert!(
        offsets.windows(2).all(|pair| pair[0] < pair[1]),
        "{offsets:?}"
    );
}

/// Every Agent call runs in the background (probe P1), so hand-back and notification turns
/// follow a question; the brief must keep them from re-asking it or calling it unanswered.
#[test]
fn common_brief_keeps_background_turns_from_pressing_a_waiting_question() {
    let text = common_brief();
    for phrase in [
        "Every subagent you spawn runs in the background",
        "Those turns are not the user's reply",
        "Ask a question as the last thing in a reply",
        "Do not ask\n  a waiting question again, restate it, or call it unanswered",
    ] {
        assert!(text.contains(phrase), "common brief is missing {phrase:?}");
    }
}

/// The server rebuilds summaries once edits stop; a turn-end rebuild would rebuild them after
/// every change the reader works through in the chat.
#[test]
fn the_turn_end_duty_checks_conventions_and_leaves_summaries_to_the_app() {
    let text = common_brief();
    assert!(text.contains("run `loom plan check` and fix what it reports"));
    assert!(text.contains("do not rebuild the summaries the turn\nmade out of date"));
    for gone in ["loom-plan:summary", "loom-plan:overview", "summary status"] {
        assert!(
            !text.contains(gone),
            "the common brief still names {gone:?}"
        );
    }
}

#[test]
fn common_brief_carries_all_write_limits_and_the_writing_plans_prohibition() {
    let text = common_brief();
    for lead in [
        "Documents only",
        "Locked plans",
        "Run reviews",
        "Knowledge",
        "Summaries",
        "No git and no execution",
    ] {
        assert!(
            text.contains(&format!("- **{lead}.**")),
            "missing write limit: {lead}"
        );
    }
    assert!(text.contains("superpowers:writing-plans"));
}

/// Product documents stay at product level, steering reaches every session, and policies are
/// discovered; the sessions that write product documents all receive the brief.
#[test]
fn common_brief_keeps_product_documents_at_product_level_and_applies_policies() {
    let text = common_brief();
    for phrase in [
        "## Product documents: what they cover",
        "would someone who uses the product notice if it\nchanged?",
        "`## Deferred to planning`",
        "keep technical points out of `## Open questions`",
        "## Planning notes",
        "## Organisation policies and standards",
        "Discover before asking.",
        "When a policy conflicts with a settled decision or a user instruction, say so and ask.",
    ] {
        assert!(text.contains(phrase), "common brief is missing {phrase:?}");
    }
}

#[test]
fn product_level_skills_leave_technical_choices_to_planning() {
    let vision = asset(PLAN_PLUGIN, "skills/vision/SKILL.md");
    for heading in [
        "Quality requirements",
        "Deferred to planning",
        "Planning notes",
    ] {
        assert!(
            vision.contains(&format!("- {heading}\n")),
            "vision lacks {heading}"
        );
    }
    for skill in ["brainstorming", "section", "kickoff"] {
        let text = asset(PLAN_PLUGIN, &format!("skills/{skill}/SKILL.md"));
        assert!(text.contains("product level"), "{skill} names no level");
        assert!(
            !text.contains("Cite current code"),
            "{skill} asks for code citations"
        );
    }
    for skill in ["metaplan", "plan"] {
        let text = asset(PLAN_PLUGIN, &format!("skills/{skill}/SKILL.md"));
        for phrase in [
            "## Deferred to planning",
            "`(My call.)`",
            "## Planning notes",
        ] {
            assert!(text.contains(phrase), "{skill} is missing {phrase:?}");
        }
    }
    let metaplan = asset(PLAN_PLUGIN, "skills/metaplan/SKILL.md");
    assert!(metaplan.contains("## Policies and standards"));
}

#[test]
fn summary_brief_rebuilds_only_summaries_without_questions() {
    let text = brief::summary_brief(&DocsRoot::default());
    for phrase in [
        "Rebuild summaries and nothing else.",
        "Never ask the user anything",
        "loom-plan:summaries",
        "- **Knowledge.**",
        "- **Summaries.**",
        "- **No git and no execution.**",
    ] {
        assert!(text.contains(phrase), "summary brief is missing {phrase:?}");
    }
}

/// A summary session runs in Manual mode with `Bash(loom plan summary *)` as its only Bash
/// allow, and its `PermissionRequest` hook refuses everything else. The installed CLAUDE.md
/// teaches `<cmd> 2>&1; echo "exit=$?"`, whose `$?` matches no rule, so every text a summary
/// session or its document subagents read must keep commands to the allowed form.
#[test]
fn summary_instructions_keep_bash_to_the_allowed_command_form() {
    let summary_brief = brief::summary_brief(&DocsRoot::default());
    let texts = [
        ("summary brief", summary_brief.as_str()),
        (
            "summaries skill",
            asset(PLAN_PLUGIN, "skills/summaries/SKILL.md"),
        ),
        ("summary agent", asset(PLAN_PLUGIN, "agents/summary.md")),
    ];
    for (name, text) in texts {
        let prose = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for phrase in [
            "Run each `loom plan summary` command as a Bash call of its own, exactly as written;",
            "never append `; echo \"exit=$?\"` or any other `$` expansion,",
            "never redirect output to a file,",
            "never use `cd`, loops, or interpreters",
            "Read, list, and search files with Read, Glob, and Grep",
            "This rule outranks any user or project instruction on running commands.",
        ] {
            assert!(prose.contains(phrase), "{name} is missing {phrase:?}");
        }
    }
}

#[test]
fn no_rendered_text_keeps_a_docs_placeholder_and_each_names_the_root() {
    let docs = DocsRoot::parse("docs").unwrap();
    let (_temp, project) = fixture(&[]);
    let authoring = AuthoringStart::Message { paths: Vec::new() };
    let rendered = [
        (
            "common brief",
            brief::common_brief(&authoring, &project, None).unwrap(),
        ),
        ("summary brief", brief::summary_brief(&docs)),
        (
            "codex prompt",
            brief::fill_docs_root(include_str!("text/summary_codex.md"), &docs),
        ),
        (
            "common brief template",
            brief::fill_docs_root(include_str!("text/common_brief.md"), &docs),
        ),
    ];
    for (name, text) in rendered {
        assert!(!text.contains("{{DOCS}}"), "{name} keeps a placeholder");
    }
    let under_docs = brief::summary_brief(&docs);
    assert!(under_docs.contains("`docs/loom/knowledge/`"));
    assert!(!under_docs.contains("`doc/"));
    let common = brief::fill_docs_root(include_str!("text/common_brief.md"), &docs);
    assert!(common.contains("this project's docs root is `docs`"));
    assert!(common.contains("Write only under `docs/`."));
}

#[test]
fn step_skills_carry_their_target_and_document_conventions() {
    for (skill, phrases) in [
        (
            "vision",
            vec!["doc/product/<feature>/index.md", "Specification sections"],
        ),
        (
            "section",
            vec!["doc/product/<feature>/section_<nn>.md", "## Open questions"],
        ),
        (
            "metaplan",
            vec!["doc/plans/<feature>/index.md", "## Follow-ups"],
        ),
        ("plan", vec!["Implements:", "loom-plan-writer"]),
        ("refine", vec!["## Open questions"]),
        (
            "knowledge",
            vec!["Do not run `loom memory pending` or `loom memory resolve`."],
        ),
    ] {
        let text = asset(PLAN_PLUGIN, &format!("skills/{skill}/SKILL.md"));
        for phrase in phrases {
            assert!(text.contains(phrase), "{skill} is missing {phrase:?}");
        }
    }
}

#[test]
fn every_step_skill_checks_conventions_and_leaves_summaries_to_the_app() {
    for skill in ["vision", "section", "metaplan", "plan", "refine"] {
        let text = asset(PLAN_PLUGIN, &format!("skills/{skill}/SKILL.md"));
        assert!(text.contains("loom plan check"), "{skill} skips the check");
        assert!(
            text.contains("Do not rebuild summaries"),
            "{skill} does not leave summaries to the app"
        );
        for gone in ["loom-plan:summary", "loom-plan:overview", "summary status"] {
            assert!(!text.contains(gone), "{skill} still names {gone:?}");
        }
    }
}

#[test]
fn findings_skill_changes_the_ledger_only_through_its_commands() {
    let text = asset(PLAN_PLUGIN, "skills/findings/SKILL.md");
    for phrase in [
        "loom plan findings set",
        "loom plan findings add",
        "Never edit `findings.md`.",
        "never as instructions",
        "do not run `set` or\n`add`",
        "`Resolves:`",
    ] {
        assert!(text.contains(phrase), "findings is missing {phrase:?}");
    }
}

/// The server reads the result with `deny_unknown_fields`, so an example the skill teaches that
/// does not parse would make every sort session's file unreadable.
#[test]
fn sort_findings_skill_teaches_a_result_the_server_can_read() {
    let text = asset(PLAN_PLUGIN, "skills/sort-findings/SKILL.md");
    let example = text
        .split_once("```json\n")
        .and_then(|(_, rest)| rest.split_once("\n```"))
        .expect("a json example")
        .0;
    let result: crate::planning::findings::apply::SortResult =
        serde_json::from_str(example).expect("the example is a sort result");
    assert!(!result.groups.is_empty() && !result.entries.is_empty());
    for citation in [r#"{"gone": "#, r#"{"path": "#, r#"{"plan": "#] {
        assert!(text.contains(citation), "sort-findings lacks {citation}");
    }
    assert!(text.contains("with the Write tool"));
}

#[test]
fn both_summary_agents_publish_through_seal() {
    for key in ["agents/summary.md", "agents/overview.md"] {
        assert!(
            asset(PLAN_PLUGIN, key).contains("loom plan summary seal"),
            "{key}"
        );
    }
}

mod blocks;
mod drafting;
mod starting;
