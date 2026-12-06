//! Test fixtures shared by the evaluation, engine and store-write tests: scratch projects and
//! summaries written the way `seal` writes them, hashed from the current sources.

use crate::fs::docs_root::DocsRoot;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::planning::briefs::bundle_files;
use crate::planning::project::Project;
use crate::planning::runtime::{runtime_paths_under, RuntimePaths};
use crate::planning::summary::evaluate::{bundle_hashes, cite_key, members_hash};
use crate::planning::summary::format::{self, FrontMatter, SummaryFile, SummaryKind};
use crate::planning::summary::hashes::SourceHashes;
use crate::planning::summary::seal::{seal, SealError};
use crate::planning::summary::store;

pub(crate) const VISION: &str = "doc/product/demo/index.md";
pub(crate) const S1: &str = "doc/product/demo/section_01.md";
pub(crate) const S2: &str = "doc/product/demo/section_02.md";
pub(crate) const META: &str = "doc/plans/demo/index.md";
pub(crate) const PRODUCT: &str = "overview/demo/product";
pub(crate) const VISION_ID: &str = "demo/product/vision";
pub(crate) const METAPLAN_ID: &str = "demo/metaplan/index";
pub(crate) const ID1: &str = "demo/product/section_01";
pub(crate) const ID2: &str = "demo/product/section_02";

/// A scratch repository with a loom user dir beside it.
pub(crate) struct Fixture {
    _temp: TempDir,
    pub root: PathBuf,
    pub paths: RuntimePaths,
}

/// A repository under a fresh temp dir holding `files`.
pub(crate) fn fixture(files: &[(&str, &str)]) -> Fixture {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = temp.path().join("repo");
    let home = temp.path().join("home");
    fs::create_dir_all(&root).expect("root");
    fs::create_dir_all(&home).expect("home");
    for (rel, text) in files {
        put(&root, rel, text);
    }
    let paths = runtime_paths_under(&home, &root).expect("runtime paths");
    Fixture {
        _temp: temp,
        root,
        paths,
    }
}

/// A vision listing sections 01 and 02, both written with `## A` and `## B`.
pub(crate) fn two_sections() -> Fixture {
    let (s1, s2) = (section(1, "Alpha.", "Beta."), section(2, "Alpha.", "Beta."));
    fixture(&[(VISION, &vision(&[1, 2])), (S1, &s1), (S2, &s2)])
}

/// Two features with distinct product and engineering members, plus a standalone plan.
pub(crate) fn two_features() -> Fixture {
    fixture(&[
        (VISION, &vision(&[1])),
        (S1, &section(1, "Alpha.", "Beta.")),
        (META, &metaplan(&["PLAN-x.md"])),
        ("doc/plans/demo/PLAN-x.md", "# Plan: X\n\nDoes x.\n"),
        ("doc/product/other/index.md", &vision(&[1])),
        (
            "doc/product/other/section_01.md",
            &section(1, "Other alpha.", "Other beta."),
        ),
        ("doc/plans/other/index.md", &metaplan(&["PLAN-y.md"])),
        (
            "doc/plans/other/PLAN-y.md",
            "# Plan: Y\n\nDoes y with more detail.\n",
        ),
        (
            "doc/plans/PLAN-solo.md",
            "# Plan: Solo\n\nImplements: none\n",
        ),
    ])
}

/// Write `draft` as the draft of summary `id` and seal it the way `loom plan summary seal` does.
pub(crate) fn seal_draft(f: &Fixture, id: &str, draft: &str) -> Result<(), SealError> {
    let path = f.paths.drafts.join(format!("{id}.md"));
    fs::create_dir_all(path.parent().expect("parent")).expect("drafts dir");
    fs::write(&path, draft).expect("write draft");
    seal(&f.root, &f.paths, id, false).map(|_| ())
}

pub(crate) fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, text).expect("write");
}

pub(crate) fn load(root: &Path) -> Project {
    Project::load(root).expect("load project")
}

/// A vision whose `Specification sections` table lists `numbers`.
pub(crate) fn vision(numbers: &[u32]) -> String {
    let rows: String = numbers
        .iter()
        .map(|n| format!("| {n:02} | S{n} |\n"))
        .collect();
    format!("# Vision\n\n## Specification sections\n\n| # | Section |\n| --- | --- |\n{rows}")
}

/// A product section with headings `## A` and `## B` holding `a` and `b`.
pub(crate) fn section(n: u32, a: &str, b: &str) -> String {
    format!("# Section {n:02}\n\nIntro.\n\n## A\n\n{a}\n\n## B\n\n{b}\n")
}

/// A metaplan naming each plan file of `files`.
pub(crate) fn metaplan(files: &[&str]) -> String {
    let entry = |(i, f): (usize, &&str)| format!("## {}. E{} (`{f}`)\n\n", i + 1, i + 1);
    let entries: String = files.iter().enumerate().map(entry).collect();
    format!("# Metaplan\n\n{entries}")
}

/// Write `file` rendered as summary `id` with plain `std::fs` (as a hand edit or a pull would).
pub(crate) fn write_file(root: &Path, id: &str, file: &SummaryFile) -> String {
    let text = format::render(file, &DocsRoot::default());
    put(
        root,
        &store::summary_path(id, &DocsRoot::default()).to_string_lossy(),
        &text,
    );
    text
}

fn cites_for(project: &Project, id: &str, refs: &[(PathBuf, &str)]) -> BTreeMap<String, String> {
    let hashes = SourceHashes::new(project);
    refs.iter()
        .map(|(path, anchor)| {
            let span = hashes
                .span(path, anchor)
                .unwrap_or_else(|| panic!("{id}: no anchor {anchor}"));
            (cite_key(path, anchor), span.hash.clone())
        })
        .collect()
}

/// `link#anchor`, or `link` alone for the preamble.
fn target(link: &str, anchor: &str) -> String {
    if anchor.is_empty() {
        link.to_string()
    } else {
        format!("{link}#{anchor}")
    }
}

fn with_body(id: &str, front: FrontMatter, body: &str) -> SummaryFile {
    let parsed = format::parse_draft(id, body, &DocsRoot::default())
        .unwrap_or_else(|e| panic!("{id} draft: {e:?}"));
    SummaryFile {
        front,
        title: parsed.title,
        blocks: parsed.blocks,
    }
}

/// A sealed document summary of `id` with one `<text> [§](<source>#<anchor>)` sentence per
/// pair, hashed from the current project; written and returned.
pub(crate) fn seal_document(root: &Path, id: &str, lines: &[(&str, &str)]) -> SummaryFile {
    let cited: Vec<(&str, Vec<&str>)> = lines.iter().map(|(text, a)| (*text, vec![*a])).collect();
    seal_document_citing(root, id, &cited)
}

/// Like [`seal_document`], but each sentence cites every anchor of its list, in order.
pub(crate) fn seal_document_citing(
    root: &Path,
    id: &str,
    lines: &[(&str, Vec<&str>)],
) -> SummaryFile {
    let project = load(root);
    let source = store::source_of(&project, id).unwrap_or_else(|| panic!("no source for {id}"));
    let link = store::link_from_summary(id, &source, &DocsRoot::default());
    let body: String = lines
        .iter()
        .map(|(text, anchors)| {
            let links: Vec<String> = anchors
                .iter()
                .map(|a| format!("[§]({})", target(&link, a)))
                .collect();
            format!("{text} {}\n\n", links.join(" "))
        })
        .collect();
    let refs: Vec<(PathBuf, &str)> = lines
        .iter()
        .flat_map(|(_, anchors)| anchors.iter().map(|a| (source.clone(), *a)))
        .collect();
    let front = FrontMatter {
        kind: SummaryKind::Document,
        of: source.to_string_lossy().into_owned(),
        file: SourceHashes::new(&project)
            .file_hash(&source)
            .map(str::to_string),
        bundle: bundle_hashes(&project, &bundle_files(&project, &source)),
        cites: cites_for(&project, id, &refs),
        members: BTreeMap::new(),
    };
    let file = with_body(id, front, &format!("# {id}\n\n{body}"));
    write_file(root, id, &file);
    file
}

/// A sealed overview `id` citing `(member id, member sentence text)` pairs and the raw
/// passages `(path, anchor)`; `members` records every member in scope now.
pub(crate) fn seal_overview(
    root: &Path,
    id: &str,
    cited: &[(&str, &str)],
    raw: &[(&str, &str)],
) -> SummaryFile {
    let project = load(root);
    let mut body = String::from("# Overview\n\n");
    for (i, (member, text)) in cited.iter().enumerate() {
        let sid = format::sentence_id(text);
        let link = store::link_from_summary(
            id,
            &store::summary_path(member, &DocsRoot::default()),
            &DocsRoot::default(),
        );
        body.push_str(&format!("Member {i} is kept. [§]({link}#{sid})\n\n"));
    }
    for (i, (path, anchor)) in raw.iter().enumerate() {
        let link = store::link_from_summary(id, Path::new(path), &DocsRoot::default());
        body.push_str(&format!(
            "Point {i} holds. [§]({})\n\n",
            target(&link, anchor)
        ));
    }
    let refs: Vec<(PathBuf, &str)> = raw.iter().map(|(p, a)| (PathBuf::from(p), *a)).collect();
    let front = FrontMatter {
        kind: SummaryKind::Overview,
        of: id.to_string(),
        file: None,
        bundle: BTreeMap::new(),
        cites: cites_for(&project, id, &refs),
        members: members_now(root, &project, id),
    };
    let file = with_body(id, front, &body);
    write_file(root, id, &file);
    file
}

fn members_now(root: &Path, project: &Project, id: &str) -> BTreeMap<String, String> {
    let scope = store::Scope::of(project, id).expect("overview scope");
    let members = scope.product;
    members
        .into_iter()
        .filter_map(|m| {
            let text = fs::read_to_string(root.join(store::summary_path(&m, &DocsRoot::default())))
                .ok()?;
            let file = format::parse(&store::summary_path(&m, &DocsRoot::default()), &text).ok()?;
            Some((m, members_hash(&file)))
        })
        .collect()
}
