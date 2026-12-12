//! Extract assertion statements from test-file text.
//!
//! The shared lexer (`verify::lexical`) says which bytes are comment or literal. A
//! regex match that starts in either is no assertion, so commenting an assertion out
//! removes its statement. Inside a statement a comment is left out of the text and
//! key, a literal is kept verbatim, and neither changes the bracket depth or the end.

use regex::Regex;

use crate::verify::lexical::{lex_spans, span_at, Span, SpanKind, Syntax};

/// One assertion statement of a test file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Statement {
    /// Comment-free code, with multiline whitespace outside strings collapsed.
    pub text: String,
    /// Comparison key for the comment-free code.
    pub key: String,
    /// Byte offset where the statement starts.
    pub start: usize,
    /// Byte offset one past the code covered by the statement.
    pub end: usize,
}

/// Comment and literal spans of `text` under the rules of the test profile `profile`.
pub(super) fn spans_of(text: &str, profile: &str) -> Vec<Span> {
    Syntax::for_id(profile)
        .map(|syntax| lex_spans(text, syntax))
        .unwrap_or_default()
}

struct Scanner<'a> {
    content: &'a str,
    /// Spans of `content` that end after `pos`, ascending.
    spans: &'a [Span],
    pos: usize,
    depth: usize,
    /// The statement so far, without its comments.
    code: String,
}

impl<'a> Scanner<'a> {
    fn new(content: &'a str, spans: &'a [Span], start: usize) -> Self {
        Self {
            content,
            spans: &spans[spans.partition_point(|span| span.end <= start)..],
            pos: start,
            depth: 0,
            code: String::new(),
        }
    }

    fn scan(mut self) -> (usize, String) {
        while self.pos < self.content.len() {
            match self.spans.split_first() {
                Some((span, rest)) if span.end <= self.pos => self.spans = rest,
                Some((span, _)) if span.start <= self.pos => self.take_span(*span),
                _ => {
                    if !self.code_char() {
                        break;
                    }
                }
            }
        }
        (self.pos, self.code)
    }

    /// Steps over a comment or literal. Its bytes never reach the depth, `;` or
    /// line-break rules of `code_char`.
    fn take_span(&mut self, span: Span) {
        match span.kind {
            SpanKind::LineComment => {}
            SpanKind::BlockComment => self.code.push(' '),
            SpanKind::Literal => self.code.push_str(&self.content[self.pos..span.end]),
        }
        self.pos = span.end;
    }

    fn code_char(&mut self) -> bool {
        let ch = self.content[self.pos..].chars().next().unwrap_or('\0');
        match ch {
            '(' | '[' | '{' => self.depth += 1,
            ')' | ']' | '}' if self.depth == 0 => return false,
            ')' | ']' | '}' => self.depth -= 1,
            ';' if self.depth == 0 => {
                self.code.push(ch);
                self.pos += 1;
                return false;
            }
            '\n' if self.depth == 0 => {
                if !self.drop_continuation() {
                    return false;
                }
            }
            '\n' => {
                self.drop_continuation();
            }
            _ => {}
        }
        self.code.push(ch);
        self.pos += ch.len_utf8();
        true
    }

    fn drop_continuation(&mut self) -> bool {
        if let Some((index, '\\')) = self
            .code
            .char_indices()
            .rev()
            .find(|(_, ch)| !ch.is_whitespace())
        {
            self.code.remove(index);
            true
        } else {
            false
        }
    }
}

// Collapse only whitespace outside literals, leaving literal contents verbatim.
fn display_text(code: &str, profile: &str) -> String {
    let mut out = String::new();
    let mut whitespace = String::new();
    let mut pos = 0;
    let spans = spans_of(code, profile);
    for literal in spans.iter().filter(|span| span.kind == SpanKind::Literal) {
        collapse(&code[pos..literal.start], &mut out, &mut whitespace);
        flush_whitespace(&mut out, &mut whitespace);
        out.push_str(&code[literal.start..literal.end]);
        pos = literal.end;
    }
    collapse(&code[pos..], &mut out, &mut whitespace);
    flush_whitespace(&mut out, &mut whitespace);
    out.trim().to_owned()
}

fn collapse(code: &str, out: &mut String, whitespace: &mut String) {
    for ch in code.chars() {
        if ch.is_whitespace() {
            whitespace.push(ch);
        } else {
            flush_whitespace(out, whitespace);
            out.push(ch);
        }
    }
}

fn flush_whitespace(out: &mut String, whitespace: &mut String) {
    if whitespace.contains('\n') {
        out.push(' ');
    } else {
        out.push_str(whitespace);
    }
    whitespace.clear();
}

/// Start of the statement around an infix match for kotlin and scala: the
/// first code of the match's line, moved past the end of an earlier statement
/// on that line (`;`) and past any closer of a bracket an earlier line opened
/// (`} shouldBe x` after a multi-line `f { ... }`). Never before `floor`.
fn statement_start(
    content: &str,
    spans: &[Span],
    found: usize,
    floor: usize,
    profile: &str,
) -> usize {
    if !matches!(profile, "kotlin" | "scala") {
        return found;
    }
    let line_start = content[..found].rfind('\n').map_or(0, |pos| pos + 1);
    first_code(content, spans, line_start, found)
        .max(floor)
        .max(prefix_boundary(content, spans, line_start, found))
}

/// The first offset of `line_start..found` that is not blank, not in a comment
/// and not in the tail of a literal from an earlier line; `found` when there is
/// none. A literal that opens there is the subject of the statement.
fn first_code(content: &str, spans: &[Span], line_start: usize, found: usize) -> usize {
    let mut pos = line_start;
    loop {
        pos = found - content[pos..found].trim_start().len();
        match span_at(spans, pos) {
            Some(span) if span.kind != SpanKind::Literal || span.start < pos => {
                pos = span.end.min(found);
            }
            _ => return pos,
        }
    }
}

/// Offset just past the last `;` or last closer without an opener in
/// `line_start..found`, comments and literals aside; `line_start` when there is
/// none.
fn prefix_boundary(content: &str, spans: &[Span], line_start: usize, found: usize) -> usize {
    let mut last = line_start;
    let mut depth = 0usize;
    let prefix = content.as_bytes()[..found].iter().enumerate();
    for (offset, byte) in prefix.skip(line_start) {
        if span_at(spans, offset).is_some() {
            continue;
        }
        match byte {
            b';' => last = offset + 1,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth > 0 => depth -= 1,
            b')' | b']' | b'}' => last = offset + 1,
            _ => {}
        }
    }
    last
}

/// Extract assertions in source order. A match whose first byte lies in a
/// comment or literal is skipped.
pub(super) fn assertion_statements(
    content: &str,
    assertion: &Regex,
    profile: &str,
) -> Vec<Statement> {
    let spans = spans_of(content, profile);
    let mut result = Vec::new();
    // `cursor` is where the regex search resumes; `floor` is the end of the last
    // statement. A skipped match moves only `cursor`, which may then lie inside a
    // literal where no statement may start.
    let (mut cursor, mut floor) = (0, 0);
    while let Some(found) = assertion.find_at(content, cursor) {
        let next_char = content[found.start()..].chars().next();
        let past_first = found.start() + next_char.map_or(1, char::len_utf8);
        if span_at(&spans, found.start()).is_some() {
            cursor = found.end().max(past_first);
            continue;
        }
        let start = statement_start(content, &spans, found.start(), floor, profile);
        let (end, code) = Scanner::new(content, &spans, start).scan();
        result.push(Statement {
            text: display_text(&code, profile),
            key: super::edits::normalize(&code, profile),
            start,
            end,
        });
        cursor = if end > found.start() { end } else { past_first };
        floor = cursor;
    }
    result
}

#[cfg(test)]
#[path = "statements_tests.rs"]
mod tests;
