use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{dependents, Dependent, RefKind, RefsError};
use crate::planning::project::Project;

const VISION: &str = "doc/product/a/index.md";
const SECTION: &str = "doc/product/a/section_01.md";
const OTHER: &str = "doc/product/a/section_02.md";
const METAPLAN: &str = "doc/plans/a/index.md";
const PLAN: &str = "doc/plans/a/PLAN-a.md";

const SECTION_TEXT: &str = "# One\n\n## Retention\n\n### Window\n\ntext\n\n## Other\n\ntext\n";

fn vision(row: &str) -> String {
    format!("# Vision\n\n## Specification sections\n\n| # | Name |\n| --- | --- |\n{row}\n")
}

/// A temp repository holding `doc/` and the given files, loaded as a project.
fn load(files: &[(&str, &str)]) -> (TempDir, Project) {
    let temp = TempDir::new().unwrap();
    fs::create_dir_all(temp.path().join("doc")).unwrap();
    for (rel, text) in files {
        let path = temp.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let project = Project::load(temp.path()).unwrap();
    (temp, project)
}

fn query(project: &Project, target: &str, anchor: Option<&str>) -> Vec<Dependent> {
    dependents(project, Path::new(target), anchor).unwrap()
}

/// `(path, line, kind, anchor)` of every dependent.
fn keys(found: &[Dependent]) -> Vec<(&str, usize, RefKind, Option<&str>)> {
    found
        .iter()
        .map(|d| {
            let path = d.path.to_str().unwrap();
            (path, d.line, d.kind, d.anchor.as_deref())
        })
        .collect()
}

#[test]
fn anchored_query_keeps_whole_enclosed_and_enclosing_references() {
    let links = "# Two\n[w](section_01.md)\n[o](section_01.md#other)\n[d](section_01.md#window)\n";
    let metaplan = "# M\n\n## 1. A (`PLAN-a.md`)\n\nCovers: section_01#retention\n";
    let (_temp, project) = load(&[
        (SECTION, SECTION_TEXT),
        (OTHER, links),
        (METAPLAN, metaplan),
    ]);

    let parent = query(&project, SECTION, Some("retention"));
    assert_eq!(
        keys(&parent),
        [
            (METAPLAN, 3, RefKind::Covers, Some("retention")),
            (OTHER, 2, RefKind::Link, None),
            (OTHER, 4, RefKind::Link, Some("window")),
        ]
    );
    let child = query(&project, SECTION, Some("window"));
    assert_eq!(keys(&child), keys(&parent));
}

#[test]
fn path_tokens_are_links_and_keep_the_anchor_they_name() {
    let text = "# Two\nSee doc/product/a/section_01.md.\n\
                See `doc/product/a/section_01.md#other`.\n\
                See doc/product/a/section_01.md#gone and doc/product/a/section_01.md#window.\n";
    let (_temp, project) = load(&[(SECTION, SECTION_TEXT), (OTHER, text)]);

    let found = query(&project, SECTION, Some("retention"));
    assert_eq!(
        keys(&found),
        [
            (OTHER, 2, RefKind::Link, None),
            (OTHER, 4, RefKind::Link, Some("window")),
        ]
    );
    assert_eq!(found[0].text, SECTION);
    let all = query(&project, SECTION, None);
    let anchors: Vec<_> = all.iter().map(|d| d.anchor.as_deref()).collect();
    assert_eq!(anchors, [None, Some("other"), Some("gone"), Some("window")]);
}

#[test]
fn implements_lines_are_listed_at_their_own_line_and_a_done_plan_is_locked() {
    let plan = "# P\n\nImplements: section_01\n\nImplements (stage:one): section_01#window\n";
    let done = "doc/plans/a/DONE-PLAN-a.md";
    let (_temp, project) = load(&[(SECTION, SECTION_TEXT), (done, plan)]);

    let found = query(&project, SECTION, Some("other"));
    assert_eq!(keys(&found), [(done, 3, RefKind::Implements, None)]);
    let found = query(&project, SECTION, None);
    assert_eq!(
        keys(&found),
        [
            (done, 3, RefKind::Implements, None),
            (done, 5, RefKind::Implements, Some("window")),
        ]
    );
    assert_eq!(found[1].text, "section_01#window");
    assert!(found.iter().all(|d| d.locked), "{found:?}");
}

#[test]
fn a_plan_stub_replaces_the_link_on_its_heading() {
    let metaplan = "# M\n\n## 1. A (`PLAN-a.md`)\n\nAfter `PLAN-a.md`.\n";
    let (_temp, project) = load(&[(METAPLAN, metaplan), (PLAN, "# P\n")]);

    let found = query(&project, PLAN, None);
    assert_eq!(
        keys(&found),
        [
            (METAPLAN, 3, RefKind::Stub, None),
            (METAPLAN, 5, RefKind::Link, None),
        ]
    );
    assert!(!found[0].locked);
}

#[test]
fn a_vision_row_that_links_to_its_section_is_listed_once() {
    let text = vision("| 01 | [One](section_01.md#other) |");
    let (_temp, project) = load(&[(VISION, text.as_str()), (SECTION, SECTION_TEXT)]);

    let found = query(&project, SECTION, Some("retention"));
    assert_eq!(keys(&found), [(VISION, 7, RefKind::Stub, None)]);
}

#[test]
fn unknown_targets_are_refused() {
    let (_temp, project) = load(&[(SECTION, SECTION_TEXT)]);
    let missing = dependents(&project, Path::new("doc/none.md"), None).unwrap_err();
    assert_eq!(
        missing.to_string(),
        "doc/none.md is not a document under doc/"
    );
    for anchor in ["nope", "loom-metadata", "stage:one"] {
        let error = dependents(&project, Path::new(SECTION), Some(anchor)).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{SECTION} has no heading #{anchor}")
        );
    }
}

#[test]
fn a_plan_with_several_copies_is_refused() {
    let stray = "doc/plans/a/archive/PLAN-a.md";
    let conflict = "doc/plans/PLAN-a.md";
    for copy in [stray, conflict] {
        let (_temp, project) = load(&[(PLAN, "# P\n"), (copy, "# Q\n")]);
        let mut paths = vec![PathBuf::from(PLAN), PathBuf::from(copy)];
        paths.sort();
        for target in [PLAN, copy] {
            let error = dependents(&project, Path::new(target), None).unwrap_err();
            let slug = "a".to_string();
            let paths = paths.clone();
            assert_eq!(error, RefsError::PlanCopies { slug, paths });
        }
    }
}

#[test]
fn a_path_token_takes_no_anchor_from_a_link_or_a_longer_path() {
    let token = "doc/product/a/section_01.md#window";
    let other = "doc/product/a/section_01.md#other";
    let text = format!(
        "# Two\n\
         Rules: {token}, unlike [{other}](index.md).\n\
         Rules: {token}, unlike [x](/{other}).\n\
         Rules: {token}, unlike old/{other}.\n\
         Rules: {token}, unlike doc/product/a/section_01.md.bak.\n"
    );
    let (_temp, project) = load(&[(SECTION, SECTION_TEXT), (OTHER, text.as_str())]);

    assert_eq!(keys(&query(&project, SECTION, Some("other"))), []);
    let expected: Vec<_> = (2..=5)
        .map(|line| (OTHER, line, RefKind::Link, Some("window")))
        .collect();
    assert_eq!(keys(&query(&project, SECTION, None)), expected);
}

#[test]
fn two_anchors_of_one_path_on_a_line_have_distinct_texts() {
    let text = "# Two\ndoc/product/a/section_01.md#window and doc/product/a/section_01.md#other\n";
    let (_temp, project) = load(&[(SECTION, SECTION_TEXT), (OTHER, text)]);

    let found = query(&project, SECTION, None);
    let texts: Vec<_> = found.iter().map(|d| d.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "doc/product/a/section_01.md#other",
            "doc/product/a/section_01.md#window",
        ]
    );
}

#[test]
fn a_target_sharing_its_document_id_is_refused() {
    for twin in ["doc/product/a/section_1.md", "doc/product/a/section_01"] {
        let (_temp, project) = load(&[(SECTION, SECTION_TEXT), (twin, "# Twin\n")]);
        for target in [SECTION, twin] {
            let error = dependents(&project, Path::new(target), None).unwrap_err();
            let message = error.to_string();
            assert!(message.contains(SECTION), "{message}");
            assert!(message.contains(twin), "{message}");
        }
    }
}

#[test]
fn about_lines_of_a_findings_ledger_are_not_listed() {
    let ledger = "# Findings\n\n## F-1 T\nAbout: doc/product/a/section_01.md#window\n\
                  About: [s](../../product/a/section_01.md)\nStatus: open\n\n\
                  See [s](../../product/a/section_01.md).\n";
    let path = "doc/plans/a/findings.md";
    let note = "doc/plans/a/note.md";
    let (_temp, project) = load(&[
        (SECTION, SECTION_TEXT),
        (path, ledger),
        (note, "About: doc/product/a/section_01.md\n"),
    ]);

    assert_eq!(
        keys(&query(&project, SECTION, None)),
        [
            (path, 8, RefKind::Link, None),
            (note, 1, RefKind::Link, None),
        ]
    );
}

#[test]
fn a_link_on_an_implements_line_is_listed_only_for_a_query_the_claim_misses() {
    let plan = "# P\n\nImplements (stage:one): section_01#window, see \
                `doc/product/a/section_01.md#other`\n\
                Implements (stage:two): section_01#window, see \
                `doc/product/a/section_01.md#window`\n";
    let (_temp, project) = load(&[(SECTION, SECTION_TEXT), (PLAN, plan)]);

    assert_eq!(
        keys(&query(&project, SECTION, Some("window"))),
        [
            (PLAN, 3, RefKind::Implements, Some("window")),
            (PLAN, 4, RefKind::Implements, Some("window")),
        ]
    );
    assert_eq!(
        keys(&query(&project, SECTION, Some("other"))),
        [(PLAN, 3, RefKind::Link, Some("other"))]
    );
}
