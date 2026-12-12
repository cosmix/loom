use std::path::Path;

use tempfile::TempDir;

use super::find_stub_marker;
use crate::verify::goal_backward::result::{GapType, VerificationGap};
use crate::verify::goal_backward::verify_artifacts;

/// Text and line of the marker found in `content` under the syntax of `path`.
fn marker(path: &str, content: &str) -> Option<(String, usize)> {
    find_stub_marker(Path::new(path), content).map(|found| (found.text, found.line))
}

fn found(text: &str, line: usize) -> Option<(String, usize)> {
    Some((text.to_string(), line))
}

fn gaps_for(name: &str, content: &str) -> Vec<VerificationGap> {
    let root = TempDir::new().unwrap();
    std::fs::write(root.path().join(name), content).unwrap();
    verify_artifacts(&[name.to_string()], root.path()).unwrap()
}

#[test]
fn rust_string_with_marker_passes() {
    assert_eq!(marker("a.rs", r#"const L: &str = "TODO: x";"#), None);
}

#[test]
fn rust_identifier_and_doc_prose_pass() {
    let content = "fn TODO_LIST() {}\n//! mentions unimplemented! and todo!()\n";
    assert_eq!(marker("a.rs", content), None);
}

#[test]
fn rust_comment_marker_is_reported() {
    assert_eq!(marker("a.rs", "// TODO: wire"), found("TODO", 1));
}

#[test]
fn rust_placeholder_after_doc_line_reports_its_line() {
    let content = "/// helper\nfn f() { todo!() }";
    assert_eq!(marker("a.rs", content), found("todo!(", 2));
}

#[test]
fn rust_panic_not_implemented_is_reported() {
    let content = r#"panic!("not implemented yet")"#;
    assert_eq!(
        marker("a.rs", content),
        found(r#"panic!("not implemented"#, 1)
    );
}

#[test]
fn typescript_string_holding_throw_passes() {
    let content = r#"const m = "throw new Error(\"Not implemented\")";"#;
    assert_eq!(marker("a.ts", content), None);
}

#[test]
fn typescript_comment_and_throw_are_reported() {
    assert_eq!(marker("a.ts", "/* FIXME: later */"), found("FIXME", 1));
    assert_eq!(
        marker("a.ts", r#"throw new Error("Not implemented")"#),
        found(r#"throw new Error("Not implemented"#, 1)
    );
}

#[test]
fn python_string_and_prose_comment_pass() {
    let content = "MSG = \"raise NotImplementedError\"\n# explains the TODO app\n";
    assert_eq!(marker("a.py", content), None);
}

#[test]
fn python_raise_is_reported_on_its_line() {
    let content = "def f():\n    raise NotImplementedError";
    assert_eq!(
        marker("a.py", content),
        found("raise NotImplementedError", 2)
    );
}

#[test]
fn elixir_raise_is_reported_with_and_without_a_module() {
    assert_eq!(
        marker("a.ex", r#"raise "not implemented""#),
        found(r#"raise "not implemented"#, 1)
    );
    assert_eq!(
        marker("a.ex", r#"raise RuntimeError, "not implemented""#),
        found(r#"raise RuntimeError, "not implemented"#, 1)
    );
}

#[test]
fn elixir_parenthesised_raise_is_reported() {
    assert_eq!(
        marker("a.ex", r#"raise(RuntimeError, "not implemented")"#),
        found(r#"raise(RuntimeError, "not implemented"#, 1)
    );
    assert_eq!(
        marker("a.ex", r#"raise("not implemented")"#),
        found(r#"raise("not implemented"#, 1)
    );
}

#[test]
fn go_panic_counts_only_as_code() {
    let quoted = r#"var s = "panic(\"not implemented\")""#;
    assert_eq!(marker("a.go", quoted), None);
    assert_eq!(
        marker("a.go", r#"panic("not implemented")"#),
        found(r#"panic("not implemented"#, 1)
    );
}

#[test]
fn kotlin_call_and_owned_comment_are_reported() {
    assert_eq!(
        marker("a.kt", r#"fun f() = TODO("later")"#),
        found("TODO(", 1)
    );
    assert_eq!(marker("a.kt", "// TODO(bob): x"), found("TODO", 1));
}

#[test]
fn html_text_passes_and_comment_is_reported() {
    assert_eq!(marker("a.html", "<p>TODO list</p>"), None);
    assert_eq!(marker("a.html", "<!-- TODO: markup -->"), found("TODO", 1));
}

#[test]
fn yaml_string_passes_and_comment_is_reported() {
    assert_eq!(marker("a.yaml", r#"title: "TODO""#), None);
    assert_eq!(marker("a.yaml", "# FIXME: set"), found("FIXME", 1));
}

#[test]
fn files_without_a_scanner_are_not_checked() {
    let content = "TODO: x\n// FIXME: y\ntodo!()\n";
    for name in ["data.json", "notes.txt", "README.md"] {
        assert_eq!(marker(name, content), None, "{name}");
        let gaps = gaps_for(name, content);
        assert!(gaps.is_empty(), "{name}: {gaps:?}");
    }
}

#[test]
fn marker_word_in_running_comment_text_passes() {
    assert_eq!(marker("a.rs", "// see the TODO list"), None);
}

#[test]
fn earliest_marker_of_either_kind_wins() {
    let comment_first = "\n\n// TODO: a\n\n\n\n\n\ntodo!()\n";
    assert_eq!(marker("a.rs", comment_first), found("TODO", 3));
    let body_first = "\n\ntodo!()\n\n\n\n\n\n// TODO: a\n";
    assert_eq!(marker("a.rs", body_first), found("todo!(", 3));
}

#[test]
fn marker_line_is_the_line_of_the_word_in_a_block_comment() {
    let content = "/*\n *\n * FIXME later\n */\n";
    assert_eq!(marker("a.rs", content), found("FIXME", 3));
}

#[test]
fn placeholder_quoted_before_real_one_is_skipped() {
    let content = "const S: &str = \"todo!()\";\nfn f() { todo!() }\n";
    assert_eq!(marker("a.rs", content), found("todo!(", 2));
}

#[test]
fn stub_gap_names_marker_line_and_path() {
    let gaps = gaps_for("a.rs", "fn f() {\n    todo!()\n}\n");
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(matches!(gaps[0].gap_type, GapType::ArtifactStub));
    let description = &gaps[0].description;
    assert!(
        description.starts_with("Artifact contains stub 'todo!(' at line 2: "),
        "{description}"
    );
    assert!(description.ends_with("a.rs"), "{description}");
    assert_eq!(
        gaps[0].suggestion,
        "Replace 'todo!(' with actual implementation"
    );
}

#[test]
fn quoted_marker_file_has_no_gap() {
    let gaps = gaps_for("a.rs", "const L: &str = \"TODO: x\";\n");
    assert!(gaps.is_empty(), "{gaps:?}");
}
