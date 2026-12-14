use std::fs;
use std::path::PathBuf;

use super::{parse_cases, run, EvalCase};
use crate::commands::ask::{AskArgs, Backend};

const NOT_FOUND: &str = "not found";
const EXPECTED_CASES: usize = 24;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ask_eval")
}

fn load_cases() -> Vec<EvalCase> {
    let text = fs::read_to_string(fixture_dir().join("cases.json")).expect("read cases.json");
    parse_cases(&text).expect("cases.json parses")
}

/// The text of every file a case lists, lowercased for ASCII-insensitive
/// matching like `first_miss` does.
fn case_text(case: &EvalCase) -> String {
    let mut text = String::new();
    for path in &case.paths {
        let file = fixture_dir().join(path);
        let body = fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("case {} lists {path}: {error}", case.id));
        text.push_str(&body.to_ascii_lowercase());
        text.push('\n');
    }
    text
}

#[test]
fn every_case_can_be_answered_from_its_files() {
    let cases = load_cases();
    assert_eq!(cases.len(), EXPECTED_CASES);
    for case in &cases {
        let text = case_text(case);
        for needle in case.must_contain.iter().filter(|s| s.as_str() != NOT_FOUND) {
            assert!(
                text.contains(&needle.to_ascii_lowercase()),
                "case {}: {needle:?} occurs in none of {:?}",
                case.id,
                case.paths
            );
        }
    }
}

#[test]
fn the_fixtures_hold_no_personal_path_or_name() {
    let dir = fixture_dir();
    let mut files = vec![dir.join("cases.json")];
    for case in load_cases() {
        files.extend(case.paths.iter().map(|path| dir.join(path)));
    }
    for file in files {
        let text = fs::read_to_string(&file).expect("read fixture");
        let scrubbed = text.replace("/home/user", "");
        assert!(
            !scrubbed.contains("/home/"),
            "{} holds a home path",
            file.display()
        );
        // The encoded project-directory form (`-home-<name>-`); a bare name is
        // an ordinary word for some accounts, so only the path form is checked.
        if let Some(user) = std::env::var("USER").ok().filter(|user| !user.is_empty()) {
            let encoded = format!("-home-{}-", user.to_ascii_lowercase());
            assert!(
                !text
                    .to_ascii_lowercase()
                    .replace("-home-user-", "")
                    .contains(&encoded),
                "{} names the user in an encoded home path",
                file.display()
            );
        }
    }
}

#[test]
fn a_duplicate_case_id_is_rejected() {
    let case = r#"{"id":"same","question":"q","paths":["a.md"],"must_contain":["x"]}"#;
    let text = format!("[{case},{case}]");
    let error = parse_cases(&text).expect_err("duplicate ids are refused");
    assert!(error.to_string().contains("duplicate case id"), "{error:#}");
}

#[test]
fn a_cases_parse_error_cannot_write_to_the_terminal() {
    let hostile = r#"[{"\u001b]52;c;QUJD\u0007":1}]"#;
    let error = parse_cases(hostile).expect_err("the unknown field is refused");
    let message = format!("{error:#}");
    assert!(message.contains("not a JSON array of cases"), "{message}");
    assert!(!message.contains('\u{1b}'), "{message:?}");
    assert!(!message.contains('\u{7}'), "{message:?}");
}

#[test]
fn an_unknown_codex_model_fails_the_eval_once_before_any_case() {
    let root = tempfile::tempdir().expect("root");
    let root_path = root.path().canonicalize().expect("canonical");
    fs::write(root_path.join("doc.md"), "text").expect("doc");
    let cases = r#"[{"id":"a","question":"q","paths":["doc.md"],"must_contain":["x"]},
        {"id":"b","question":"q","paths":["doc.md"],"must_contain":["x"]}]"#;
    fs::write(root_path.join("cases.json"), cases).expect("cases");
    let args = AskArgs {
        question: None,
        paths: Vec::new(),
        eval: Some(root_path.join("cases.json")),
        backend: Backend::Codex,
        model: Some("no-such-model".into()),
        timeout_secs: 1,
        json: false,
    };

    let error = run(&root_path, &args).expect_err("an unknown model is an error");

    assert!(
        format!("{error:#}").contains("unknown codex model"),
        "{error:#}"
    );
}
