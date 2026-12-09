//! File-level evidence for reusing a test-runner pass.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::bound_options;
use crate::context::extract::rust::macro_calls::EVALUATING_MACROS;
use crate::context::graph_store::ResolvedGraph;
use crate::context::resolve::ImpactResult;
use crate::context::source_graph::{
    file_node_id, FileCoverage, SourceNodeKind, MAX_EXTRACTED_FILE_BYTES,
};
use crate::context::worktree_graph::WorktreeGraph;
use crate::fs::safe_read::read_bounded;
use crate::testrun::languages;

/// Changed file ids mapped to every test-file function that can witness them.
pub type Witnesses = BTreeMap<String, BTreeSet<String>>;

struct Patterns {
    declaration: Regex,
    assertion: Regex,
}

/// Rust test syntax beyond the language profile's `#[test]` and `assert!(`. The
/// profile also counts tests and assertions for the test-integrity gate, which
/// these must not change, so they widen only what this module treats as inline.
/// A test attribute is any whose last path segment contains `test`
/// (`#[tokio::test(..)]`, `#[rstest]`, `#[test_case(..)]`); `#[cfg(test)]` only
/// when its module body is inline, not for `mod tests;` or `#[path = ".."] mod tests;`.
const RUST_DECLARATION: &str = concat!(
    r"#\[\s*(?:\w+\s*::\s*)*\w*test\w*\s*[(\]]",
    r"|\b(?:proptest|quickcheck)\s*!",
    r"|#\[cfg\(\s*(?:(?:all|any)\(\s*)?test\b[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*",
    r"(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{",
);

/// Any `assert*!`, `debug_assert*!` or `assert_matches!` invocation.
const RUST_ASSERTION: &str = r"\b\w*assert\w*\s*!\s*[(\[{]";

/// A macro invocation at the start of an item or statement, as (path).
static MACRO_STATEMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)(?:^|[;{}\]])\s*((?:[A-Za-z_]\w*\s*::\s*)*[A-Za-z_]\w*)\s*!\s*[(\[{]")
        .expect("valid macro pattern")
});

static MACRO_RULES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bmacro_rules\s*!").expect("valid macro pattern"));

/// An attribute that expands one function into cases the graph has no node for
/// and libtest names `f::case_1`: `rstest`, `test_case`, `test_matrix` and the
/// `case` and `values` arguments of an rstest.
static CASE_ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"#\[\s*(?:\w+\s*::\s*)*(?:rstest|test_case|test_matrix|case|values)\b")
        .expect("valid attribute pattern")
});

/// A macro invocation at column 0, the item level of rustfmt-formatted code, as (path).
static ITEM_MACRO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^((?:[A-Za-z_]\w*\s*::\s*)*[A-Za-z_]\w*)\s*!\s*[(\[{]")
        .expect("valid macro pattern")
});

/// Whether `re`, which captures a macro path as group 1, matches an invocation
/// in `content` whose last path segment is outside [`EVALUATING_MACROS`].
fn invokes_unlisted(re: &Regex, content: &str) -> bool {
    re.captures_iter(content).any(|caps| {
        let last = caps[1].rsplit("::").next().unwrap_or_default().trim();
        EVALUATING_MACROS.binary_search(&last).is_err()
    })
}

/// Whether Rust `content` defines a macro, invokes one outside
/// [`EVALUATING_MACROS`] where an item can stand, or holds a case-generating
/// test attribute. Such a macro can emit `#[test] fn` items the graph has no
/// node for and the gate never selects.
fn generates_items(content: &str) -> bool {
    MACRO_RULES.is_match(content)
        || CASE_ATTRIBUTE.is_match(content)
        || invokes_unlisted(&MACRO_STATEMENT, content)
}

/// Whether Rust source `content` defines a macro, holds a case-generating test
/// attribute, or invokes a macro outside [`EVALUATING_MACROS`] at item level
/// (column 0). A macro inside a function body cannot emit a test item, so it
/// does not count.
fn source_generates_items(content: &str) -> bool {
    MACRO_RULES.is_match(content)
        || CASE_ATTRIBUTE.is_match(content)
        || invokes_unlisted(&ITEM_MACRO, content)
}

static PATTERNS: LazyLock<BTreeMap<&str, Patterns>> = LazyLock::new(|| {
    languages::all()
        .iter()
        .map(|profile| {
            let compile = |pattern: &str, extra: &str| {
                let widened = match extra {
                    "" => pattern.to_string(),
                    extra => format!("(?:{pattern})|(?:{extra})"),
                };
                Regex::new(&format!("(?m){widened}")).expect("valid language profile")
            };
            let rust = profile.name == "rust";
            (
                profile.name,
                Patterns {
                    declaration: compile(
                        profile.test_declaration,
                        if rust { RUST_DECLARATION } else { "" },
                    ),
                    assertion: compile(profile.assertion, if rust { RUST_ASSERTION } else { "" }),
                },
            )
        })
        .collect()
});

enum Role {
    /// A test file with the graph's functions. `generated` when a macro can emit
    /// tests the graph lacks (Rust only), so the file's own tests prove nothing.
    Test {
        functions: BTreeSet<String>,
        generated: bool,
    },
    Source,
    InlineOrUnknown,
}

fn classify(graph: &ResolvedGraph, root: &Path, file: &str) -> Option<Role> {
    let entry = graph.files.get(file)?;
    let bytes = read_bounded(root, Path::new(file), MAX_EXTRACTED_FILE_BYTES).ok()?;
    let content = std::str::from_utf8(&bytes).ok()?;
    if let Some(profile) = languages::for_path(file) {
        if entry.coverage == FileCoverage::Full
            && PATTERNS[profile.name].declaration.is_match(content)
        {
            let functions: BTreeSet<_> = entry
                .nodes
                .iter()
                .filter(|node| node.kind == SourceNodeKind::Function)
                .map(|node| node.id.clone())
                .collect();
            if !functions.is_empty() {
                let generated = profile.name == "rust" && generates_items(content);
                return Some(Role::Test {
                    functions,
                    generated,
                });
            }
        }
    }
    let language = entry.nodes.first()?.language.as_str();
    let profile = languages::by_name(match language {
        "tsx" | "typescript" => "javascript",
        other => other,
    })?;
    let patterns = &PATTERNS[profile.name];
    if patterns.declaration.is_match(content) || patterns.assertion.is_match(content) {
        return Some(Role::InlineOrUnknown);
    }
    // A source file whose macros may emit tests holds tests the gate never runs.
    if profile.name == "rust" && (source_generates_items(content) || is_build_script(root, file)) {
        return Some(Role::InlineOrUnknown);
    }
    Some(Role::Source)
}

/// Whether `file` is the build script of the package whose manifest is beside
/// it: cargo runs it before the crate builds, so no test calls into it and an
/// edge to it is false.
fn is_build_script(root: &Path, file: &str) -> bool {
    let path = Path::new(file);
    path.file_name().is_some_and(|name| name == "build.rs")
        && root.join(path.with_file_name("Cargo.toml")).is_file()
}

struct Files<'a> {
    graph: &'a ResolvedGraph,
    root: &'a Path,
    roles: BTreeMap<String, Role>,
}

impl Files<'_> {
    fn role(&mut self, file: &str) -> &Role {
        self.roles.entry(file.to_string()).or_insert_with(|| {
            classify(self.graph, self.root, file).unwrap_or(Role::InlineOrUnknown)
        })
    }

    fn witnesses(
        &mut self,
        file: &str,
        result: ImpactResult,
        contracts: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        let mut witnesses = BTreeSet::new();
        for hit in result.hits {
            let path = file_node_id(&hit.path);
            if path == file || contracts.contains(&path) {
                continue;
            }
            match self.role(&path) {
                Role::InlineOrUnknown => return BTreeSet::new(),
                Role::Test { .. } if hit.kind == SourceNodeKind::Function => {
                    witnesses.insert(hit.id);
                }
                _ => {}
            }
        }
        witnesses
    }
}

/// Changed files split by what can vouch for them: test files vouch for their
/// own functions, source files are paired with their node ids for an impact run.
struct Split<'g> {
    vouched: Witnesses,
    paths: Vec<String>,
    groups: Vec<Vec<&'g str>>,
}

fn split_changes<'g>(
    files: &mut Files<'g>,
    changed: &[PathBuf],
    contracts: &BTreeSet<String>,
) -> Split<'g> {
    let graph = files.graph;
    let mut split = Split {
        vouched: Witnesses::new(),
        paths: Vec::new(),
        groups: Vec::new(),
    };
    for file in changed
        .iter()
        .filter(|p| p.to_str().is_some())
        .map(|p| file_node_id(p))
    {
        let Some(entry) = graph.files.get(&file) else {
            continue;
        };
        if contracts.contains(&file) || entry.coverage != FileCoverage::Full {
            continue;
        }
        match files.role(&file) {
            Role::Test {
                functions,
                generated: false,
            } => {
                split.vouched.insert(file, functions.clone());
            }
            Role::Test {
                generated: true, ..
            } => {}
            Role::Source => {
                split.paths.push(file);
                split
                    .groups
                    .push(entry.nodes.iter().map(|node| node.id.as_str()).collect());
            }
            Role::InlineOrUnknown => {}
        }
    }
    split
}

/// The subset of checkout-relative changes a conclusive impact-selected run vouches for.
/// Contract file ids are excluded from both the changed paths and their witnesses.
pub fn vouchable(
    graph: &WorktreeGraph,
    root: &Path,
    changed: &[PathBuf],
    contracts: &BTreeSet<String>,
) -> Witnesses {
    let graph = &graph.graph;
    let mut files = Files {
        graph,
        root,
        roles: BTreeMap::new(),
    };
    let Split {
        mut vouched,
        paths,
        groups,
    } = split_changes(&mut files, changed, contracts);
    let results = bound_options().impact_from_each(graph, &groups);
    for (path, result) in paths.into_iter().zip(results) {
        let ids = files.witnesses(&path, result, contracts);
        if !ids.is_empty() {
            vouched.insert(path, ids);
        }
    }
    vouched
}

#[cfg(test)]
#[path = "vouch_tests.rs"]
mod tests;
