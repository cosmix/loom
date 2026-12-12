//! Stub detection over lexed source.
//!
//! A marker counts in two places only: a comment that is a marker, and a placeholder body
//! whose first byte is code. Words in strings, identifiers and prose comments pass.

use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::verify::lexical::{lex_spans, span_at, Span, SpanKind, Syntax};

/// Longest matched text kept in a gap description, in chars.
const MAX_MARKER_CHARS: usize = 40;

/// The marker word, either first on a comment line after its leader and decoration or
/// followed by `:` or `(`.
static COMMENT_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    compile(r"(?m)^[\s/*#!;%<>=\-]*(?P<leading>TODO|FIXME)\b|\b(?P<tagged>TODO|FIXME)\s*[:(]")
});

/// Placeholder body patterns per syntax id; ids absent here have comment markers only.
static PLACEHOLDERS: LazyLock<HashMap<&'static str, Vec<Regex>>> = LazyLock::new(|| {
    PLACEHOLDER_SOURCES
        .iter()
        .map(|(id, sources)| (*id, sources.iter().map(|source| compile(source)).collect()))
        .collect()
});

const RAISE_NOT_IMPLEMENTED: &[&str] = &[r"\braise\s+NotImplementedError\b"];
const THROW_C_FAMILY: &[&str] = &[r#"(?i)\bthrow\s+[\w:]+\s*\(\s*"not implemented"#];

const PLACEHOLDER_SOURCES: &[(&str, &[&str])] = &[
    (
        "rust",
        &[
            r"\b(?:todo|unimplemented)!\s*[(\[{]",
            r#"(?i)\bpanic!\s*\(\s*"not implemented"#,
        ],
    ),
    ("python", RAISE_NOT_IMPLEMENTED),
    ("ruby", RAISE_NOT_IMPLEMENTED),
    (
        "javascript",
        &[r#"(?i)\bthrow\s+new\s+Error\s*\(\s*["'`]not implemented"#],
    ),
    ("go", &[r#"(?i)\bpanic\s*\(\s*"not implemented"#]),
    (
        "java",
        &[r#"(?i)\bthrow\s+new\s+[\w.]*(?:Exception|Error)\s*\(\s*"not implemented"#],
    ),
    ("kotlin", &[r"\bTODO\s*\(", r"\bNotImplementedError\s*\("]),
    (
        "scala",
        &[r"\?\?\?", r"\bthrow\s+new\s+NotImplementedError\b"],
    ),
    (
        "csharp",
        &[r"\bthrow\s+new\s+(?:System\.)?NotImplementedException\b"],
    ),
    (
        "php",
        &[r#"(?i)\bthrow\s+new\s+\\?\w+\s*\(\s*["']not implemented"#],
    ),
    (
        "swift",
        &[r#"(?i)\bfatalError\s*\(\s*"(?:not implemented|unimplemented)"#],
    ),
    ("dart", &[r"\bthrow\s+UnimplementedError\b"]),
    (
        "elixir",
        &[r#"(?i)\braise\s*\(?\s*(?:[\w.]+\s*,\s*)?"not implemented"#],
    ),
    ("c", THROW_C_FAMILY),
    ("cpp", THROW_C_FAMILY),
];

/// The earliest stub marker of a file.
pub(super) struct StubMarker {
    /// Matched text, trimmed and cut to a short length.
    pub text: String,
    /// 1-based line of the match.
    pub line: usize,
}

/// The first stub marker in `content`, read under the syntax of `path`. A file type with no
/// scanner has none.
pub(super) fn find_stub_marker(path: &Path, content: &str) -> Option<StubMarker> {
    let syntax = Syntax::for_path(path)?;
    let spans = lex_spans(content, syntax);
    let (offset, text) = comment_marker(content, &spans)
        .into_iter()
        .chain(placeholder_body(content, &spans, syntax.id()))
        .min_by_key(|(offset, _)| *offset)?;

    Some(StubMarker {
        text: text.trim().chars().take(MAX_MARKER_CHARS).collect(),
        line: 1 + content[..offset].matches('\n').count(),
    })
}

/// Offset and word of the first marker inside a comment span.
fn comment_marker<'a>(content: &'a str, spans: &[Span]) -> Option<(usize, &'a str)> {
    spans
        .iter()
        .filter(|span| span.kind != SpanKind::Literal)
        .find_map(|span| {
            let captures = COMMENT_MARKER.captures(&content[span.start..span.end])?;
            let word = captures
                .name("leading")
                .or_else(|| captures.name("tagged"))?;
            let offset = span.start + word.start();
            Some((offset, &content[offset..span.start + word.end()]))
        })
}

/// Offset and text of the first placeholder body whose first byte is code.
fn placeholder_body<'a>(content: &'a str, spans: &[Span], id: &str) -> Option<(usize, &'a str)> {
    PLACEHOLDERS
        .get(id)?
        .iter()
        .filter_map(|pattern| {
            pattern
                .find_iter(content)
                .find(|found| span_at(spans, found.start()).is_none())
        })
        .map(|found| (found.start(), found.as_str()))
        .min_by_key(|(offset, _)| *offset)
}

fn compile(source: &str) -> Regex {
    Regex::new(source).expect("stub marker patterns are constant and valid")
}

#[cfg(test)]
mod tests;
