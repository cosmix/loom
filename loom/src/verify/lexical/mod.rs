//! One lexer that classifies each byte of a source file as code, comment or literal.
//!
//! The rules per language are data in `syntaxes.rs`; this module runs them in one forward
//! pass. Checks that must ignore comments and literals (the artifact stub check, the
//! test-integrity statement scanner) consume the spans it returns.

mod literals;
mod syntaxes;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_languages;

use literals::{LiteralRule, RegexTrail};

/// What a span of non-code bytes holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpanKind {
    LineComment,
    BlockComment,
    Literal,
}

/// Half-open byte range of `content`; spans are ascending and never overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub kind: SpanKind,
    pub start: usize,
    pub end: usize,
}

/// Comment and literal rules of one language or file format.
#[derive(Debug)]
pub(crate) struct Syntax {
    id: &'static str,
    line_comments: &'static [&'static str],
    block_comments: &'static [BlockRule],
    literals: &'static [LiteralRule],
    /// `/.../` regex literals, and how a `/` is told apart from division.
    regex_literals: Option<RegexStyle>,
    /// `#[` opens an attribute (PHP 8), so it starts no line comment.
    hash_bracket_is_code: bool,
    /// A line comment leader counts only at line start or after whitespace.
    comment_needs_space_before: bool,
    /// A literal opener counts only at line start, after whitespace or after an operator.
    quote_needs_boundary: bool,
}

impl Syntax {
    /// The syntax id; `typescript` shares the `javascript` syntax and reports that id.
    pub(crate) fn id(&self) -> &'static str {
        self.id
    }
}

/// Where a language lets a `/` open a regex literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegexStyle {
    JavaScript,
    /// Also the argument of a command call without parentheses (`split /,/`).
    Ruby,
}

impl RegexStyle {
    /// Keywords after which an operand starts.
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::JavaScript => REGEX_KEYWORDS,
            Self::Ruby => RUBY_OPERAND_KEYWORDS,
        }
    }
}

/// A delimited block comment such as `/* */` or `<!-- -->`.
#[derive(Debug)]
struct BlockRule {
    open: &'static str,
    close: &'static str,
    /// Each opener inside the comment needs its own closer.
    nested: bool,
    /// Opener and closer count only as the first word of a line, and the comment runs to the
    /// end of the closer's line (Ruby `=begin` and `=end`).
    line_start: bool,
}

impl BlockRule {
    fn opens(&self, bytes: &[u8], pos: usize) -> bool {
        bytes[pos..].starts_with(self.open.as_bytes())
            && (!self.line_start || marker_line(bytes, pos, self.open.len()))
    }

    fn end(&self, bytes: &[u8], pos: usize) -> usize {
        let (open, close) = (self.open.as_bytes(), self.close.as_bytes());
        let mut depth = 1usize;
        let mut i = pos + open.len();
        while i < bytes.len() {
            if bytes[i..].starts_with(close)
                && (!self.line_start || marker_line(bytes, i, close.len()))
            {
                depth -= 1;
                i += close.len();
                if depth == 0 {
                    return if self.line_start {
                        line_end(bytes, i)
                    } else {
                        i
                    };
                }
            } else if self.nested && bytes[i..].starts_with(open) {
                depth += 1;
                i += open.len();
            } else {
                i += 1;
            }
        }
        bytes.len()
    }
}

/// Whether the marker of `len` bytes at `pos` begins a line and ends at whitespace or end of file.
fn marker_line(bytes: &[u8], pos: usize, len: usize) -> bool {
    (pos == 0 || bytes[pos - 1] == b'\n')
        && bytes.get(pos + len).is_none_or(u8::is_ascii_whitespace)
}

/// Offset of the line break at or after `pos`, or the end of `bytes`.
fn line_end(bytes: &[u8], pos: usize) -> usize {
    bytes[pos..]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(bytes.len(), |n| pos + n)
}

/// Identifier byte for prefix, keyword and digit-separator decisions; non-ASCII counts.
fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

/// Whether a literal opener at `pos` follows line start, whitespace or an operator, or a
/// shell glob `*` or `$` that itself starts a word or a pattern (`*'a: '`, `##*'a: '`, `$'a'`).
/// A `*` or `$` inside a word does not count, so the closer of `-e'^$'` opens nothing.
fn quote_boundary(bytes: &[u8], pos: usize) -> bool {
    let opens_word = |at: usize| at == 0 || b" \t\r\n=:,([{|&;<>!".contains(&bytes[at - 1]);
    opens_word(pos)
        || (matches!(bytes[pos - 1], b'*' | b'$')
            && (opens_word(pos - 1) || matches!(bytes[pos - 2], b'#' | b'%' | b'"')))
}

/// Previous significant code before a `/` decides between division and a regex literal.
const REGEX_AFTER: &[u8] = b"(,=:[!&|?{};+-*%<>~^";
const REGEX_KEYWORDS: &[&str] = &[
    "return", "typeof", "case", "do", "else", "in", "of", "void", "delete", "throw", "new",
    "yield", "await",
];

const RUBY_OPERAND_KEYWORDS: &[&str] = &[
    "and", "case", "do", "else", "elsif", "if", "in", "not", "or", "return", "then", "unless",
    "until", "when", "while", "yield",
];

/// The last significant code token, skipping whitespace and comments.
#[derive(Debug, Clone, Copy)]
enum Prev {
    Start,
    /// Any other code byte, by its offset.
    Punct(usize),
    /// Identifier or number run as a byte range.
    Word(usize, usize),
    /// A literal or regex literal.
    Value,
}

/// Classifies `content` under `syntax`; bytes outside every returned span are code.
pub(crate) fn lex_spans(content: &str, syntax: &Syntax) -> Vec<Span> {
    let mut lexer = Lexer {
        content,
        bytes: content.as_bytes(),
        syntax,
        prev: Prev::Start,
        regex_trail: None,
    };
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < content.len() {
        pos = match lexer.token_at(pos) {
            Some(span) => {
                spans.push(span);
                span.end
            }
            None => lexer.code_char(pos),
        };
    }
    spans
}

/// The span holding `offset` (`start <= offset < end`), by binary search; `None` means code.
pub(crate) fn span_at(spans: &[Span], offset: usize) -> Option<&Span> {
    let index = spans.partition_point(|span| span.end <= offset);
    spans.get(index).filter(|span| span.start <= offset)
}

struct Lexer<'a> {
    content: &'a str,
    bytes: &'a [u8],
    syntax: &'a Syntax,
    prev: Prev,
    regex_trail: Option<RegexTrail>,
}

impl Lexer<'_> {
    /// The comment or literal starting at the code offset `pos`. Comments are tried first, so
    /// a quote inside a comment opens nothing and `//` in code starts a comment.
    fn token_at(&mut self, pos: usize) -> Option<Span> {
        let (kind, end) = if let Some(end) = self.line_comment_end(pos) {
            (SpanKind::LineComment, end)
        } else if let Some(end) = self.block_comment_end(pos) {
            (SpanKind::BlockComment, end)
        } else {
            let end = self.literal_end(pos).or_else(|| self.regex_end(pos))?;
            self.prev = Prev::Value;
            (SpanKind::Literal, end)
        };
        Some(Span {
            kind,
            start: pos,
            end,
        })
    }

    fn line_comment_end(&self, pos: usize) -> Option<usize> {
        let rest = &self.bytes[pos..];
        let leader = self
            .syntax
            .line_comments
            .iter()
            .any(|leader| rest.starts_with(leader.as_bytes()))
            && !(self.syntax.hash_bracket_is_code && rest.starts_with(b"#["));
        let spaced = pos == 0 || self.bytes[pos - 1].is_ascii_whitespace();
        (leader && (spaced || !self.syntax.comment_needs_space_before))
            .then(|| line_end(self.bytes, pos))
    }

    fn block_comment_end(&self, pos: usize) -> Option<usize> {
        let rule = self
            .syntax
            .block_comments
            .iter()
            .find(|rule| rule.opens(self.bytes, pos))?;
        Some(rule.end(self.bytes, pos))
    }

    fn literal_end(&self, pos: usize) -> Option<usize> {
        if self.syntax.quote_needs_boundary && !quote_boundary(self.bytes, pos) {
            return None;
        }
        let word_start = self.word_ending_at(pos);
        let rule = self
            .syntax
            .literals
            .iter()
            .find(|rule| literals::opens(self.content, pos, rule, word_start))?;
        Some(literals::scan_literal(self.content, pos, rule))
    }

    fn regex_end(&mut self, pos: usize) -> Option<usize> {
        let style = self.syntax.regex_literals?;
        if self.bytes[pos] != b'/' || !self.regex_allowed(pos, style) {
            return None;
        }
        literals::scan_regex(self.bytes, pos, &mut self.regex_trail)
    }

    /// Whether the `/` at `pos` may open a regex literal.
    fn regex_allowed(&self, pos: usize, style: RegexStyle) -> bool {
        // `</` closes a markup tag in JSX.
        if pos > 0 && self.bytes[pos - 1] == b'<' {
            return false;
        }
        match self.prev {
            Prev::Start => true,
            // `:/` is the Ruby symbol naming the division method.
            Prev::Punct(at) if style == RegexStyle::Ruby && at + 1 == pos => {
                self.bytes[at] != b':' && self.regex_after_punct(at, pos)
            }
            Prev::Punct(at) => self.regex_after_punct(at, pos),
            Prev::Word(start, end) => {
                style.keywords().contains(&&self.content[start..end])
                    || (style == RegexStyle::Ruby && self.command_argument(start, pos))
            }
            Prev::Value => false,
        }
    }

    /// Whether the `/` at `pos`, after the word at `start`, opens the first argument of a Ruby
    /// command call: space before it and none after. `a / b`, `a/b`, `a /= b` and a number
    /// before the `/` stay division.
    fn command_argument(&self, start: usize, pos: usize) -> bool {
        !self.bytes[start].is_ascii_digit()
            && self.bytes[pos - 1].is_ascii_whitespace()
            && self
                .bytes
                .get(pos + 1)
                .is_some_and(|&next| !next.is_ascii_whitespace() && next != b'=')
    }

    /// Whether the punctuation at `at`, the last code before the `/` at `pos`, leaves the `/`
    /// where an operand starts.
    fn regex_after_punct(&self, at: usize, pos: usize) -> bool {
        match self.bytes[at] {
            // `/>` after `}` closes a JSX tag whose last attribute is an expression (`b={c} />`).
            b'}' if self.bytes.get(pos + 1) == Some(&b'>') => false,
            // Postfix `++` and `--`.
            byte @ (b'+' | b'-') if at > 0 && self.bytes[at - 1] == byte => false,
            b'!' => !self.non_null_assertion(at),
            byte => REGEX_AFTER.contains(&byte),
        }
    }

    /// Whether the `!` at `at` is a TypeScript non-null assertion: it directly follows `)`, `]`
    /// or an identifier that is no keyword (`return!/a/.test(x)` negates).
    fn non_null_assertion(&self, at: usize) -> bool {
        let before = &self.bytes[..at];
        let start = before
            .iter()
            .rposition(|&b| !is_ident_byte(b))
            .map_or(0, |last| last + 1);
        if start == at {
            return matches!(before.last(), Some(b')' | b']'));
        }
        !REGEX_KEYWORDS.contains(&&self.content[start..at])
    }

    fn word_ending_at(&self, pos: usize) -> Option<usize> {
        match self.prev {
            Prev::Word(start, end) if end == pos => Some(start),
            _ => None,
        }
    }

    /// Steps over one code char at `pos` and records it as the previous token.
    fn code_char(&mut self, pos: usize) -> usize {
        let byte = self.bytes[pos];
        let next = pos + self.content[pos..].chars().next().map_or(1, char::len_utf8);
        // A `'` that reaches code right after a word is a digit separator; it stays in the word.
        if is_ident_byte(byte) || (byte == b'\'' && self.word_ending_at(pos).is_some()) {
            let start = self.word_ending_at(pos).unwrap_or(pos);
            self.prev = Prev::Word(start, next);
        } else if !byte.is_ascii_whitespace() {
            self.prev = Prev::Punct(pos);
        }
        next
    }
}
