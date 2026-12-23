//! Pins which shipped agent definitions may spawn subagents: the unit queue
//! relies on a worker type having no spawn tool.

const WORKERS: [(&str, &str); 3] = [
    (
        "loom-software-developer",
        include_str!("../../agents/loom-software-developer.md"),
    ),
    (
        "loom-software-engineer",
        include_str!("../../agents/loom-software-engineer.md"),
    ),
    (
        "loom-senior-software-engineer",
        include_str!("../../agents/loom-senior-software-engineer.md"),
    ),
];
const LEAD: &str = include_str!("../../agents/loom-lead-engineer.md");

/// The tools that spawn a subagent, by either of their names.
const SPAWN_TOOLS: [&str; 2] = ["Agent", "Task"];

/// Whether the definition's `tools:` line lists a spawn tool, bare or
/// restricted (`Agent(<types>)`). A definition with no such line inherits every
/// tool; a value on following lines (a YAML block list, or a flow list left
/// open) is not read, so it fails, and so does the `*` wildcard.
fn lists_spawn_tool(name: &str, definition: &str) -> bool {
    let tools = definition
        .lines()
        .find_map(|line| line.strip_prefix("tools:"))
        .unwrap_or_else(|| panic!("{name} has no tools: line, so it inherits the Agent tool"));
    assert!(
        !tools.trim().is_empty(),
        "{name}: write tools: as one comma-separated line"
    );
    let value = tools.trim();
    assert!(
        !value.starts_with('[') || value.ends_with(']'),
        "{name}: write tools: as one comma-separated line"
    );
    tools
        .split(',')
        .filter_map(|entry| entry.split('(').next())
        .map(|tool| tool.trim_matches(|c: char| c.is_whitespace() || "[]\"'".contains(c)))
        .inspect(|tool| assert!(*tool != "*", "{name}: tools: * grants every tool"))
        .any(|tool| SPAWN_TOOLS.contains(&tool))
}

#[test]
fn every_spelling_of_a_spawn_tool_is_seen() {
    for tools in [
        "Read, Agent",
        "Read, Task",
        "Agent(Explore), Read",
        "[Read, \"Task\"]",
    ] {
        assert!(
            lists_spawn_tool("x", &format!("tools: {tools}\n")),
            "{tools}"
        );
    }
    assert!(!lists_spawn_tool("x", "tools: Read, TaskOutput\n"));
}

#[test]
#[should_panic(expected = "one comma-separated line")]
fn a_block_list_of_tools_fails_the_pin() {
    lists_spawn_tool("x", "tools:\n  - Agent\n");
}

#[test]
#[should_panic(expected = "grants every tool")]
fn a_wildcard_tool_value_fails_the_pin() {
    lists_spawn_tool("x", "tools: \"*\"\n");
}

#[test]
#[should_panic(expected = "one comma-separated line")]
fn an_unclosed_flow_list_fails_the_pin() {
    lists_spawn_tool("x", "tools: [Read,\n  Agent]\n");
}

#[test]
fn worker_agent_types_have_no_spawn_tool() {
    for (name, definition) in WORKERS {
        assert!(
            !lists_spawn_tool(name, definition),
            "{name} lists a spawn tool"
        );
    }
    assert!(
        lists_spawn_tool("loom-lead-engineer", LEAD),
        "loom-lead-engineer lost the Agent tool"
    );
}
