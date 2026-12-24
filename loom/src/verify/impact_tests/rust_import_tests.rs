//! Package-name imports need manifest evidence before they select a test.

use super::*;

#[test]
fn an_unresolved_package_import_is_a_note_while_bound_tests_run() {
    let integration = ADD_TEST.replace("crate::add", "other::add");
    let temp = repo_with_base(
        ("Cargo.toml", CARGO_TOML),
        Some(("tests/add_test.rs", &integration)),
    );
    let root = temp.path().canonicalize().unwrap();
    let recorder = Recorder::default();

    let outcome = select_after_changing_add(&root, &recorder);

    let commands = recorder.commands.into_inner();
    assert_eq!(commands.len(), 1, "{commands:?}");
    let (command, _) = &commands[0];
    assert_eq!(
        command,
        "cargo test --lib -- --exact add_tests::adds_two tests::adds_in_unit"
    );
    assert_eq!(outcome.ran, vec![command.clone()]);
    assert_eq!(
        outcome.notes,
        [format!(
            "tests in tests/add_test.rs are not selected: they reach this stage's changes only \
             through an ambiguous call matched by name; {FULL_SUITE}"
        )]
    );
}

#[test]
fn an_import_of_the_packages_own_name_selects_the_integration_test() {
    let integration = ADD_TEST.replace("crate::add", "demo::add");
    let temp = repo_with_base(
        ("Cargo.toml", CARGO_TOML),
        Some(("tests/add_test.rs", &integration)),
    );
    let root = temp.path().canonicalize().unwrap();
    let recorder = Recorder::default();

    let outcome = select_after_changing_add(&root, &recorder);

    let commands = recorder.commands.into_inner();
    assert!(
        commands
            .iter()
            .any(|(command, _)| command.contains("--test add_test")),
        "{commands:?}"
    );
    assert!(outcome.notes.is_empty(), "{:?}", outcome.notes);
}

/// `add` called only inside `assert_eq!`: the macro's arguments are raw tokens,
/// and the Rust extractor still records the call.
const CALL_IN_ASSERT: &str =
    "use super::*;\n\n#[test]\nfn adds_in_unit() {\n    assert_eq!(add(1, 1), 2);\n}\n";

/// `add` named only inside `stringify!`, which never runs it.
const NAME_IN_STRINGIFY: &str = "use super::*;\n\n#[test]\nfn adds_in_unit() {\n    \
                                 assert!(!stringify!(add(1, 1)).is_empty());\n}\n";

#[test]
fn a_test_calling_a_changed_function_inside_an_assert_is_selected() {
    let temp = repo_with_base(
        ("Cargo.toml", CARGO_TOML),
        Some(("src/lib_tests.rs", CALL_IN_ASSERT)),
    );
    let root = temp.path().canonicalize().unwrap();
    let recorder = Recorder::default();

    select_after_changing_add(&root, &recorder);

    let commands = recorder.commands.into_inner();
    assert_eq!(commands.len(), 1, "{commands:?}");
    assert!(
        commands[0].0.contains("tests::adds_in_unit"),
        "{commands:?}"
    );
}

#[test]
fn a_test_naming_a_changed_function_only_inside_stringify_is_not_selected() {
    let temp = repo_with_base(
        ("Cargo.toml", CARGO_TOML),
        Some(("src/lib_tests.rs", NAME_IN_STRINGIFY)),
    );
    let root = temp.path().canonicalize().unwrap();
    let recorder = Recorder::default();

    select_after_changing_add(&root, &recorder);

    let commands = recorder.commands.into_inner();
    assert_eq!(commands.len(), 1, "{commands:?}");
    assert!(
        commands[0].0.contains("add_tests::adds_two"),
        "{commands:?}"
    );
    assert!(!commands[0].0.contains("adds_in_unit"), "{commands:?}");
}
