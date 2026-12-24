//! Plan-time check of `reachable` entries (plan version 2): an entry whose
//! `from` leads nowhere the stage may write cannot pass, and would otherwise be
//! found only when the finished stage is verified.
//!
//! The graph holds only today's source and `symbol` usually does not exist yet,
//! so a missing path alone says nothing. A warning also needs every file that
//! may change before the check runs (the `files` of the stage and of its
//! transitive dependencies) to be out of reach of `from`: no reached node lies
//! in one, and no open edge out of a reached node could bind into one.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use crate::context::extract::{extractor_for, registry, BoxedExtractor, Lookup};
use crate::context::graph_store::ResolvedGraph;
use crate::context::resolve::node_names;
use crate::context::source_graph::{
    SourceEdge, SourceNode, SourceNodeKind, AMBIGUOUS_CANDIDATE_CONFIDENCE,
};
use crate::context::worktree_graph::{build_for_worktree, WorktreeGraph};
use crate::plan::regenerated::from_root;
use crate::plan::schema::{
    is_wild, matches_declared_files, normalize_path, transitive_dependencies, LoomMetadata,
    ReachableCheck, StageDefinition,
};

use super::reachable::{exact_matches, REACHABLE_KINDS};

/// The name a program starts at, in every language that has one.
const ENTRY_POINT: &str = "main";

/// Directories whose new files are programs of their own.
const PROGRAM_DIRECTORIES: [&str; 3] = ["bin", "cmd", "examples"];

/// What the check found in one plan.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct OriginFindings {
    /// One per entry that cannot pass.
    pub(crate) warnings: Vec<String>,
    /// Why the check was skipped or is less certain.
    pub(crate) notes: Vec<String>,
}

/// One entry of a stage whose writes, and its dependencies' writes, are bounded.
struct Entry<'a> {
    stage: &'a StageDefinition,
    index: usize,
    check: &'a ReachableCheck,
    writes: WriteSet,
}

/// Every `files` entry that bounds what may change before an entry is verified,
/// each as written and joined to its stage's `working_dir`.
#[derive(Clone)]
struct WriteSet {
    /// The forms of one declared entry, grouped.
    declared: Vec<Vec<String>>,
    patterns: Vec<String>,
}

impl WriteSet {
    /// `None` when a stage lists no `files`, or an entry names no path below
    /// the root (`.`): such a stage may write anything.
    fn of<'a>(stages: impl Iterator<Item = &'a StageDefinition>) -> Option<WriteSet> {
        let mut declared = Vec::new();
        for stage in stages {
            if stage.files.is_empty() {
                return None;
            }
            for entry in &stage.files {
                let joined = from_root(&stage.working_dir, entry);
                let forms: Vec<String> = [entry.as_str(), joined.as_str()]
                    .into_iter()
                    .filter_map(normalize_path)
                    .collect();
                if forms.is_empty() {
                    return None;
                }
                declared.push(forms);
            }
        }
        let patterns = declared.iter().flatten().cloned().collect();
        Some(WriteSet { declared, patterns })
    }

    /// Whether `path` is declared, matches a glob, or sits under a declared directory.
    fn covers(&self, path: &Path) -> bool {
        let path = path.to_string_lossy();
        let under = |directory: &String| {
            path.strip_prefix(directory.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        };
        matches_declared_files(&path, &self.patterns) || self.patterns.iter().any(under)
    }

    /// Whether a new file may bring its own definition of `from`: a literal
    /// entry that does not exist yet and shares its file name with one of
    /// `starts`, or, for a program's `main`, one that may be another program.
    fn may_add_origin(&self, root: &Path, from: &str, starts: &[&SourceNode]) -> bool {
        let entry_point = last_segment(from) == ENTRY_POINT;
        self.declared.iter().any(|forms| {
            let exists = forms.iter().any(|form| root.join(form).exists());
            forms.iter().map(Path::new).any(|form| {
                let is_wild = is_wild(&form.to_string_lossy());
                let program_directory = entry_point
                    && (is_wild || form.extension().is_none())
                    && form.components().any(|part| {
                        let name = part.as_os_str();
                        PROGRAM_DIRECTORIES.iter().any(|known| name == *known)
                    });
                let new_file = !is_wild
                    && !exists
                    && starts.iter().any(|node| {
                        node.path.file_name() == form.file_name()
                            || (entry_point && node.path.extension() == form.extension())
                    });
                program_directory || new_file
            })
        })
    }
}

/// Check every `reachable` entry of a version 2 plan against the graph of
/// `repo_root`, which is built once and only when some entry can be judged.
pub(crate) fn origin_findings(repo_root: &Path, metadata: &LoomMetadata) -> OriginFindings {
    let mut findings = OriginFindings::default();
    let entries = bounded_entries(metadata);
    if entries.is_empty() {
        return findings;
    }
    match build_for_worktree(repo_root) {
        Ok(graph) => judge(&entries, &graph, repo_root, &mut findings),
        Err(error) => findings.notes.push(format!(
            "reachable origins not checked: the source graph could not be built: {error:#}"
        )),
    }
    findings
}

fn bounded_entries(metadata: &LoomMetadata) -> Vec<Entry<'_>> {
    if metadata.loom.version != 2 {
        return Vec::new();
    }
    let stages = &metadata.loom.stages;
    let index_by_id: HashMap<&str, usize> = stages
        .iter()
        .enumerate()
        .map(|(index, stage)| (stage.id.as_str(), index))
        .collect();
    let mut entries = Vec::new();
    for (position, stage) in stages.iter().enumerate() {
        if stage.reachable.is_empty() {
            continue;
        }
        let dependencies = transitive_dependencies(position, stages, &index_by_id);
        let bounded = dependencies.iter().map(|&index| &stages[index]);
        let Some(writes) = WriteSet::of(std::iter::once(stage).chain(bounded)) else {
            continue;
        };
        let checks = stage.reachable.iter().enumerate();
        entries.extend(
            checks
                .filter(|(_, check)| !check.from.trim().is_empty())
                .map(|(index, check)| Entry {
                    stage,
                    index,
                    check,
                    writes: writes.clone(),
                }),
        );
    }
    entries
}

fn judge(entries: &[Entry], graph: &WorktreeGraph, root: &Path, findings: &mut OriginFindings) {
    if let Some(reason) = &graph.degraded {
        findings.notes.push(format!(
            "reachable origins checked against a degraded source graph: {reason}"
        ));
    }
    let extractors = registry();
    findings.warnings.extend(
        entries
            .iter()
            .filter(|entry| cannot_pass(entry, &graph.graph, root, &extractors))
            .map(warning),
    );
}

fn cannot_pass(
    entry: &Entry,
    graph: &ResolvedGraph,
    root: &Path,
    extractors: &[BoxedExtractor],
) -> bool {
    let parsed =
        |node: &&SourceNode| matches!(extractor_for(extractors, &node.path), Lookup::Extractor(_));
    let starts = exact_matches(graph, &entry.check.from);
    let symbols = exact_matches(graph, &entry.check.symbol);
    // The completion check skips an end no extractor parses, and finds no
    // gap in it; a `from` that does not exist may still be written.
    if !starts.iter().any(parsed) || (!symbols.is_empty() && !symbols.iter().any(parsed)) {
        return false;
    }
    if entry
        .writes
        .may_add_origin(root, &entry.check.from, &starts)
    {
        return false;
    }
    let min_confidence = entry.check.min_confidence.unwrap_or(0.0);
    let outgoing = outgoing_edges(graph);
    let reached = walk(graph, &outgoing, &starts, min_confidence);
    !symbols
        .iter()
        .any(|symbol| reached.contains(symbol.id.as_str()))
        && !reached
            .iter()
            .filter_map(|id| graph.node(id))
            .any(|node| entry.writes.covers(&node.path))
        && !could_bind(graph, &outgoing, &reached, entry)
        && !could_dispatch(graph, root, &outgoing, &reached, min_confidence)
}

type Outgoing<'a> = HashMap<&'a str, Vec<&'a SourceEdge>>;

fn outgoing_edges(graph: &ResolvedGraph) -> Outgoing<'_> {
    let mut outgoing: Outgoing = HashMap::new();
    for edge in graph.edges() {
        if REACHABLE_KINDS.contains(&edge.kind) {
            outgoing.entry(edge.from.as_str()).or_default().push(edge);
        }
    }
    outgoing
}

/// Ids reached forwards from `starts`, the starts included. A candidate is
/// trusted [`AMBIGUOUS_CANDIDATE_CONFIDENCE`], as the completion walk does.
fn walk<'a>(
    graph: &'a ResolvedGraph,
    outgoing: &Outgoing<'a>,
    starts: &[&'a SourceNode],
    min_confidence: f32,
) -> BTreeSet<&'a str> {
    let mut reached: BTreeSet<&str> = starts.iter().map(|node| node.id.as_str()).collect();
    let mut frontier: Vec<&str> = reached.iter().copied().collect();
    while let Some(id) = frontier.pop() {
        for &edge in outgoing.get(id).into_iter().flatten() {
            let bound =
                (!edge.is_unresolved() && edge.confidence >= min_confidence).then_some(&edge.to);
            let candidates = edge
                .candidates
                .iter()
                .filter(|_| AMBIGUOUS_CANDIDATE_CONFIDENCE >= min_confidence);
            for target in bound.into_iter().chain(candidates) {
                if graph.node(target).is_some() && reached.insert(target.as_str()) {
                    frontier.push(target.as_str());
                }
            }
        }
    }
    reached
}

/// Whether an unresolved or ambiguous edge out of a reached node names the
/// symbol, or a definition in a file of the write set: it may bind once the
/// stage has done its work.
fn could_bind(
    graph: &ResolvedGraph,
    outgoing: &Outgoing<'_>,
    reached: &BTreeSet<&str>,
    entry: &Entry,
) -> bool {
    let symbol = entry.check.symbol.as_str();
    let mut wanted: HashSet<String> = HashSet::from([last_segment(symbol).to_string()]);
    // A file is named with or without its extension, and imported without it.
    if let Some(stem) = Path::new(symbol).file_stem() {
        wanted.insert(last_segment(&stem.to_string_lossy()).to_string());
    }
    wanted.extend(
        graph
            .nodes()
            .filter(|node| entry.writes.covers(&node.path))
            .flat_map(node_names),
    );
    reached
        .iter()
        .flat_map(|id| outgoing.get(id).into_iter().flatten())
        .filter(|edge| edge.is_unresolved() || !edge.candidates.is_empty())
        .any(|edge| wanted.contains(last_segment(&edge.symbol)))
}

/// Whether an open method call out of a reached node names a method a trait or
/// interface declares: a new implementor becomes a candidate of that call, which
/// the completion walk follows.
fn could_dispatch(
    graph: &ResolvedGraph,
    root: &Path,
    outgoing: &Outgoing<'_>,
    reached: &BTreeSet<&str>,
    min_confidence: f32,
) -> bool {
    if AMBIGUOUS_CANDIDATE_CONFIDENCE < min_confidence {
        return false;
    }
    let methods: BTreeSet<&str> = reached
        .iter()
        .flat_map(|id| outgoing.get(id).into_iter().flatten())
        .filter(|edge| edge.receiver.is_some())
        .filter(|edge| edge.is_unresolved() || !edge.candidates.is_empty())
        .map(|edge| last_segment(&edge.symbol))
        .collect();
    !methods.is_empty()
        && graph
            .nodes()
            .filter(|node| node.kind == SourceNodeKind::Interface)
            .any(|node| {
                // A method without a body is no node, so the declaration's own
                // text is what names it.
                let source = std::fs::read(root.join(&node.path)).unwrap_or_default();
                let body = source
                    .get(node.span.start_byte..node.span.end_byte)
                    .map(String::from_utf8_lossy)
                    .unwrap_or_default();
                methods.iter().any(|method| declares(&body, method))
            })
}

/// Whether `text` writes `name` as a whole word followed by `(` or `<`.
fn declares(text: &str, name: &str) -> bool {
    let identifier = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let after = text[at + name.len()..].trim_start();
        !text[..at].ends_with(identifier) && after.starts_with(['(', '<'])
    })
}

/// The last name of a qualified reference, whichever separator its language uses.
fn last_segment(name: &str) -> &str {
    name.rsplit([':', '.', '/', '\\', '#'])
        .find(|segment| !segment.is_empty())
        .unwrap_or(name)
}

fn warning(entry: &Entry) -> String {
    let (symbol, from) = (&entry.check.symbol, &entry.check.from);
    format!(
        "Stage '{}': [reachable {}] {symbol} cannot become reachable from {from}: no edge leads \
         out of {from} toward the files the stage may write. Find an origin that works with \
         `loom map --impact <a sibling already wired the same way>`, or list the file of a new \
         origin by its literal path in `files`.",
        entry.stage.id, entry.index
    )
}

#[cfg(test)]
#[path = "reachable_origins_tests.rs"]
mod tests;
