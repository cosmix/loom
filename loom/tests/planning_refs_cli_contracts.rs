//! Contracts for `loom plan refs`: every kind of dependent, anchor matching by heading span,
//! and exit 2 with nothing on stdout for a target it cannot answer for.

#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

const VISION: &str = "doc/product/alpha/index.md";
const SECTION: &str = "doc/product/alpha/section_01.md";
const SECTION_TWO: &str = "doc/product/alpha/section_02.md";
const METAPLAN: &str = "doc/plans/alpha/index.md";
const PLAN: &str = "doc/plans/alpha/PLAN-alpha.md";
const PLAN_BETA: &str = "doc/plans/alpha/PLAN-beta.md";
const PLAN_COPY: &str = "doc/plans/PLAN-alpha.md";

const VISION_TEXT: &str = "# Vision\n\n## Specification sections\n\n| # | Section |\n\
                           | --- | --- |\n| 01 | Workflow |\n| 02 | Storage |\n";
const SECTION_TEXT: &str = "# Section 01\n\nThe workflow.\n\n## Retention\n\nKeep the data.\n\n\
                            ### Window\n\nThirty days.\n\n## Other\n\nOther rules.\n";
const SECTION_TWO_TEXT: &str = "# Section 02\n\nThe storage.\n\n\
                                [r](section_01.md#retention)\n\n[d](section_01.md#window)\n\n\
                                [o](section_01.md#other)\n\n[w](section_01.md)\n";
const METAPLAN_TEXT: &str = "# Metaplan\n\n## 1. Alpha (`PLAN-alpha.md`)\n\n\
                             Covers: section_01#retention\n\n## 2. Beta (`PLAN-beta.md`)\n\n\
                             Covers: section_01#other\n";
const PLAN_TEXT: &str = "# Plan: Alpha\n\nImplements: section_01#retention\n";
const PLAN_BETA_TEXT: &str = "# Plan: Beta\n\nImplements: section_01#other\n";

const FIXTURE: [(&str, &str); 6] = [
    (VISION, VISION_TEXT),
    (SECTION, SECTION_TEXT),
    (SECTION_TWO, SECTION_TWO_TEXT),
    (METAPLAN, METAPLAN_TEXT),
    (PLAN, PLAN_TEXT),
    (PLAN_BETA, PLAN_BETA_TEXT),
];

fn tmp() -> (TempDir, PathBuf) {
    let builder = tempfile::Builder::new().prefix("loom-plan-refs-").clone();
    let temp = builder.tempdir_in(std::env::temp_dir()).unwrap();
    let path = temp.path().to_path_buf();
    (temp, path)
}

fn put(root: &Path, rel: &str, content: impl AsRef<[u8]>) {
    fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
    fs::write(root.join(rel), content).unwrap();
}

/// A git repository (no commit) holding `files`.
fn repo(files: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let (temp, root) = tmp();
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status();
    assert!(init.unwrap().success(), "git init");
    for (rel, text) in files {
        put(&root, rel, text);
    }
    (temp, root)
}

/// Runs `loom plan refs <args>` in `dir` with a scratch `LOOM_HOME` and no inherited `LOOM_*`.
fn refs(dir: &Path, args: &[&str], envs: &[(&str, &Path)]) -> Output {
    let mut command = helpers::loom_cmd();
    command
        .current_dir(dir)
        .args(["plan", "refs"])
        .args(args)
        .envs(envs.iter().copied());
    command.output().expect("run loom plan refs")
}

fn refs_json(root: &Path, target: &str) -> Value {
    let output = refs(root, &[target, "--json"], &[]);
    let text = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code();
    assert_eq!(code, Some(0), "{target}: stdout {text} stderr {stderr}");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: stdout {text} stderr {stderr}"))
}

fn ref_list(out: &Value) -> Vec<Value> {
    out["refs"]
        .as_array()
        .cloned()
        .unwrap_or_else(|| panic!("no refs array: {out:#}"))
}

/// The 1-based number of the first line of `text` that contains `needle`.
fn line_of(text: &str, needle: &str) -> u64 {
    let index = text.lines().position(|line| line.contains(needle));
    let index = index.unwrap_or_else(|| panic!("fixture lacks {needle:?}"));
    index as u64 + 1
}

fn has(refs: &[Value], kind: &str, path: &str, anchor: Option<&str>) -> bool {
    refs.iter()
        .any(|r| r["kind"] == kind && r["path"] == path && r["anchor"].as_str() == anchor)
}

/// Asserts exit 2, nothing on stdout, and a `loom plan refs: ` stderr line holding every needle.
fn assert_refused(output: &Output, needles: &[&str]) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout {stdout} stderr {stderr}"
    );
    assert!(stdout.is_empty(), "stdout must be empty: {stdout}");
    let named = stderr.lines().any(|line| {
        line.starts_with("loom plan refs: ") && needles.iter().all(|n| line.contains(n))
    });
    assert!(
        named,
        "no 'loom plan refs: ' line naming {needles:?}: {stderr}"
    );
}

#[test]
fn refs_lists_links_covers_implements_and_the_stub() {
    let (_temp, root) = repo(&FIXTURE);
    let out = refs_json(&root, &format!("{SECTION}#retention"));
    assert_eq!(out["target"], SECTION, "{out:#}");
    assert_eq!(out["anchor"], "retention", "{out:#}");
    let list = ref_list(&out);
    let find = |kind: &str, path: &str| -> Value {
        let found = list
            .iter()
            .find(|r| r["kind"] == kind && r["path"] == path && r["anchor"] == "retention");
        found
            .cloned()
            .unwrap_or_else(|| panic!("no {kind} ref from {path}: {out:#}"))
    };
    let link = find("link", SECTION_TWO);
    let r_line = line_of(SECTION_TWO_TEXT, "[r](");
    assert_eq!(link["line"], r_line, "link line: {out:#}");
    let covers = find("covers", METAPLAN);
    let entry_line = line_of(METAPLAN_TEXT, "## 1. Alpha");
    assert_eq!(covers["line"], entry_line, "covers line: {out:#}");
    let implements = find("implements", PLAN);
    let implements_line = line_of(PLAN_TEXT, "Implements:");
    assert_eq!(
        implements["line"], implements_line,
        "implements line: {out:#}"
    );
    let text = implements["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("section_01#retention"),
        "implements text: {out:#}"
    );
    let stub = list
        .iter()
        .find(|r| r["kind"] == "stub" && r["path"] == VISION);
    let stub = stub.unwrap_or_else(|| panic!("no stub ref from the vision: {out:#}"));
    assert_eq!(
        stub["line"],
        line_of(VISION_TEXT, "| 01 |"),
        "stub line: {out:#}"
    );
}

#[test]
fn refs_keeps_to_the_named_heading() {
    let (_temp, root) = repo(&FIXTURE);
    let out = refs_json(&root, &format!("{SECTION}#retention"));
    let list = ref_list(&out);
    assert!(!list.iter().any(|r| r["anchor"] == "other"), "{out:#}");
    let beta = |list: &[Value]| list.iter().any(|r| r["path"] == PLAN_BETA);
    assert!(!beta(&list), "PLAN-beta covers another heading: {out:#}");
    assert!(
        has(&list, "link", SECTION_TWO, None),
        "whole-document link: {out:#}"
    );
    assert!(
        has(&list, "link", SECTION_TWO, Some("window")),
        "subsection: {out:#}"
    );

    let out = refs_json(&root, &format!("{SECTION}#window"));
    let list = ref_list(&out);
    let enclosing = has(&list, "link", SECTION_TWO, Some("retention"));
    assert!(enclosing, "enclosing heading link: {out:#}");
    assert!(!list.iter().any(|r| r["anchor"] == "other"), "{out:#}");

    let out = refs_json(&root, SECTION);
    let list = ref_list(&out);
    assert!(beta(&list), "unanchored query lists PLAN-beta: {out:#}");
    assert!(has(&list, "link", SECTION_TWO, Some("other")), "{out:#}");
}

#[test]
fn refs_refuses_a_heading_the_document_lacks() {
    let (_temp, root) = repo(&FIXTURE);
    let output = refs(&root, &[&format!("{SECTION}#nope"), "--json"], &[]);
    assert_refused(&output, &["nope"]);
    let output = refs(&root, &["doc/product/alpha/missing.md"], &[]);
    assert_refused(&output, &[]);

    let (temp, _) = tmp();
    let dir = temp.path().join("outside");
    for (rel, text) in FIXTURE {
        put(&dir, rel, text);
    }
    let ceiling = [("GIT_CEILING_DIRECTORIES", temp.path())];
    let output = refs(&dir, &[SECTION], &ceiling);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "outside a repository: {stderr}"
    );
    assert!(stdout.is_empty(), "stdout must be empty: {stdout}");
}

#[test]
fn refs_refuses_a_plan_with_two_copies() {
    let (_temp, root) = repo(&FIXTURE);
    put(
        &root,
        PLAN_COPY,
        "# Plan: Alpha copy\n\nImplements: section_01#other\n",
    );
    let linked = format!("{SECTION_TWO_TEXT}\n[p](../../plans/PLAN-alpha.md)\n");
    put(&root, SECTION_TWO, linked);
    for target in [PLAN_COPY, PLAN] {
        let output = refs(&root, &[target, "--json"], &[]);
        assert_refused(&output, &[PLAN, PLAN_COPY]);
    }
}
