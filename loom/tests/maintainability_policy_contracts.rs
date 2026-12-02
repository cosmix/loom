//! Contracts for the size rule: test files carry no file-length cap, and the
//! predicate that names a test file is structural (path components), never a
//! substring match on the word "test".

#[allow(dead_code)]
#[path = "maintainability/lexer.rs"]
mod lexer;
#[allow(dead_code)]
#[path = "maintainability/scanner.rs"]
mod scanner;

use std::path::Path;

const TEST_PATHS: [&str; 7] = [
    "src/a/tests.rs",
    "src/a/b_tests.rs",
    "src/a/tests_x/y.rs",
    "src/a/tests/fixture.rs",
    "src/test_git/repo.rs",
    "src/verify/impact_tests/failure_tests.rs",
    "tests/e2e/x.rs",
];

const PRODUCTION_PATHS: [&str; 8] = [
    "src/testrun/adapters/jest.rs",
    "src/testrun/adapters/go_test.rs",
    "src/verify/impact_tests/failure.rs",
    "src/verify/criteria/zero_tests.rs",
    "src/attestation.rs",
    "src/contest.rs",
    "src/native_worker/testkit/seed.rs",
    "build/assets.rs",
];

#[test]
fn test_path_predicate_matches_components_not_substrings() {
    let mut named = scanner::PRODUCTION_MODULES_NAMED_LIKE_TESTS.to_vec();
    named.sort_unstable();
    assert_eq!(named, ["impact_tests", "wiring_tests", "zero_tests"]);

    for path in TEST_PATHS {
        assert!(
            scanner::is_test_path(Path::new(path)),
            "{path} is a test path"
        );
    }
    for path in PRODUCTION_PATHS {
        assert!(
            !scanner::is_test_path(Path::new(path)),
            "{path} is production code and keeps the file cap"
        );
    }
}

fn padded_source(body: &str, total_lines: usize) -> String {
    let mut source = String::from(body);
    let used = body.lines().count();
    for index in used..total_lines {
        source.push_str(&format!("// filler line {index}\n"));
    }
    source
}

fn sixty_line_function() -> String {
    let mut body = String::from("fn long_case() {\n");
    for index in 0..58 {
        body.push_str(&format!("    let _v{index} = {index};\n"));
    }
    body.push_str("}\n");
    body
}

#[test]
fn test_files_have_no_length_cap_but_keep_the_function_cap() {
    let root = tempfile::TempDir::new().expect("temp crate root");
    let src = root.path().join("src");
    std::fs::create_dir_all(&src).expect("create src");
    std::fs::write(src.join("big.rs"), padded_source("", 450)).expect("write big.rs");
    let tests_source = padded_source(&sixty_line_function(), 450);
    assert_eq!(tests_source.lines().count(), 450);
    std::fs::write(src.join("big_tests.rs"), tests_source).expect("write big_tests.rs");

    let found = scanner::over_limit(root.path())
        .unwrap_or_else(|error| panic!("over_limit failed on a crate with only src/: {error}"));
    let mut entries: Vec<(String, Option<String>, usize)> = found
        .iter()
        .map(|entry| (entry.path.clone(), entry.function.clone(), entry.lines))
        .collect();
    entries.sort();

    assert_eq!(
        entries,
        vec![
            ("src/big.rs".to_string(), None, 450),
            (
                "src/big_tests.rs".to_string(),
                Some("long_case".to_string()),
                60
            ),
        ],
        "one file entry for the production file, one function entry for the test file"
    );
}
