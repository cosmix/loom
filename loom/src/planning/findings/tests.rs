use super::*;

pub(super) fn entry(id: &str, title: &str, status: FindingStatus, text: &str) -> String {
    entry_text(&Finding {
        id: id.into(),
        title: title.into(),
        source: Some("review 2026-11-05".into()),
        status,
        text: text.into(),
        ..Finding::default()
    })
}

pub(super) fn ledger_of(entries: &[String]) -> String {
    format!("# Findings\n\n{}", entries.join("\n"))
}

#[test]
fn entry_text_round_trips_through_parse() {
    let status = FindingStatus::Closed("section_01#one".into());
    let text = ledger_of(&[entry("F-1", "Rebuild budget", status.clone(), "Body text.")]);
    let ledger = parse(&text);
    assert_eq!(ledger.problems, Vec::new());
    assert_eq!(
        ledger.findings,
        vec![Finding {
            id: "F-1".into(),
            title: "Rebuild budget".into(),
            source: Some("review 2026-11-05".into()),
            status,
            text: "Body text.".into(),
            ..Finding::default()
        }]
    );
    assert_eq!(next_id(&ledger), "F-2");
}

#[test]
fn every_status_round_trips() {
    for status in [
        FindingStatus::Open,
        FindingStatus::Closed("section_01#one, PLAN-a.md".into()),
        FindingStatus::Duplicate("F-2".into()),
        FindingStatus::Dropped(String::new()),
        FindingStatus::Dropped("not worth it".into()),
    ] {
        let parsed = parse(&ledger_of(&[entry("F-1", "T", status.clone(), "x")]));
        assert_eq!(parsed.findings[0].status, status);
        assert_eq!(parsed.problems, Vec::new());
    }
}

#[test]
fn old_statuses_without_legacy_keys_report_the_first_status_line() {
    let text = "## F-1 One\n\nStatus: addressed src/a.rs\n\nx\n\n\
                ## F-2 Two\n\nStatus: unaddressed: pending\n\ny\n";
    let ledger = parse(text);
    assert_eq!(
        ledger.findings[0].status,
        FindingStatus::Closed("src/a.rs".into())
    );
    assert_eq!(ledger.findings[1].status, FindingStatus::Open);
    assert_eq!(ledger.problems.len(), 1);
    assert_eq!(
        (ledger.problems[0].code, ledger.problems[0].line),
        (OLD_FORMAT, 3)
    );
}

#[test]
fn set_status_leaves_other_entries_byte_for_byte() {
    let first = entry("F-1", "One", FindingStatus::Open, "first");
    let second = entry("F-2", "Two", FindingStatus::Open, "second");
    let third = entry("F-3", "Three", FindingStatus::Open, "third");
    let text = ledger_of(&[first.clone(), second.clone(), third.clone()]);
    let status = FindingStatus::Dropped("done elsewhere".into());
    let changed = set_status(&text, "F-2", &status, None).unwrap();
    let expected = ledger_of(&[
        first,
        second.replace("Status: open", "Status: dropped: done elsewhere"),
        third,
    ]);
    assert_eq!(changed, expected);
    assert_eq!(parse(&changed).findings[1].status, status);
}

#[test]
fn set_status_inserts_a_missing_status_line() {
    let text = "# Findings\n\n## F-1 One\n\nWhere: src/a.rs\n\nText.\n\n## F-2 Two\n\nText two.\n";
    let status = FindingStatus::Closed("section_01".into());
    let one = set_status(text, "F-1", &status, None).unwrap();
    assert_eq!(
        one,
        "# Findings\n\n## F-1 One\n\nWhere: src/a.rs\nStatus: closed: section_01\n\nText.\n\n\
         ## F-2 Two\n\nText two.\n"
    );
    let two = set_status(text, "F-2", &status, None).unwrap();
    assert!(
        two.ends_with("## F-2 Two\n\nStatus: closed: section_01\n\nText two.\n"),
        "{two}"
    );
    assert_eq!(parse(&two).findings[1].status, status);
    assert_eq!(parse(&two).findings[1].text, "Text two.");
}

#[test]
fn set_status_refuses_an_unknown_id_and_an_empty_reason() {
    let text = ledger_of(&[entry("F-1", "One", FindingStatus::Open, "x")]);
    assert!(set_status(&text, "F-9", &FindingStatus::Open, None).is_err());
    assert!(set_status(&text, "F-1", &FindingStatus::Closed("".into()), None).is_err());
    assert!(set_status(&text, "F-1", &FindingStatus::Duplicate("G-1".into()), None).is_err());
}

#[test]
fn an_unknown_or_missing_status_reads_open_with_a_problem() {
    let text = "# Findings\n\n## F-1 One\n\nStatus: maybe\n\nx\n\n## F-2 Two\n\nWhere: a\n\ny\n";
    let ledger = parse(text);
    assert_eq!(ledger.findings.len(), 2);
    assert!(ledger
        .findings
        .iter()
        .all(|f| f.status == FindingStatus::Open));
    let problems: Vec<(&str, usize)> = ledger.problems.iter().map(|p| (p.code, p.line)).collect();
    assert_eq!(problems, vec![(BAD_STATUS, 3), (BAD_STATUS, 9)]);
}

#[test]
fn bad_and_duplicate_headings_are_reported_and_skipped() {
    let fence = "`".repeat(3);
    let text = format!(
        "# Findings\n\n## Notes\n\n## F-0 Zero\n\n## F-1 One\n\nStatus: open\n\nx\n\n\
         ## F-1 Again\n\nStatus: open\n\ny\n\n{fence}\n## F-7 fenced\n{fence}\n"
    );
    let ledger = parse(&text);
    assert_eq!(ledger.findings.len(), 1);
    assert_eq!(ledger.findings[0].title, "One");
    let codes: Vec<&str> = ledger.problems.iter().map(|p| p.code).collect();
    assert_eq!(codes, vec![BAD_ENTRY, BAD_ENTRY, DUPLICATE_ID]);
}

#[test]
fn reasons_flatten_whitespace_controls_and_stop_at_200_chars() {
    assert_eq!(
        reason("  too\u{7} late\n now \t").as_deref(),
        Some("too late now")
    );
    assert_eq!(reason(" \n\u{1b}\t "), None);
    // A line break stays a word break: the reason cannot open a ledger heading.
    assert_eq!(
        reason("not needed\n## F-2 x").as_deref(),
        Some("not needed ## F-2 x")
    );
    let long = "é".repeat(300);
    assert_eq!(reason(&long).unwrap().chars().count(), 200);
}

#[test]
fn titles_cut_on_a_char_boundary_and_paragraphs_never_open_blocks() {
    assert_eq!(title(&"日".repeat(100)), format!("{}…", "日".repeat(79)));
    assert_eq!(title("a\nb\r\nc"), "a b c");
    assert_eq!(title("Fix C# ###"), "Fix C#");
    assert_eq!(title("###"), "Untitled finding");
    assert_eq!(title("Port the parser to C#"), "Port the parser to C#");
    assert_eq!(title("Port to C# #"), "Port to C#");
    assert_eq!(title("Fix it # #"), "Fix it");
    assert_eq!(title("a # # #"), "a");
    assert_eq!(paragraph("# H\nmore"), "\\# H more");
    assert_eq!(paragraph("```rust"), "\\```rust");
    assert_eq!(paragraph("~~~"), "\\~~~");
    assert_eq!(paragraph("plain"), "plain");
}

#[test]
fn a_fence_opening_text_cannot_hide_later_entries() {
    let fence = "`".repeat(3);
    let first = entry("F-1", "One", FindingStatus::Open, &fence);
    let second = entry("F-2", "Two", FindingStatus::Open, "after");
    let ledger = parse(&ledger_of(&[first, second]));
    assert_eq!(ledger.findings.len(), 2);
    assert_eq!(ledger.findings[0].text, fence);
}

#[test]
fn blank_lines_may_separate_metadata_lines() {
    let text = "# Findings\n\n## F-1 T\n\nWhere: src/a.rs\n\nStatus: dropped: dup\n\nThe text.\n";
    let ledger = parse(text);
    assert_eq!(ledger.problems, Vec::new());
    let finding = &ledger.findings[0];
    assert_eq!(finding.status, FindingStatus::Dropped("dup".into()));
    assert_eq!(finding.text, "The text.");
    let changed = set_status(text, "F-1", &FindingStatus::Open, None).unwrap();
    assert_eq!(changed.matches("Status:").count(), 1);
    assert!(changed.contains("\nStatus: open\n"), "{changed}");
}

#[test]
fn text_that_looks_like_metadata_stays_text() {
    let status = FindingStatus::Open;
    for text in [
        "Status: dropped: no",
        "Status: dropped: sneaky",
        "About: elsewhere",
        "Source: a",
    ] {
        let parsed = parse(&ledger_of(&[entry("F-1", "T", status.clone(), text)]));
        assert_eq!(parsed.problems, Vec::new());
        assert_eq!(parsed.findings[0].text, text);
        assert_eq!(parsed.findings[0].status, status);
    }
    let late = "# Findings\n\n## F-1 T\n\nStatus: open\n\nProse.\nStatus: dropped: late\n";
    let parsed = parse(late);
    assert_eq!(parsed.findings[0].status, FindingStatus::Open);
    assert!(parsed.findings[0].text.contains("Status: dropped: late"));
}

#[test]
fn entry_text_round_trips_text_that_needs_an_escape() {
    let texts = [
        "plain text",
        "# not a heading",
        "```rust",
        "~~~",
        "Status: dropped: sneaky",
        "About: elsewhere",
        "Source: a",
        "\\`--force\\` is ignored",
        "\\plain backslash",
        "\\\\ two backslashes",
        "\\# hash after a backslash",
        "ends with a backslash \\",
    ];
    for text in texts {
        let parsed = parse(&ledger_of(&[entry("F-1", "T", FindingStatus::Open, text)]));
        assert_eq!(parsed.problems, Vec::new(), "{text}");
        assert_eq!(parsed.findings[0].text, text);
        assert_eq!(parsed.findings[0].status, FindingStatus::Open);
    }
}

#[test]
fn a_title_ending_in_a_hash_reads_back_the_same() {
    let heading = title("Port the parser to C#");
    let parsed = parse(&ledger_of(&[entry(
        "F-1",
        &heading,
        FindingStatus::Open,
        "x",
    )]));
    assert_eq!(parsed.findings[0].title, "Port the parser to C#");
}

#[test]
fn legacy_keys_report_once_and_stay_out_of_the_body() {
    let text = "## F-1 One\n\nAbout: a\nEvidence: b\nSeverity: high\nStatus: open\n\nx\n\n\
                ## F-2 Two\n\nSeverity: urgent\nStatus: open\n\ny\n";
    let ledger = parse(text);
    assert_eq!(ledger.findings[0].text, "x");
    assert_eq!(ledger.findings[1].importance, Importance::Normal);
    assert_eq!(ledger.problems.len(), 1);
    assert_eq!(
        (ledger.problems[0].code, ledger.problems[0].line),
        (OLD_FORMAT, 3)
    );
    assert_eq!(paragraph("Evidence: no"), "\\Evidence: no");
}

#[test]
fn renders_groups_and_findings_in_the_canonical_format() {
    let text = "# Findings\n\n## G-1 Group\n\nImportance: high\nPinned: yes\n\nA summary.\n\n\
                ## F-2 Finding\n\nWhere: src/a.rs\nGroup: G-1\nImportance: low\nStatus: open\n\
                Note: keep this\nPinned: yes\n\nThe finding.\n";
    let ledger = parse(text);
    assert!(ledger.problems.is_empty());
    assert_eq!(
        ledger_of(&[
            group_text(&ledger.groups[0]),
            entry_text(&ledger.findings[0])
        ]),
        text,
    );
    assert_eq!(next_group_id(&ledger), "G-2");
}

#[test]
fn ordered_edits_preserve_unowned_bytes_and_remove_decided_by_on_open() {
    let text = "# Findings\r\n\r\n## F-1 Item\r\n\r\nWhere: src/a.rs\r\nStatus: dropped\r\n\
                Decided-by: you\r\nPinned: yes\r\n\r\nUntouched   prose.\r\n";
    let changed = set_status(text, "F-1", &FindingStatus::Open, Some("claude")).unwrap();
    let changed = set_sorted(&changed, "F-1", "0123456789ab").unwrap();
    let changed = set_note(&changed, "F-1", Some(" needs\n judgement ")).unwrap();
    let changed = set_importance(&changed, "F-1", Importance::High).unwrap();
    let changed = set_pinned(&changed, "F-1", false).unwrap();
    assert_eq!(
        changed,
        "# Findings\r\n\r\n## F-1 Item\r\n\r\nWhere: src/a.rs\r\nImportance: high\r\n\
         Status: open\r\nNote: needs judgement\r\nSorted: 0123456789ab\r\n\r\nUntouched   prose.\r\n"
    );
}

#[test]
fn group_edits_resolve_missing_groups_and_validate_members() {
    let text = "# Findings\n\n## F-1 Finding\n\nGroup: G-2\nStatus: open\n\nBody.\n";
    let ledger = parse(text);
    assert_eq!(ledger.findings[0].group, None);
    assert_eq!(
        (ledger.problems[0].code, ledger.problems[0].line),
        (UNKNOWN_GROUP, 5)
    );
    let group = FindingGroup {
        id: "G-2".into(),
        title: "Grouped".into(),
        summary: "First summary.".into(),
        importance: Importance::High,
        pinned: true,
    };
    let with_group = upsert_group(text, group.clone()).unwrap();
    assert!(with_group.starts_with(text));
    assert_eq!(
        upsert_group(&with_group, group.clone()).unwrap(),
        with_group
    );
    let mut group = group;
    group.summary = "Group: a new summary.".into();
    let changed = upsert_group(&with_group, group.clone()).unwrap();
    assert_eq!(parse(&changed).groups, [group]);
    assert!(set_group(&changed, &["F-1".into(), "F-8".into()], Some("G-2")).is_err());
    let changed = set_group(&changed, &["F-1".into()], None).unwrap();
    assert_eq!(parse(&changed).findings[0].group, None);
}

#[test]
fn closing_reasons_keep_long_trailing_citations() {
    let citation = format!("(src/{}/with(parens).rs:3)", "long/".repeat(44));
    let status = FindingStatus::Closed(format!("{} {citation}", "é".repeat(250)));
    let out = set_status("## F-1 Item\n\nStatus: open\n", "F-1", &status, None).unwrap();
    let parsed = &parse(&out).findings[0].status;
    assert!(parsed.render().ends_with(&citation));
    assert_eq!(set_status(&out, "F-1", parsed, None).unwrap(), out);
}

#[test]
fn appended_finding_cannot_forge_metadata_or_an_entry() {
    let old = "# Findings\n\n## F-2 Existing\n\nStatus: open\n\nBody.";
    let text = append_entry(
        old,
        NewEntry {
            text: "Where: fake\n## F-8 Fake entry",
            where_: Some("README.md"),
            importance: Importance::Low,
            decided_by: Some("claude (chat)"),
        },
    )
    .unwrap();
    assert!(text.starts_with(old));
    let ledger = parse(&text);
    assert_eq!(ledger.findings.len(), 2);
    let added = &ledger.findings[1];
    assert_eq!(added.id, "F-3");
    assert_eq!(added.where_.as_deref(), Some("README.md"));
    assert_eq!(added.text, "Where: fake ## F-8 Fake entry");
    assert_eq!(added.decided_by.as_deref(), Some("claude (chat)"));
}
