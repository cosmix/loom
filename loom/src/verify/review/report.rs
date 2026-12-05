use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

use crate::models::review::Finding;

/// A scope longer than this is a whole-change review written as a list.
const MAX_SCOPE_FILES: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParsedReview {
    pub findings: Vec<Finding>,
    pub suggestions: Vec<Suggestion>,
    pub resolved: Vec<String>,
    pub unresolved: Vec<String>,
    /// The files the review covered, sorted and unique; `None` for the whole
    /// change.
    pub scope: Option<Vec<String>>,
}

/// Err(reason) = malformed: no block, or the last block is not the D12 JSON shape.
pub fn parse_review(final_text: &str) -> Result<ParsedReview, String> {
    let block = last_review_block(final_text).ok_or("no loom-review block")?;
    let value: Value = serde_json::from_str(&block).map_err(|err| err.to_string())?;
    let object = value
        .as_object()
        .ok_or("loom-review block must be a JSON object")?;
    let mut review = ParsedReview {
        resolved: parse_ids(object, "resolved")?,
        unresolved: parse_ids(object, "unresolved")?,
        scope: parse_scope(object)?,
        ..ParsedReview::default()
    };

    for value in array_field(object, "findings")? {
        parse_finding(value, &mut review)?;
    }
    for value in array_field(object, "suggestions")? {
        review.suggestions.push(parse_suggestion(value)?);
    }
    Ok(review)
}

fn last_review_block(text: &str) -> Option<String> {
    let mut open: Option<(u8, usize, bool, String)> = None;
    let mut last = None;
    for line in text.lines() {
        if let Some((marker, width, is_review, body)) = open.as_mut() {
            if let Some((closing, length, info)) = fence(line) {
                if closing == *marker && length == *width && info.trim().is_empty() {
                    if *is_review {
                        last = Some(std::mem::take(body));
                    }
                    open = None;
                    continue;
                }
            }
            if *is_review {
                body.push_str(line);
                body.push('\n');
            }
        } else if let Some((marker, width, info)) = fence(line) {
            open = Some((marker, width, info.trim() == "loom-review", String::new()));
        }
    }
    last
}

fn fence(line: &str) -> Option<(u8, usize, &str)> {
    let indent = line.bytes().take_while(|byte| *byte == b' ').count();
    if indent > 3 {
        return None;
    }
    let line = &line[indent..];
    let marker = *line.as_bytes().first()?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let width = line.bytes().take_while(|byte| *byte == marker).count();
    (width >= 3).then_some((marker, width, &line[width..]))
}

fn array_field<'a>(object: &'a Map<String, Value>, key: &str) -> Result<&'a [Value], String> {
    match object.get(key) {
        None => Ok(&[]),
        Some(value) => value
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| format!("{key} must be an array")),
    }
}

fn parse_ids(object: &Map<String, Value>, key: &str) -> Result<Vec<String>, String> {
    array_field(object, key)?
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{key} must contain only string ids"))
        })
        .collect()
}

fn parse_scope(object: &Map<String, Value>) -> Result<Option<Vec<String>>, String> {
    let entries = match object.get("scope") {
        None | Some(Value::Null) => return Ok(None),
        Some(value) => value
            .as_array()
            .ok_or("scope must be an array of file paths")?,
    };
    if entries.is_empty() {
        let reason = "scope must name at least one file; leave it out to review the whole change";
        return Err(reason.to_owned());
    }
    if entries.len() > MAX_SCOPE_FILES {
        return Err(format!("scope names more than {MAX_SCOPE_FILES} files"));
    }
    let files: BTreeSet<String> = entries.iter().map(scope_entry).collect::<Result<_, _>>()?;
    Ok(Some(files.into_iter().collect()))
}

/// A plain worktree-relative file path: nothing that could name a file outside
/// the worktree or more than one file. Brackets and braces are ordinary
/// characters (route files such as `app/[id]/page.tsx`): an entry is an exact
/// key that the harvest requires to be a changed file.
fn scope_entry(value: &Value) -> Result<String, String> {
    let plain = value.as_str().filter(|entry| {
        !entry.contains(['\\', '*', '?', '\0'])
            && !entry.split('/').any(|part| matches!(part, "" | "." | ".."))
    });
    plain.map(str::to_owned).ok_or_else(|| {
        let text = value.as_str().map(str::to_owned);
        let entry = text.unwrap_or_else(|| value.to_string());
        format!(
            "scope entry {entry:?} is not a plain worktree-relative file path (no globs, no '..')"
        )
    })
}

fn string_field<'a>(object: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or_else(|| format!("{key} must be a string or null")),
    }
}

fn line_field(object: &Map<String, Value>) -> Result<Option<u32>, String> {
    match object.get("line") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            if value.as_i64().is_some_and(|line| line < 0) {
                return Ok(None);
            }
            let line = value.as_u64().ok_or("line must be an integer")?;
            u32::try_from(line)
                .map(Some)
                .map_err(|_| "line exceeds u32 range".to_owned())
        }
    }
}

fn parse_finding(value: &Value, review: &mut ParsedReview) -> Result<(), String> {
    let object = value.as_object().ok_or("finding must be an object")?;
    let file = string_field(object, "file")?.unwrap_or_default().to_owned();
    let line = line_field(object)?;
    let claim = string_field(object, "claim")?
        .unwrap_or_default()
        .to_owned();
    let scenario = string_field(object, "scenario")?.map(str::to_owned);
    let rule = string_field(object, "rule")?.map(str::to_owned);
    let valid = !file.is_empty()
        && line.is_some_and(|line| line >= 1)
        && !claim.is_empty()
        && (scenario.as_deref().is_some_and(|s| !s.is_empty())
            || rule.as_deref().is_some_and(|s| !s.is_empty()));
    if valid {
        let severity = string_field(object, "severity")?
            .unwrap_or_default()
            .to_ascii_lowercase();
        let severity = match severity.as_str() {
            "critical" | "major" | "minor" => severity,
            _ => "unspecified".to_owned(),
        };
        review.findings.push(Finding {
            severity,
            file,
            line: line.unwrap_or_default(),
            claim,
            scenario,
            rule,
        });
    } else {
        review.suggestions.push(Suggestion {
            file: string_field(object, "file")?.map(str::to_owned),
            line,
            text: claim,
        });
    }
    Ok(())
}

fn parse_suggestion(value: &Value) -> Result<Suggestion, String> {
    let object = value.as_object().ok_or("suggestion must be an object")?;
    Ok(Suggestion {
        file: string_field(object, "file")?.map(str::to_owned),
        line: line_field(object)?,
        text: string_field(object, "text")?
            .ok_or("suggestion text is required")?
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_review, Finding, Suggestion};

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
}
