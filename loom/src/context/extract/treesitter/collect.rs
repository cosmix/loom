//! Turn one query pass over a tree into owned, tree-independent data.

use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, Query, QueryCursor, QueryMatch};

#[path = "collect_text.rs"]
mod text;

use super::receiver_context::{receiver_context, ReceiverContext};
use super::{default_import_binding, QueryHarness};
use crate::context::source_graph::{body_hash, ImportBinding, SourceNodeKind, Span};
use text::{import_text, normalize_call, qualifier_segments, receiver_text};

/// A definition captured by the query, before scoping.
struct RawDefinition<'tree> {
    node: Node<'tree>,
    kind: SourceNodeKind,
}

/// Everything one query pass found, in source order.
#[derive(Default)]
pub(super) struct Collected {
    pub(super) definitions: Vec<Definition>,
    pub(super) imports: Vec<Reference>,
    /// Names the file's import statements bind.
    pub(super) bindings: Vec<ImportBinding>,
    pub(super) calls: Vec<Reference>,
    /// `@reference.name` uses, which become `References` edges.
    pub(super) references: Vec<Reference>,
    /// `@definition.*` matches that could not become nodes.
    pub(super) skipped: usize,
}

/// A definition with its byte range resolved, independent of the tree.
pub(super) struct Definition {
    pub(super) name: String,
    /// Segments of a `@definition.qualifier` written on the definition itself
    /// (`W` in C++ `void W::run()`); empty for most definitions.
    pub(super) qualifier: Vec<String>,
    pub(super) kind: SourceNodeKind,
    pub(super) span: Span,
    pub(super) body_hash: String,
    pub(super) signature: String,
}

/// An import path, a callee, or a referenced name, at the site it was written.
pub(super) struct Reference {
    pub(super) symbol: String,
    pub(super) site: Span,
    /// Receiver text of a member call (`self`, `obj`); `None` otherwise.
    pub(super) receiver: Option<String>,
    pub(super) receiver_context: ReceiverContext,
}

/// One match's captures, gathered before any is interpreted: the captures
/// that belong together (a callee and its receiver, an import path and its
/// statement, a definition and its name) arrive in no guaranteed order.
#[derive(Default)]
struct MatchCaptures<'tree> {
    definition: Option<RawDefinition<'tree>>,
    name: Option<String>,
    qualifier: Vec<String>,
    import_statement: Option<String>,
    import_paths: Vec<(String, Span)>,
    /// `@call.name` nodes, kept as nodes until the whole match is read: the
    /// receiver can be captured after the name, and
    /// [`QueryHarness::call_symbol`] needs both.
    call_names: Vec<Node<'tree>>,
    receiver: Option<Node<'tree>>,
    reference_names: Vec<(String, Span)>,
    /// `@definition.*` captures whose suffix names no node kind.
    skipped: usize,
}

impl<'tree> MatchCaptures<'tree> {
    /// Record a `@definition.<suffix>` capture; any other name is ignored.
    fn definition_capture(&mut self, harness: &dyn QueryHarness, name: &str, node: Node<'tree>) {
        let Some(suffix) = name.strip_prefix("definition.") else {
            return;
        };
        match harness.kind_for_capture(suffix) {
            Some(kind) => self.definition = Some(RawDefinition { node, kind }),
            None => self.skipped += 1,
        }
    }
}

/// Walk every query match once, materializing owned data so the tree can be
/// dropped before the graph is assembled.
pub(super) fn collect(
    harness: &dyn QueryHarness,
    query: &Query,
    root: Node<'_>,
    bytes: &[u8],
) -> Collected {
    let capture_names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, root, bytes);

    let mut walk = Collected::default();
    while let Some(matched) = matches.next() {
        let found = gather(harness, capture_names, matched, bytes);
        record(harness, found, bytes, &mut walk);
    }
    walk.sort();
    walk
}

impl Collected {
    /// Canonical order: definitions by span, sites by `(start_byte, symbol)`,
    /// bindings by site and content, with exact duplicate bindings dropped.
    fn sort(&mut self) {
        self.definitions
            .sort_by_key(|definition| (definition.span.start_byte, definition.span.end_byte));
        for references in [&mut self.imports, &mut self.calls, &mut self.references] {
            references.sort_by(|a, b| {
                (a.site.start_byte, &a.symbol).cmp(&(b.site.start_byte, &b.symbol))
            });
        }
        self.bindings.sort_by(|a, b| {
            (a.site.start_byte, &a.path, &a.name, &a.alias, a.glob).cmp(&(
                b.site.start_byte,
                &b.path,
                &b.name,
                &b.alias,
                b.glob,
            ))
        });
        self.bindings.dedup();
    }
}

/// Read one match's captures into owned text and spans.
fn gather<'tree>(
    harness: &dyn QueryHarness,
    capture_names: &[&str],
    matched: &QueryMatch<'_, 'tree>,
    bytes: &[u8],
) -> MatchCaptures<'tree> {
    let mut found = MatchCaptures::default();
    for capture in matched.captures() {
        let capture_name = capture_names
            .get(capture.index as usize)
            .copied()
            .unwrap_or("");
        let node = capture.node;
        match capture_name {
            "name" => found.name = Some(node_text(node, bytes)),
            "definition.qualifier" => found
                .qualifier
                .extend(qualifier_segments(&node_text(node, bytes))),
            "import.statement" => found.import_statement = Some(import_text(harness, node, bytes)),
            "import.path" => found.import_paths.push((
                normalize_import(&import_text(harness, node, bytes)),
                span_of(node),
            )),
            "call.name" => found.call_names.push(node),
            "call.receiver" => found.receiver = Some(node),
            "reference.name" => found
                .reference_names
                .push((normalize_call(&node_text(node, bytes)), span_of(node))),
            other => found.definition_capture(harness, other, node),
        }
    }
    found
}

/// Turn one match's captures into collected definitions, imports, bindings,
/// calls and references. A receiver without a `@call.name` in its match is
/// dropped with the match.
fn record(
    harness: &dyn QueryHarness,
    found: MatchCaptures<'_>,
    bytes: &[u8],
    walk: &mut Collected,
) {
    walk.skipped += found.skipped;
    if let Some(raw) = found.definition {
        match found.name {
            Some(name) => walk.definitions.push(materialize(
                raw,
                harness.definition_name(&name),
                found.qualifier,
                bytes,
            )),
            // An unnamed definition cannot get a stable id, so it is a
            // coverage gap, not a node.
            None => walk.skipped += 1,
        }
    }

    record_imports(
        harness,
        found.import_paths,
        found.import_statement.as_deref(),
        walk,
    );

    let receiver = found.receiver;
    walk.calls.extend(
        found
            .call_names
            .into_iter()
            .filter_map(|name| call_reference(harness, name, receiver, bytes)),
    );
    walk.references
        .extend(found.reference_names.into_iter().map(unqualified_reference));
}

/// The call one `@call.name` capture stands for, or `None` when the harness
/// drops it.
fn call_reference(
    harness: &dyn QueryHarness,
    name: Node<'_>,
    receiver: Option<Node<'_>>,
    bytes: &[u8],
) -> Option<Reference> {
    let written = harness.call_symbol(name, receiver, bytes)?;
    let mut symbol = normalize_call(&written);
    // A Rust `::name::item` names the crate `name` whatever the file brings in
    // under that name, so the leading separator stays.
    if harness.node_language().as_str() == "rust" && written.starts_with("::") {
        symbol.insert_str(0, "::");
    }
    Some(Reference {
        symbol,
        site: span_of(name),
        receiver: receiver.map(|node| receiver_text(node, bytes)),
        receiver_context: receiver_context(harness, name),
    })
}

fn unqualified_reference((symbol, site): (String, Span)) -> Reference {
    Reference {
        symbol,
        site,
        receiver: None,
        receiver_context: ReceiverContext::default(),
    }
}

/// Record each import path of a match as an `Imports` reference plus its
/// bindings: the statement's own when the match captured one, else the whole
/// module.
fn record_imports(
    harness: &dyn QueryHarness,
    import_paths: Vec<(String, Span)>,
    import_statement: Option<&str>,
    walk: &mut Collected,
) {
    for (path, site) in import_paths {
        let path = match import_statement {
            Some(statement) => {
                let spec = harness.import_spec(statement, &path);
                walk.bindings
                    .extend(harness.import_bindings(statement, &spec, site));
                spec
            }
            None => {
                walk.bindings.push(default_import_binding(&path, site));
                path
            }
        };
        walk.imports.push(Reference {
            symbol: path,
            site,
            receiver: None,
            receiver_context: ReceiverContext::default(),
        });
    }
}

/// Copy a captured definition out of the tree.
fn materialize(
    raw: RawDefinition<'_>,
    name: String,
    qualifier: Vec<String>,
    bytes: &[u8],
) -> Definition {
    let range = raw.node.byte_range();
    let body = &bytes[range.start..range.end];
    Definition {
        name,
        qualifier,
        kind: raw.kind,
        span: span_of(raw.node),
        signature: first_line(body),
        body_hash: body_hash(body),
    }
}

/// Id of the innermost definition whose span contains `offset`.
pub(super) fn enclosing(scopes: &[(Span, String)], offset: usize) -> Option<String> {
    scopes
        .iter()
        .filter(|(span, _)| span.start_byte <= offset && offset < span.end_byte)
        .min_by_key(|(span, _)| span.end_byte - span.start_byte)
        .map(|(_, id)| id.clone())
}

/// Byte and line span of a tree node.
fn span_of(node: Node<'_>) -> Span {
    let range = node.byte_range();
    Span {
        start_byte: range.start,
        end_byte: range.end,
        line_start: node.start_position().row + 1,
        line_end: node.end_position().row + 1,
    }
}

/// Text of a node, lossy so invalid UTF-8 never aborts an extraction.
pub(super) fn node_text(node: Node<'_>, bytes: &[u8]) -> String {
    let range = node.byte_range();
    String::from_utf8_lossy(&bytes[range.start..range.end]).into_owned()
}

/// Strip the quotes a grammar keeps around a string-literal import path.
fn normalize_import(text: &str) -> String {
    text.trim_matches(|c| c == '"' || c == '\'' || c == '`')
        .to_string()
}

/// First line of a definition, trimmed — a stable, language-agnostic signature.
fn first_line(body: &[u8]) -> String {
    let end = body
        .iter()
        .position(|&byte| byte == b'\n')
        .unwrap_or(body.len());
    let text = String::from_utf8_lossy(&body[..end]);
    text.lines().next().unwrap_or("").trim().to_string()
}

/// Span and description of the first error or missing node in the tree.
pub(super) fn first_error(root: Node<'_>, bytes: &[u8]) -> (Span, String) {
    let mut cursor = root.walk();
    let mut stack = vec![root];
    let mut best: Option<Node> = None;

    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            let replace = best
                .map(|current| node.byte_range().start < current.byte_range().start)
                .unwrap_or(true);
            if replace {
                best = Some(node);
            }
        }
        // Only descend where an error can actually be.
        if node.has_error() {
            stack.extend(node.children(&mut cursor));
        }
    }

    match best {
        Some(node) => {
            let span = span_of(node);
            let detail = format!(
                "syntax error at line {}: {}",
                span.line_start,
                first_line(node_text(node, bytes).as_bytes())
            );
            (span, detail)
        }
        None => (
            Span::default(),
            "the grammar reported an error with no locatable error node".to_string(),
        ),
    }
}
