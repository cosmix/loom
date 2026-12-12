//! Literal openers and the scans that find where a literal or a regex literal ends.
//!
//! Every scan works on bytes. Closers, escapes and line breaks are ASCII, and a UTF-8
//! continuation byte never equals an ASCII byte, so each returned offset is a char boundary.

use super::{is_ident_byte, RUBY_OPERAND_KEYWORDS};

/// Longest candidate a regex-literal scan reads before it decides the `/` was division.
/// Raise it only if a real regex literal in a project exceeds it; it keeps lexing linear.
const MAX_REGEX_LITERAL_BYTES: usize = 1024;

/// Extra condition a literal opener must meet before it opens a literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Guard {
    /// The opener always opens.
    Always,
    /// Rust raw string: `r`, any number of `#`, then `"`. The `r` must not continue an
    /// identifier, except a lone `b` or `c` prefix.
    RustRaw,
    /// Rust and Scala `'`: opens only for a char literal, never for a lifetime, label or symbol.
    CharLiteral,
    /// C and C++ `'`: stays code when it is a digit separator such as `1'000`.
    DigitSeparator,
    /// Ruby quotes and backticks: stay code in a `?'` character literal, in the global
    /// variables `$'`, `$"` and `` $` ``, and a backtick after `:` or `def` is a name.
    RubyChar,
    /// The same for Elixir, which has no ternary.
    ElixirChar,
}

/// One literal form of a syntax.
#[derive(Debug)]
pub(super) struct LiteralRule {
    pub(super) open: &'static str,
    pub(super) close: &'static str,
    /// A backslash skips the next char, a line break included.
    pub(super) escapes: bool,
    /// Whether a line break continues the literal; otherwise it ends before the break.
    pub(super) multi_line: bool,
    pub(super) guard: Guard,
}

impl LiteralRule {
    /// A literal closed by its own opener, with backslash escapes.
    pub(super) const fn escaped(open: &'static str, multi_line: bool) -> Self {
        Self {
            open,
            close: open,
            escapes: true,
            multi_line,
            guard: Guard::Always,
        }
    }

    /// A literal closed by its own opener, without escapes.
    pub(super) const fn verbatim(open: &'static str, multi_line: bool) -> Self {
        Self {
            escapes: false,
            ..Self::escaped(open, multi_line)
        }
    }

    pub(super) const fn closed_by(self, close: &'static str) -> Self {
        Self { close, ..self }
    }

    pub(super) const fn guarded(self, guard: Guard) -> Self {
        Self { guard, ..self }
    }
}

/// `#` count of a Rust raw string opening (`r"`, `r#"`, `r##"`) at the start of `rest`,
/// whose opening is the `r`, the hashes and the quote.
fn raw_string_hashes(rest: &str) -> Option<usize> {
    let count = rest
        .strip_prefix('r')?
        .bytes()
        .take_while(|&b| b == b'#')
        .count();
    rest[1 + count..].starts_with('"').then_some(count)
}

/// Whether `rest` starts a char literal (`'x'`, `'\''`, `'\u{1F600}'`) rather than a
/// Rust lifetime or loop label or a Scala symbol.
fn char_literal(rest: &str) -> bool {
    let mut chars = rest.chars().skip(1);
    match chars.next() {
        Some('\\') => chars
            .skip(1)
            .take(10)
            .take_while(|&ch| ch != '\n')
            .any(|ch| ch == '\''),
        Some('\'' | '\n') | None => false,
        Some(_) => chars.next() == Some('\''),
    }
}

/// Whether the `r` at `pos` may start a raw string: it begins a token, or follows a lone
/// `b` or `c` prefix (`br"`, `cr"`).
fn raw_prefix_allowed(bytes: &[u8], pos: usize) -> bool {
    match pos.checked_sub(1).map(|before| bytes[before]) {
        None => true,
        Some(b'b' | b'c') => pos < 2 || !is_ident_byte(bytes[pos - 2]),
        Some(before) => !is_ident_byte(before),
    }
}

/// Whether the `'` at `pos` separates digits of a number (`1'000`, `0xFF'FF`): hex digits on
/// both sides and an identifier run, ending at `pos`, that starts with a digit.
fn digit_separator(bytes: &[u8], pos: usize, word_start: Option<usize>) -> bool {
    let hex_before = pos > 0 && bytes[pos - 1].is_ascii_hexdigit();
    let hex_after = bytes.get(pos + 1).is_some_and(u8::is_ascii_hexdigit);
    hex_before && hex_after && word_start.is_some_and(|start| bytes[start].is_ascii_digit())
}

/// The code before the `?` of a `?'` or `?\'` whose quote is at `pos`; `None` without that `?`.
fn before_question_mark(bytes: &[u8], pos: usize) -> Option<&[u8]> {
    let code = &bytes[..pos];
    code.strip_suffix(b"\\").unwrap_or(code).strip_suffix(b"?")
}

/// Whether the quote at `pos` is the character of an Elixir `?'` literal. A `?` that ends a
/// predicate name (`ok?'`) opens none.
fn elixir_char(bytes: &[u8], pos: usize) -> bool {
    before_question_mark(bytes, pos)
        .is_some_and(|code| code.last().is_none_or(|&last| !is_ident_byte(last)))
}

/// Whether the quote at `pos` is the character of a Ruby `?'` literal: the `?` must start an
/// operand, so a predicate name and a ternary (`x ?"a" : b`) keep their string.
fn ruby_char(bytes: &[u8], pos: usize) -> bool {
    let Some(code) = before_question_mark(bytes, pos) else {
        return false;
    };
    let before = code.trim_ascii_end();
    match before.last() {
        None => true,
        Some(&last) if is_ident_byte(last) => {
            before.len() < code.len() && ends_with_operand_keyword(before)
        }
        // After `)`, `]`, `}` or a string the `?` is a ternary.
        Some(&last) => !b")]}\"'`?".contains(&last),
    }
}

fn ends_with_operand_keyword(code: &[u8]) -> bool {
    let start = code
        .iter()
        .rposition(|&b| !is_ident_byte(b))
        .map_or(0, |last| last + 1);
    RUBY_OPERAND_KEYWORDS
        .iter()
        .any(|keyword| keyword.as_bytes() == &code[start..])
}

/// Whether the quote at `pos` belongs to a Ruby name: a `?'` character literal, a `$'` global
/// variable or, for a backtick `open`, a symbol or method name.
fn ruby_name_quote(bytes: &[u8], pos: usize, open: &str) -> bool {
    bytes[..pos].ends_with(b"$")
        || ruby_char(bytes, pos)
        || (open == "`" && ruby_backtick_name(bytes, pos))
}

/// Whether the backtick at `pos` follows a `:` (the symbol `` :` ``), a receiver dot
/// (`` self.`("ls") ``, but not a `..` range) or the keyword `def` (`` def `(cmd) ``). Such a
/// backtick is a name, not the start of a literal.
fn ruby_backtick_name(bytes: &[u8], pos: usize) -> bool {
    let code = &bytes[..pos];
    code.ends_with(b":")
        || (code.ends_with(b".") && !code.ends_with(b".."))
        || code
            .strip_suffix(b"def ")
            .is_some_and(|before| before.last().is_none_or(|&last| !is_ident_byte(last)))
}

/// Whether `rule` opens a literal at `pos`. `word_start` is the start of the identifier run
/// that ends exactly at `pos`, if any.
pub(super) fn opens(
    content: &str,
    pos: usize,
    rule: &LiteralRule,
    word_start: Option<usize>,
) -> bool {
    let rest = &content[pos..];
    if !rest.starts_with(rule.open) {
        return false;
    }
    let bytes = content.as_bytes();
    match rule.guard {
        Guard::Always => true,
        Guard::RustRaw => raw_prefix_allowed(bytes, pos) && raw_string_hashes(rest).is_some(),
        Guard::CharLiteral => char_literal(rest),
        Guard::DigitSeparator => !digit_separator(bytes, pos, word_start),
        Guard::RubyChar => !ruby_name_quote(bytes, pos, rule.open),
        Guard::ElixirChar => !elixir_char(bytes, pos),
    }
}

/// End offset (exclusive) of the literal that `rule` opens at `pos`.
pub(super) fn scan_literal(content: &str, pos: usize, rule: &LiteralRule) -> usize {
    let bytes = content.as_bytes();
    let (body, hashes) = match rule.guard {
        Guard::RustRaw => {
            let hashes = raw_string_hashes(&content[pos..]).unwrap_or(0);
            (pos + 2 + hashes, hashes)
        }
        _ => (pos + rule.open.len(), 0),
    };
    let close = rule.close.as_bytes();
    let mut i = body;
    while i < bytes.len() {
        let byte = bytes[i];
        if rule.escapes && byte == b'\\' {
            i += 2;
            continue;
        }
        if byte == b'\n' && !rule.multi_line {
            return i;
        }
        let after = i + close.len();
        if bytes[i..].starts_with(close) && hashes_at(bytes, after, hashes) {
            return after + hashes;
        }
        i += 1;
    }
    bytes.len()
}

fn hashes_at(bytes: &[u8], at: usize, count: usize) -> bool {
    bytes
        .get(at..at + count)
        .is_some_and(|run| run.iter().all(|&b| b == b'#'))
}

/// What a failed regex-literal candidate scanned, so a later candidate inside the same range
/// reuses it instead of rescanning.
///
/// Two scans that read the same bytes treat escapes and line breaks identically, so once a
/// later scan is in the same class state as this one at some offset, both continue
/// identically from there: the later scan jumps to `end` with this scan's state.
#[derive(Debug)]
pub(super) struct RegexTrail {
    start: usize,
    /// Offsets after `start` and before this one were scanned outside a class.
    normal_until: usize,
    /// Closed classes as (`[` offset, `]` offset), ascending.
    classes: Vec<(usize, usize)>,
    /// The `[` offset of a class still open at `end`.
    open_class: Option<usize>,
    end: usize,
    end_escaped: bool,
    /// The scan stopped at a line break or end of file, so no later scan can get past `end`.
    terminal: bool,
}

impl RegexTrail {
    fn in_class_before(&self, pos: usize) -> bool {
        if pos < self.normal_until {
            return false;
        }
        if self.open_class.is_some_and(|open| open < pos) {
            return true;
        }
        let index = self.classes.partition_point(|&(open, _)| open < pos);
        index > 0 && pos <= self.classes[index - 1].1
    }
}

enum Step {
    Close,
    Break,
    Next,
}

struct RegexScan<'a> {
    bytes: &'a [u8],
    i: usize,
    escaped: bool,
    open_class: Option<usize>,
    classes: Vec<(usize, usize)>,
}

impl RegexScan<'_> {
    fn step(&mut self) -> Step {
        let byte = self.bytes[self.i];
        if byte == b'\n' {
            return Step::Break;
        }
        if self.escaped {
            self.escaped = false;
        } else {
            match byte {
                b'\\' => self.escaped = true,
                b'[' if self.open_class.is_none() => self.open_class = Some(self.i),
                b']' => {
                    if let Some(open) = self.open_class.take() {
                        self.classes.push((open, self.i));
                    }
                }
                b'/' if self.open_class.is_none() => return Step::Close,
                _ => {}
            }
        }
        self.i += 1;
        Step::Next
    }

    /// Continues from the state `trail` reached at its end. Returns the current offset: every
    /// offset of this scan before it was read outside a class.
    fn adopt(&mut self, trail: RegexTrail) -> usize {
        let normal_until = self.i;
        self.i = trail.end;
        self.escaped = trail.end_escaped;
        self.open_class = trail.open_class;
        self.classes = trail.classes;
        normal_until
    }
}

/// End offset of a regex literal starting with the `/` at `start`, or `None` when the `/` is
/// code. `trail` carries the last failed scan between calls on the same content.
pub(super) fn scan_regex(
    bytes: &[u8],
    start: usize,
    trail: &mut Option<RegexTrail>,
) -> Option<usize> {
    let limit = (start + MAX_REGEX_LITERAL_BYTES).min(bytes.len());
    let mut prior = trail.take().filter(|t| t.start < start && start < t.end);
    let mut scan = RegexScan {
        bytes,
        i: start + 1,
        escaped: false,
        open_class: None,
        classes: Vec::new(),
    };
    let mut normal_until = start + 1;
    while scan.i < limit {
        if let Some(known) = prior
            .take_if(|t| scan.i >= t.end || t.in_class_before(scan.i) == scan.open_class.is_some())
        {
            if scan.i < known.end {
                if known.terminal {
                    *trail = Some(known);
                    return None;
                }
                normal_until = scan.adopt(known);
                continue;
            }
        }
        match scan.step() {
            Step::Close => {
                *trail = prior;
                return Some(scan.i + 1);
            }
            Step::Break => break,
            Step::Next => {}
        }
    }
    *trail = Some(RegexTrail {
        start,
        normal_until,
        terminal: scan.i >= bytes.len() || bytes[scan.i] == b'\n',
        classes: scan.classes,
        open_class: scan.open_class,
        end: scan.i,
        end_escaped: scan.escaped,
    });
    None
}
