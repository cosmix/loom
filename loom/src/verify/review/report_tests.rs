use super::{parse_review, Finding, Suggestion};
use serde_json::json;

#[test]
fn parses_loom_review_block() {
    let text = "Review notes\n```json\n{\"findings\":[]}\n```\n\
                ```loom-review\n{\"findings\":[{\"severity\":\"MAJOR\",\"file\":\"src/a.rs\",\
                \"line\":42,\"claim\":\"breaks\",\"scenario\":\"input -> failure\",\"rule\":null}],\
                \"suggestions\":[{\"file\":null,\"line\":null,\"text\":\"simplify\"}],\
                \"resolved\":[\"F-1-2\"]}\n```";
    let review = parse_review(text).unwrap();
    assert_eq!(
        review.findings,
        vec![Finding {
            severity: "major".into(),
            file: "src/a.rs".into(),
            line: 42,
            claim: "breaks".into(),
            scenario: Some("input -> failure".into()),
            rule: None,
        }]
    );
    assert_eq!(
        review.suggestions,
        vec![Suggestion {
            file: None,
            line: None,
            text: "simplify".into(),
        }]
    );
    assert_eq!(review.resolved, vec!["F-1-2".to_owned()]);
    assert!(review.unresolved.is_empty());
}

#[test]
fn finding_without_scenario_or_rule_becomes_suggestion() {
    let text = "```loom-review\n{\"findings\":[{\"severity\":\"major\",\"file\":\"a.rs\",\
                \"line\":2,\"claim\":\"consider this\",\"scenario\":null,\"rule\":\"\"}]}\n```";
    let review = parse_review(text).unwrap();
    assert!(review.findings.is_empty());
    assert_eq!(review.suggestions[0].text, "consider this");
    assert_eq!(review.suggestions[0].file.as_deref(), Some("a.rs"));
    assert_eq!(review.suggestions[0].line, Some(2));
}

#[test]
fn no_block_is_an_error() {
    assert_eq!(
        parse_review("ordinary prose"),
        Err("no loom-review block".into())
    );
}

#[test]
fn last_loom_review_block_wins() {
    let text = "~~~loom-review\n{\"resolved\":[\"old\"]}\n~~~\n\
                ````loom-review\n{\"resolved\":[\"new\"]}\n````";
    assert_eq!(parse_review(text).unwrap().resolved, vec!["new".to_owned()]);
}

fn scoped(scope: &str) -> Result<Option<Vec<String>>, String> {
    let text = format!("```loom-review\n{{\"scope\":{scope}}}\n```");
    parse_review(&text).map(|review| review.scope)
}

#[test]
fn scope_is_parsed_sorted_and_deduplicated() {
    assert_eq!(
        scoped("[\"src/b.rs\",\"a.rs\",\"src/b.rs\"]"),
        Ok(Some(vec!["a.rs".to_owned(), "src/b.rs".to_owned()]))
    );
}

#[test]
fn a_glob_scope_entry_is_malformed() {
    for entry in ["src/*.rs", "src/a?.rs", "app/[id]/*.tsx"] {
        let reason = scoped(&format!("[\"{entry}\"]")).unwrap_err();
        assert!(reason.contains(entry), "{reason}");
    }
}

#[test]
fn brackets_and_braces_are_part_of_a_scope_path() {
    assert_eq!(
        scoped("[\"app/[id]/page.tsx\",\"tpl/{name}.rs\"]"),
        Ok(Some(vec![
            "app/[id]/page.tsx".to_owned(),
            "tpl/{name}.rs".to_owned()
        ]))
    );
}

#[test]
fn a_dotdot_scope_entry_is_malformed() {
    for entry in ["../a.rs", "src/../a.rs", "/a.rs", "./a.rs", "src//a.rs", ""] {
        let reason = scoped(&format!("[\"{entry}\"]")).unwrap_err();
        assert!(reason.contains("not a plain worktree-relative"), "{reason}");
    }
    assert!(scoped("[3]").is_err());
    assert!(scoped("\"a.rs\"").is_err());
}

#[test]
fn an_empty_scope_is_malformed() {
    assert!(scoped("[]").unwrap_err().contains("at least one file"));
    let many = serde_json::to_string(&vec!["a.rs"; 101]).unwrap();
    assert!(scoped(&many).unwrap_err().contains("more than 100"));
}

#[test]
fn a_block_without_scope_has_none() {
    assert_eq!(scoped("null"), Ok(None));
    let review = parse_review("```loom-review\n{}\n```").unwrap();
    assert_eq!(review.scope, None);
}

#[test]
fn unknown_severity_becomes_unspecified() {
    let text = "```loom-review\n{\"findings\":[{\"severity\":\"urgent\",\"file\":\"a.rs\",\
                \"line\":1,\"claim\":\"fails\",\"rule\":\"D12\"}]}\n```";
    assert_eq!(
        parse_review(text).unwrap().findings[0].severity,
        "unspecified"
    );
}

fn review_with_severity(severity: Option<&str>) -> super::ParsedReview {
    let mut finding = json!({
        "file": "b.rs",
        "line": 9,
        "claim": "b() ignores errors",
        "scenario": "call fails silently",
    });
    if let Some(severity) = severity {
        finding["severity"] = json!(severity);
    }
    let block = json!({ "findings": [finding] });
    parse_review(&format!("```loom-review\n{block}\n```")).unwrap()
}

#[test]
fn minor_finding_becomes_a_minor_suggestion() {
    let review = review_with_severity(Some("minor"));
    assert!(review.findings.is_empty());
    assert_eq!(
        review.suggestions,
        vec![Suggestion {
            file: Some("b.rs".into()),
            line: Some(9),
            text: "[minor] b() ignores errors".into(),
        }]
    );
}

#[test]
fn severity_is_trimmed_and_case_folded_before_the_minor_test() {
    for severity in [" Minor ", "MINOR"] {
        let review = review_with_severity(Some(severity));
        assert!(review.findings.is_empty(), "{severity:?}");
        assert_eq!(review.suggestions.len(), 1);
        assert_eq!(review.suggestions[0].text, "[minor] b() ignores errors");
    }
}

#[test]
fn empty_and_unknown_severity_stay_findings() {
    for (severity, expected) in [
        (None, "unspecified"),
        (Some(""), "unspecified"),
        (Some("trivial"), "unspecified"),
        (Some("minorish"), "unspecified"),
        (Some("Minor-ish"), "unspecified"),
        (Some("critical"), "critical"),
        (Some("major"), "major"),
        (Some(" Major "), "major"),
    ] {
        let review = review_with_severity(severity);
        assert!(review.suggestions.is_empty(), "{severity:?}");
        assert_eq!(review.findings.len(), 1);
        assert_eq!(review.findings[0].severity, expected, "{severity:?}");
    }
}

#[test]
fn a_minor_finding_without_a_scenario_or_rule_is_a_plain_suggestion() {
    let text = r#"```loom-review
{"findings":[{"severity":"minor","file":"a.rs","line":2,"claim":"consider this"}]}
```"#;
    let review = parse_review(text).unwrap();
    assert!(review.findings.is_empty());
    assert_eq!(
        review.suggestions,
        vec![Suggestion {
            file: Some("a.rs".into()),
            line: Some(2),
            text: "consider this".into(),
        }]
    );
}
