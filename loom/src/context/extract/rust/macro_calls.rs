//! Calls written inside a macro invocation's arguments.
//!
//! The grammar parses a macro's arguments as a `token_tree` of raw tokens, so
//! `assert_eq!(compute(2), 4)` holds no `call_expression`. The query matches
//! every identifier followed by a parenthesised `token_tree`, which also
//! matches `matches ! (..)`, `a && (b)` and an attribute's `not(test)`. This
//! module decides, from the neighbouring tokens and the macros around the
//! name, which of those matches is a call that runs.

use tree_sitter::Node;

/// Macros whose arguments are evaluated as written, sorted for the binary
/// search. Any other macro on the path from a name to the root yields no call:
/// `stringify!`, `quote!`, `concat!`, `cfg!` and a project's own macro take
/// tokens without calling them, and `assert!(!stringify!(compute()).is_empty())`
/// passes without ever running `compute`. A false call edge lets the
/// impact-selected tests gate vouch for a file through a test that never runs
/// its code. Extend this list only with std macros that evaluate every argument.
pub(crate) const EVALUATING_MACROS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_matches",
    "assert_ne",
    "dbg",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "eprint",
    "eprintln",
    "format",
    "matches",
    "panic",
    "print",
    "println",
    "todo",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

/// The symbol of a `@call.name` capture, or `None` when the capture is not a
/// call. A name outside a `token_tree` is an ordinary call and keeps its text.
pub(super) fn call_symbol(
    name: Node<'_>,
    receiver: Option<Node<'_>>,
    bytes: &[u8],
) -> Option<String> {
    if name
        .parent()
        .is_none_or(|parent| parent.kind() != "token_tree")
    {
        return Some(text(name, name, bytes));
    }
    if !arguments_are_evaluated(name, bytes) || !is_applied(name, bytes) {
        return None;
    }
    let previous = name.prev_sibling();
    if previous.is_some_and(|node| node.kind() == "fn") {
        return None;
    }
    match receiver {
        Some(receiver) => receiver_call(name, receiver, previous, bytes),
        None => match previous.map(|node| node.kind()) {
            Some(".") => None,
            Some("::") => qualified_call(name, bytes),
            _ => Some(text(name, name, bytes)),
        },
    }
}

/// Whether every macro between `name` and the root evaluates its arguments,
/// and the outermost `token_tree` belongs to a macro invocation rather than an
/// attribute or a `macro_rules!` body.
fn arguments_are_evaluated(name: Node<'_>, bytes: &[u8]) -> bool {
    let mut tree = name.parent();
    while let Some(current) = tree {
        let parent = current.parent();
        let macro_name = match parent {
            Some(invocation) if invocation.kind() == "macro_invocation" => {
                invocation.child_by_field_name("macro")
            }
            _ => nested_macro_name(current),
        };
        if macro_name.is_some_and(|node| !evaluates(node, bytes)) {
            return false;
        }
        match parent {
            Some(node) if node.kind() == "macro_invocation" => return true,
            Some(node) if node.kind() == "token_tree" => tree = Some(node),
            _ => return false,
        }
    }
    false
}

/// The name of the macro a nested `token_tree` is the arguments of: the
/// identifier two siblings back when the tree follows a `!`.
fn nested_macro_name(tree: Node<'_>) -> Option<Node<'_>> {
    let bang = tree.prev_sibling().filter(|node| node.kind() == "!")?;
    bang.prev_sibling()
        .filter(|node| node.kind() == "identifier")
}

/// Whether the macro named by `node` (a path or a bare name) is on the list,
/// by last path segment.
fn evaluates(node: Node<'_>, bytes: &[u8]) -> bool {
    let written = text(node, node, bytes);
    let last = written.rsplit("::").next().unwrap_or_default().trim();
    EVALUATING_MACROS.binary_search(&last).is_ok()
}

/// Whether the name is followed directly by a parenthesised `token_tree`.
fn is_applied(name: Node<'_>, bytes: &[u8]) -> bool {
    name.next_sibling().is_some_and(|next| {
        next.kind() == "token_tree" && bytes.get(next.start_byte()) == Some(&b'(')
    })
}

/// The call of a name with a receiver: `receiver.name(..)`, or `Self::name(..)`,
/// the form the grammar's own `call_expression` gives a receiver.
fn receiver_call(
    name: Node<'_>,
    receiver: Node<'_>,
    previous: Option<Node<'_>>,
    bytes: &[u8],
) -> Option<String> {
    let previous = previous?;
    match previous.kind() {
        "." if previous
            .prev_sibling()
            .is_some_and(|node| node.id() == receiver.id()) =>
        {
            Some(text(name, name, bytes))
        }
        "::" if is_self_path(receiver, bytes) => Some(text(name, name, bytes)),
        _ => None,
    }
}

/// Whether `receiver` is the whole qualifier `Self` of `Self::name`.
fn is_self_path(receiver: Node<'_>, bytes: &[u8]) -> bool {
    text(receiver, receiver, bytes) == "Self"
        && receiver
            .prev_sibling()
            .is_none_or(|node| node.kind() != "::")
}

/// The whole path of `path::to::name(..)`, read back from the name over
/// `segment ::` pairs, or `None` when the path starts with anything but plain
/// segments (`<T as Trait>::f`, a turbofish) or is `Self::name`, which carries
/// a receiver instead.
fn qualified_call(name: Node<'_>, bytes: &[u8]) -> Option<String> {
    let mut first = name;
    while first.prev_sibling().is_some_and(|node| node.kind() == "::") {
        let segment = first.prev_sibling()?.prev_sibling()?;
        if !matches!(segment.kind(), "identifier" | "self" | "super" | "crate") {
            return None;
        }
        first = segment;
    }
    let path: String = text(first, name, bytes).split_whitespace().collect();
    let is_self_member = path.starts_with("Self::") && path.matches("::").count() == 1;
    (!is_self_member).then_some(path)
}

/// Source text from the start of `from` to the end of `to`.
fn text(from: Node<'_>, to: Node<'_>, bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[from.start_byte()..to.end_byte()]).into_owned()
}
