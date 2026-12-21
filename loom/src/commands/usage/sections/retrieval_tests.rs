use super::*;
use crate::commands::usage::sections::test_request::request;
use crate::commands::usage::transcript::Entry;

fn tool(name: &str, input: serde_json::Value) -> ToolUse {
    ToolUse {
        id: "toolu".to_owned(),
        name: name.to_owned(),
        input,
    }
}

fn bash(command: &str) -> ToolUse {
    tool("Bash", serde_json::json!({ "command": command }))
}

fn transcript(
    scope: Scope,
    slug: &str,
    agent_type: Option<&str>,
    tools: Vec<ToolUse>,
) -> Transcript {
    let mut turn = request("claude-sonnet-5-6", 0);
    turn.tool_uses = tools;
    Transcript {
        path: std::path::PathBuf::from("test.jsonl"),
        scope,
        project_slug: slug.to_owned(),
        project_path: None,
        session_id: "session".to_owned(),
        agent_id: None,
        agent_type: agent_type.map(str::to_owned),
        agent_type_from_sidecar: false,
        parent_agent_id: None,
        requested_model: None,
        stage_id: None,
        loom_session_id: None,
        first_user_entry: None,
        rule5_preamble_in_hook_context: false,
        entries: vec![Entry::Assistant(Box::new(turn))],
        attachments: Vec::new(),
        diagnostics: Default::default(),
    }
}

fn class_of(command: &str) -> Option<Class> {
    classify(&bash(command))
}

#[test]
fn bash_is_classified_by_program_not_by_substring() {
    assert_eq!(class_of("loom map --find-all Stage"), Some(Class::LoomMap));
    assert_eq!(
        class_of("loom knowledge context --query x"),
        Some(Class::KnowledgeContext)
    );
    assert_eq!(class_of("rg -n 'loom map' src/"), Some(Class::RawSearch));
    assert_eq!(class_of("echo loom map"), None);
    assert_eq!(class_of("loom memory note y"), None);
    assert_eq!(class_of("loom knowledge update x y"), None);
}

#[test]
fn several_segments_take_the_first_matching_class() {
    assert_eq!(
        class_of("loom map --find-all X | head"),
        Some(Class::LoomMap)
    );
    assert_eq!(class_of("cd src && rg -n x | head"), Some(Class::RawSearch));
    assert_eq!(
        class_of("rg x src; loom knowledge context --query y"),
        Some(Class::KnowledgeContext)
    );
    assert_eq!(
        class_of("FOO=1 /usr/bin/grep -r x ."),
        Some(Class::RawSearch)
    );
}

#[test]
fn sed_counts_only_with_the_quiet_flag() {
    assert_eq!(class_of("sed -n 1,5p file"), Some(Class::RawSearch));
    assert_eq!(class_of("sed -ne 1,5p file"), Some(Class::RawSearch));
    assert_eq!(class_of("sed -i s/a/b/ file"), None);
    // GNU in-place edit with backup suffix `n`, in a cluster or on its own.
    assert_eq!(class_of("sed -in s/a/b/ f.txt"), None);
    assert_eq!(class_of("sed -i.bak s/a/b/ f.txt"), None);
    assert_eq!(class_of("sed -ni s/a/b/ f.txt"), None);
    assert_eq!(class_of("sed --in-place=n s/a/b/ f.txt"), None);
    assert_eq!(class_of("sed --in-place -n s/a/b/ f.txt"), None);
    assert_eq!(class_of("sed --expression=n file"), None);
}

#[test]
fn non_bash_tools_are_classified_by_name() {
    let input = serde_json::json!({});
    assert_eq!(
        classify(&tool("Read", input.clone())),
        Some(Class::FileRead)
    );
    assert_eq!(
        classify(&tool("Grep", input.clone())),
        Some(Class::RawSearch)
    );
    assert_eq!(
        classify(&tool("Glob", input.clone())),
        Some(Class::RawSearch)
    );
    assert_eq!(classify(&tool("Edit", input)), None);
}

fn mixed_transcripts() -> Vec<Transcript> {
    vec![
        transcript(
            Scope::Main,
            "-repo--worktrees-measure",
            None,
            vec![
                bash("loom map --find-all X"),
                bash("rg -n x"),
                bash("loom memory note y"),
            ],
        ),
        transcript(
            Scope::Subagent,
            "-repo--worktrees-measure",
            Some("loom-software-engineer"),
            vec![tool("Read", serde_json::json!({}))],
        ),
        transcript(
            Scope::Subagent,
            "-repo",
            Some("Explore"),
            vec![bash("fd x")],
        ),
        transcript(Scope::Main, "-repo", None, vec![bash("ls")]),
        transcript(Scope::Main, "-repo", None, vec![bash("git status")]),
    ]
}

#[test]
fn groups_split_by_scope_stage_and_agent_type() {
    let report = build(&mixed_transcripts());

    let keys: Vec<_> = report
        .groups
        .iter()
        .map(|g| (g.scope.as_str(), g.in_stage, g.agent_type.as_deref()))
        .collect();
    assert_eq!(
        keys,
        [
            ("main", false, None),
            ("main", true, None),
            ("subagent", false, Some("Explore")),
            ("subagent", true, Some("loom-software-engineer")),
        ]
    );
    assert_eq!(report.groups[1].counts.agents_without_lookup, 0);
}

#[test]
fn totals_count_lookup_gaps_and_skip_unclassified_transcripts() {
    let report = build(&mixed_transcripts());

    assert_eq!(
        report.total.agents, 4,
        "unclassified transcript is not counted"
    );
    assert_eq!(report.total.agents_without_lookup, 3);
    assert_eq!(report.total.loom_map, 1);
    assert_eq!(report.total.raw_search, 3);
    assert_eq!(report.total.file_read, 1);
    assert!((report.total.lookups_per_100 - 20.0).abs() < 1e-9);
}

#[test]
fn no_classified_call_serializes_a_zero_rate() {
    let report = build(&[transcript(
        Scope::Main,
        "-repo",
        None,
        vec![bash("git status")],
    )]);

    assert!(report.groups.is_empty());
    assert_eq!(report.total.lookups_per_100, 0.0);
    let json = serde_json::to_value(&report).expect("serializes");
    assert_eq!(json["total"]["lookups_per_100"], serde_json::json!(0.0));
}

#[test]
fn group_counts_are_flattened_into_the_group_object() {
    let report = build(&[transcript(
        Scope::Main,
        "-repo",
        None,
        vec![bash("loom map --outline f")],
    )]);

    let json = serde_json::to_value(&report).expect("serializes");
    assert_eq!(json["groups"][0]["loom_map"], serde_json::json!(1));
    assert_eq!(json["groups"][0]["agent_type"], serde_json::Value::Null);
}
