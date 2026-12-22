use super::{agy_task_text, task_text, WORKER_PREAMBLE};
use crate::native_worker::protocol::wire::DEVELOPER_INSTRUCTIONS;
use crate::utils::sha256_hex;
use std::path::Path;

#[test]
fn preamble_bytes_are_stable() {
    assert_eq!(
        sha256_hex(WORKER_PREAMBLE.as_bytes()),
        "f076dae3b3cd53bc06d0b12ffee2a30e3672a5d09ed07d4ee2fa8bff0d93725f"
    );
}

#[test]
fn task_text_layout_is_preamble_blank_line_marker_blank_line_brief() {
    assert_eq!(task_text(Path::new("brief.md"), "do work"), format!(
        "{}\n\nYour brief follows. It was read from brief.md; relative paths in it resolve from that file's directory.\n\ndo work",
        WORKER_PREAMBLE
    ));
}

#[test]
fn task_text_keeps_braces_in_the_brief() {
    assert!(task_text(Path::new("brief.md"), "{a} {{b}} {}").ends_with("\n\n{a} {{b}} {}"));
}

#[test]
fn task_text_names_the_brief_path() {
    assert!(task_text(Path::new("some/path.md"), "brief").contains("read from some/path.md;"));
}

#[test]
fn preamble_ends_with_task_marker_and_no_newline() {
    assert!(WORKER_PREAMBLE.ends_with("=== TASK ==="));
}

#[test]
fn agy_task_text_is_the_developer_instructions_then_the_task_text() {
    let path = Path::new("doc/briefs/w1.md");
    let text = agy_task_text(path, "do work");
    assert!(text.starts_with(&format!("{DEVELOPER_INSTRUCTIONS}\n\n{WORKER_PREAMBLE}")));
    assert!(text.contains("read from doc/briefs/w1.md;"));
    assert!(text.ends_with("\n\ndo work"));
    assert_eq!(
        text,
        format!("{DEVELOPER_INSTRUCTIONS}\n\n{}", task_text(path, "do work"))
    );
}
