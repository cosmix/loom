//! Contracts for the reduced `CLAUDE.md.template`: which rules it keeps, which
//! hard stops open and close it, and which orchestration doctrine lives only in
//! `skills/loom-orchestration/SKILL.md`.
//!
//! No test here holds a byte figure for the template: its size is whatever its
//! content needs, and the ceilings elsewhere follow the measured size.

use super::test_prose::{collapse_whitespace, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL};

const SIZE_TESTS: &str = include_str!("tests_size.rs");
const DELEGATION_TESTS: &str = include_str!("delegation_doctrine_contract_tests.rs");

/// How far a ceiling may sit above the measured size of its file.
const CEILING_BAND: usize = 64;

const MERGED_RULES_HEADING: &str = "### 4-7.";
const CLOSING_HEADING: &str = "## HARD STOPS, AGAIN";
const KNOWLEDGE_HEADING: &str = "## KNOWLEDGE-FIRST";

const HARD_STOP_NEEDLES: [(&str, &str); 8] = [
    ("no git commit", "git commit"),
    ("no staging by pattern", "git add"),
    ("no branch", "branch"),
    ("native tools", "native tools"),
    ("no attribution", "attribution"),
    ("no silent failure", "silent failure"),
    ("size limits", "size limit"),
    ("memory through loom memory", "loom memory"),
];

const KEPT_RULE_NUMBERS: [&str; 17] = [
    "1", "2", "3", "3b", "8", "9", "9b", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19",
];

/// Rule number and a lower-case phrase its section keeps.
const KEPT_RULE_NEEDLES: [(&str, &str); 18] = [
    ("1", "exitplanmode"),
    ("2", "a skeleton stage of a plan is the one exception"),
    ("2", "decompose"),
    ("8", "never `npm`, `pip`"),
    ("8", "every fenced code block"),
    ("9", "co-author"),
    ("9b", "git switch -c"),
    ("10", ".worktrees/"),
    ("11", "target/debug/loom"),
    ("12", "personal data"),
    ("12", "/distill"),
    ("13", "connection refused"),
    ("14", "never redirect"),
    ("15", "nothing is \"pre-existing\""),
    ("16", "uv add"),
    ("17", "refactor immediately"),
    ("19", "contrastive opposites"),
    ("4-7", "loom-orchestration"),
];

const TIER_WORDS: [&str; 3] = ["haiku", "sonnet", "opus"];

const AGENT_TYPES: [&str; 4] = [
    "loom-software-developer",
    "loom-software-engineer",
    "loom-senior-software-engineer",
    "loom-lead-engineer",
];

const END_SEQUENCE: [&str; 3] = [
    concat!("loom stage ", "commit"),
    concat!("loom request ", "status"),
    concat!("loom stage ", "complete"),
];

const DISPUTE_COMMANDS: [&str; 3] = [
    concat!("dispute-", "criteria"),
    concat!("dispute-", "integrity"),
    concat!("dispute-", "contract"),
];

const KNOWLEDGE_WRITES: [&str; 3] = [
    concat!("loom knowledge ", "annotate"),
    concat!("loom knowledge ", "sync"),
    concat!("replace-", "section"),
];

fn normalized(text: &str) -> String {
    collapse_whitespace(text).to_lowercase()
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|token| token.eq_ignore_ascii_case(word))
}

/// Lines from the first one `is_start` accepts to the next one starting with
/// `end_prefix`, or to the end of the text.
fn block(text: &str, is_start: impl Fn(&str) -> bool, end_prefix: &str) -> Option<String> {
    let mut lines = text.lines().skip_while(|line| !is_start(line));
    let heading = lines.next()?;
    let body = lines.take_while(|line| !line.starts_with(end_prefix));
    Some(
        std::iter::once(heading)
            .chain(body)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn opening_block() -> String {
    block(
        CLAUDE_MD_TEMPLATE,
        |line| line.starts_with("## ") && line.contains("HARD STOPS"),
        "## ",
    )
    .expect("CLAUDE.md.template has no level-2 heading containing HARD STOPS")
}

/// The section of one rule, `number` as its heading spells it.
fn rule_section(number: &str) -> String {
    let heading = format!("### {number}.");
    block(CLAUDE_MD_TEMPLATE, |line| line.starts_with(&heading), "#")
        .unwrap_or_else(|| panic!("CLAUDE.md.template has no heading `{heading}`"))
}

fn rule_heading_count(number: &str) -> usize {
    let heading = format!("### {number}.");
    CLAUDE_MD_TEMPLATE
        .lines()
        .filter(|line| line.starts_with(&heading))
        .count()
}

fn template_outside_knowledge_first() -> String {
    let section = block(
        CLAUDE_MD_TEMPLATE,
        |line| line.trim_end() == KNOWLEDGE_HEADING,
        "## ",
    )
    .expect("CLAUDE.md.template has no KNOWLEDGE-FIRST section");
    let rest = CLAUDE_MD_TEMPLATE.replacen(&section, "", 1);
    assert!(
        rest.len() < CLAUDE_MD_TEMPLATE.len(),
        "the KNOWLEDGE-FIRST section was not cut out"
    );
    rest
}

/// The value of `const <name>: usize = N;` in a Rust source text.
fn usize_const(source: &str, name: &str) -> usize {
    let declaration = format!("const {name}: usize = ");
    let (_, rest) = source
        .split_once(&declaration)
        .unwrap_or_else(|| panic!("no `{declaration}` found"));
    let (value, _) = rest
        .split_once(';')
        .unwrap_or_else(|| panic!("`{declaration}` has no closing semicolon"));
    value
        .replace('_', "")
        .trim()
        .parse()
        .unwrap_or_else(|error| panic!("{name} is no plain number ({value}): {error}"))
}

#[test]
fn ceilings_follow_the_reduced_template() {
    assert_eq!(
        rule_heading_count("4-7"),
        1,
        "the template is not the reduced one: it needs one heading `{MERGED_RULES_HEADING}`"
    );
    assert!(
        CLAUDE_MD_TEMPLATE
            .lines()
            .any(|line| line.trim_end() == CLOSING_HEADING),
        "the template is not the reduced one: it has no line `{CLOSING_HEADING}`"
    );

    let template = CLAUDE_MD_TEMPLATE.len();
    let skill = ORCHESTRATION_SKILL.len();
    for (source, name, size) in [
        (SIZE_TESTS, "CLAUDE_MD_TEMPLATE_MAX_BYTES", template),
        (DELEGATION_TESTS, "CLAUDE_MD_TEMPLATE_CAP", template),
        (SIZE_TESTS, "ORCHESTRATION_SKILL_MAX_BYTES", skill),
        (DELEGATION_TESTS, "ORCHESTRATION_SKILL_CAP", skill),
    ] {
        let ceiling = usize_const(source, name);
        assert!(
            (size..=size + CEILING_BAND).contains(&ceiling),
            "{name} is {ceiling}; its file measures {size} bytes, and the ceiling sits at that \
             size or at most {CEILING_BAND} above it"
        );
    }
}

#[test]
fn hard_stops_open_and_close_the_core() {
    let closing = block(
        CLAUDE_MD_TEMPLATE,
        |line| line.trim_end() == CLOSING_HEADING,
        "\0",
    )
    .unwrap_or_else(|| panic!("CLAUDE.md.template has no line `{CLOSING_HEADING}`"));
    let later_heading = closing.lines().skip(1).find(|line| line.starts_with('#'));
    assert_eq!(
        later_heading, None,
        "a heading follows `{CLOSING_HEADING}`, so the hard stops do not close the file"
    );

    let opening = opening_block();
    assert!(
        !opening.contains(CLOSING_HEADING),
        "the closing block is the only hard-stop block; the file needs one at its start too"
    );
    for (place, text) in [("opening", &opening), ("closing", &closing)] {
        let text = normalized(text);
        for (stop, needle) in HARD_STOP_NEEDLES {
            assert!(
                text.contains(needle),
                "the {place} block lacks the hard stop \"{stop}\" (needle `{needle}`)"
            );
        }
    }
}

#[test]
fn core_carries_no_orchestration_doctrine() {
    let agent_row = CLAUDE_MD_TEMPLATE
        .lines()
        .find(|line| line.trim_start().starts_with('|') && line.contains("`loom-"));
    assert_eq!(agent_row, None, "the template keeps an agent table row");

    for tier in TIER_WORDS {
        assert!(
            !has_word(CLAUDE_MD_TEMPLATE, tier),
            "the template names the model tier `{tier}`"
        );
    }
    let template = normalized(CLAUDE_MD_TEMPLATE);
    for command in END_SEQUENCE.into_iter().chain(DISPUTE_COMMANDS) {
        assert!(
            !template.contains(command),
            "the template names the stage command `{command}`"
        );
    }
    let outside_knowledge = normalized(&template_outside_knowledge_first());
    for command in KNOWLEDGE_WRITES {
        assert!(
            !outside_knowledge.contains(command),
            "the template keeps the knowledge write step `{command}`"
        );
    }

    let pointer = normalized(&rule_section("4-7"));
    for needle in [
        "loom-orchestration",
        "before spawning",
        "a worker agent never spawns",
        "or a lead engineer or advisor it spawned",
    ] {
        assert!(
            pointer.contains(needle),
            "the section `{MERGED_RULES_HEADING}` lacks `{needle}`"
        );
    }
}

#[test]
fn every_rule_stays_whole_and_numbered() {
    for number in KEPT_RULE_NUMBERS.into_iter().chain(["4-7"]) {
        assert_eq!(
            rule_heading_count(number),
            1,
            "the template needs exactly one heading `### {number}.`"
        );
    }
    for number in ["4", "5", "6", "7"] {
        assert_eq!(
            rule_heading_count(number),
            0,
            "rule {number} keeps a heading of its own beside `{MERGED_RULES_HEADING}`"
        );
    }

    let opening = opening_block();
    let stops: Vec<&str> = opening
        .lines()
        .filter_map(|line| line.split_once(". "))
        .map(|(number, _)| number)
        .filter(|number| number.parse::<u8>().is_ok())
        .collect();
    assert_eq!(
        stops,
        ["1", "2", "3", "4", "5", "6"],
        "the opening block lists the six hard stops as lines numbered 1 to 6"
    );

    for (number, needle) in KEPT_RULE_NEEDLES {
        assert!(
            normalized(&rule_section(number)).contains(needle),
            "rule {number} lost `{needle}`"
        );
    }
}

#[test]
fn orchestration_skill_holds_what_left_the_core() {
    let template = normalized(CLAUDE_MD_TEMPLATE);
    let skill = normalized(ORCHESTRATION_SKILL);
    for phrase in AGENT_TYPES.into_iter().chain(END_SEQUENCE) {
        assert!(
            skill.contains(phrase),
            "the orchestration skill lacks `{phrase}`, which left the template"
        );
        assert!(
            !template.contains(phrase),
            "the template still carries `{phrase}`, whose home is the orchestration skill"
        );
    }
    for tier in TIER_WORDS {
        assert!(
            has_word(ORCHESTRATION_SKILL, tier),
            "the orchestration skill lacks the tier `{tier}`"
        );
        assert!(
            !has_word(CLAUDE_MD_TEMPLATE, tier),
            "the template still carries the tier `{tier}`"
        );
    }
}
