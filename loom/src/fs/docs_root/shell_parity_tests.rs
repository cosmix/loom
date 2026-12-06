//! The shell resolver in `loom-hooks/_bounded.sh` must agree with the Rust rules: the same
//! names pass `_loom_docs_root_safe` and `DocsRoot::parse`, and the remap line is the same
//! bytes.

use std::path::PathBuf;
use std::process::Command;

use super::{docs_root_remap_line, DocsRoot};

fn bounded_library() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("loom-hooks")
        .join("_bounded.sh")
}

/// Run `body` in bash with `_bounded.sh` sourced; `args` become `$@`. The environment is
/// cleared of `LOOM_*` so a live session's `LOOM_DOCS_ROOT` cannot leak in.
fn bash(body: &str, args: &[&str]) -> String {
    let mut command = Command::new("bash");
    command
        .arg("-c")
        .arg(format!(
            "source \"{}\"; {body}",
            bounded_library().display()
        ))
        .arg("bash")
        .args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            command.env_remove(key);
        }
    }
    let output = command.output().expect("run bash");
    assert!(
        output.status.success(),
        "bash failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf-8 output")
}

#[test]
fn the_shell_remap_line_matches_the_rust_line_byte_for_byte() {
    for name in ["docs", "my.docs", "documentation"] {
        let root = DocsRoot::parse(name).expect("valid root");
        let rust = docs_root_remap_line(&root).expect("a remap line");
        let shell = bash("_loom_docs_remap_line \"$1\"", &[name]);
        assert_eq!(shell, format!("{rust}\n"), "{name}");
    }
    assert_eq!(bash("_loom_docs_remap_line doc", &[]), "");
}

/// Names both the shell gate and `DocsRoot::parse` accept.
fn accepted_names(longest: &str) -> Vec<&str> {
    vec![
        "doc", "docs", "Docs", "my.docs", "doc.d", "a.b", ".docs", "_d", "doc_s-1", longest,
    ]
}

/// Names both the shell gate and `DocsRoot::parse` reject.
fn rejected_names(long: &str) -> Vec<&str> {
    vec![
        "",
        ".",
        "..",
        "...",
        "doc..",
        "x..y",
        "..doc",
        "doc.",
        "a.b.",
        "-x",
        "a*b",
        "a b",
        "x/y",
        "docé",
        "a\nb",
        long,
        "plans",
        "Plans",
        "Product",
        "PRODUCT",
        "loom",
        "LOOM",
        ".git",
        ".GIT",
        ".loom",
        ".Loom",
        ".worktrees",
        ".WorkTrees",
        ".claude",
        ".Claude",
        ".codex",
        ".CODEX",
    ]
}

#[test]
fn the_shell_name_gate_accepts_and_rejects_what_parse_does() {
    let long = "a".repeat(256);
    let longest = "a".repeat(255);
    let mut names = accepted_names(&longest);
    names.extend(rejected_names(&long));
    let shell = bash(
        "for n in \"$@\"; do if _loom_docs_root_safe \"$n\"; then echo 1; else echo 0; fi; done",
        &names,
    );
    let verdicts: Vec<&str> = shell.lines().collect();
    assert_eq!(verdicts.len(), names.len(), "{shell}");
    for (name, verdict) in names.iter().zip(verdicts) {
        let accepted = DocsRoot::parse(name).is_ok();
        assert_eq!(
            verdict == "1",
            accepted,
            "{name:?}: the shell says {verdict}, Rust parse accepted: {accepted}"
        );
    }
}
