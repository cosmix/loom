//! Single-quoted text inside `${..}` and arithmetic. The quotes decide where
//! the construct ends, but bash does not always keep them when it expands it:
//! they are plain characters in arithmetic, in a substring offset and in most
//! `${..}` words between double quotes, so a substitution among them runs.
//! Which operators keep them is not tracked: every such span is read for
//! substitutions, and reporting a command bash leaves as text is allowed.

use super::backquote::Backquote;
use super::bash32::{Body, Place};
use super::expand::quote_end;
use super::scan::{Scanner, MAX_NESTING};

/// The text between a pair of single quotes, as positions in the script.
pub(super) type Span = (usize, usize);

impl Scanner<'_> {
    /// Record the substitutions that start in `spans`. bash cuts the whole
    /// construct, which ends here, out of the script before it expands it,
    /// so one left open here runs nothing. One that runs past its quote may
    /// swallow an opener the scan of the construct paired differently, so
    /// that text reads two ways.
    pub(super) fn quoted_substitutions(&mut self, spans: &[Span]) {
        // A skimming scan only looks for an end; the body is scanned again.
        if self.skim {
            return;
        }
        let end = self.pos;
        for &(from, to) in spans {
            let mut at = from;
            while at < to && self.probe_steps > 0 {
                let closed = match (self.chars[at], self.chars.get(at + 1)) {
                    // `$$` is one parameter, so the second `$` opens nothing.
                    ('\\', _) | ('$', Some('$')) => {
                        at += 2;
                        continue;
                    }
                    ('$', Some('(')) if self.runs_commands(at) => self.quoted_dollar(at, end),
                    ('`', _) => self.quoted_backtick(at, end),
                    _ => None,
                };
                self.out.ambiguous |= closed.is_some_and(|after| after > to);
                at = closed.unwrap_or(at + 1);
            }
            self.out.too_large |= at < to;
        }
        self.pos = end;
    }

    /// The quoted text from `from` to the quote just consumed, when it
    /// stands in a `((..))` command: an array subscript there is expanded,
    /// quotes and all.
    pub(super) fn arithmetic_quoted(&mut self, from: usize) {
        if from > self.arith_end {
            return;
        }
        let after = self.pos;
        let span = (from, after.saturating_sub(1).max(from));
        let found = self.word().substitutions.len();
        // The `((..))` is the construct bash cuts out before expanding it.
        self.pos = self.arith_end;
        self.quoted_substitutions(&[span]);
        self.pos = after;
        let word = self.word();
        word.expands |= word.substitutions.len() > found;
    }

    /// The `$(..)` at `at`, when it closes before `end`; returns the
    /// position after it.
    fn quoted_dollar(&mut self, at: usize, end: usize) -> Option<usize> {
        let nesting = self.subst.map_or(1, |n| n + 1);
        if nesting > MAX_NESTING {
            self.out.too_deep = true;
            return None;
        }
        let mut inner = Scanner::new(&self.chars[..end], at + 2, Some(nesting), true);
        inner.probe_steps = self.probe_steps;
        inner.run();
        self.probe_steps = inner.probe_steps.saturating_sub(inner.pos - at);
        self.out.too_deep |= inner.out.too_deep;
        self.out.too_large |= inner.out.too_large;
        if inner.out.unterminated {
            return None;
        }
        if self.subst.is_none() {
            let body = Body {
                start: at + 2,
                end: inner.pos,
                join_hazard: inner.out.join_hazard,
            };
            self.bash32_substitution(&body, Place::Span);
        }
        let body = self.slice(at + 2, inner.pos);
        self.word().substitutions.push(body);
        Some(inner.pos + 1)
    }

    /// The backquoted text at `at`, when it closes before `end`; returns the
    /// position after it.
    fn quoted_backtick(&mut self, at: usize, end: usize) -> Option<usize> {
        let mut close = at + 1;
        while close < end && self.chars[close] != '`' {
            close += if self.chars[close] == '\\' { 2 } else { 1 };
        }
        self.probe_steps = self.probe_steps.saturating_sub(close - at);
        if close >= end {
            return None;
        }
        self.pos = at;
        self.backtick(Backquote::Mixed);
        Some(self.pos)
    }

    /// The substitution just read stands in a `${..}` or arithmetic between
    /// double quotes, where bash decodes the `$'..'` in its text before the
    /// text is run and leaves the result unquoted.
    pub(super) fn translated_quotes(&mut self) {
        let body = self.word().substitutions.last();
        let differs = body.is_some_and(|body| writes_syntax(body));
        self.out.ambiguous |= differs;
    }

    /// The `'` of a `$'..'` in `${..}` or arithmetic: bash decodes it before
    /// it expands the construct, so an escape that writes a `$`, a backtick,
    /// or the `(` after a `$`, makes a substitution the text does not show.
    /// `translates` when double quotes stand around it: the decoded text is
    /// then left unquoted, and joins the text beside it.
    pub(super) fn decoded_opener(&mut self, translates: bool) {
        self.out.ambiguous |= translates && span_writes_syntax(&self.chars[self.pos + 1..]);
        let mut at = self.pos + 1;
        let (mut dollar, mut paren) = (false, false);
        while let Some(&c) = self.chars.get(at) {
            match c {
                '\'' => break,
                '\\' => {
                    let value = numeric_escape(&self.chars[at + 1..]);
                    self.out.ambiguous |= matches!(value, Some(0x24 | 0x60));
                    paren |= value == Some(0x28);
                    at += 2;
                }
                _ => {
                    dollar |= c == '$';
                    at += 1;
                }
            }
        }
        self.out.ambiguous |= dollar && paren;
    }

    /// Step over the `'..'` at the current position; `ansi_c` after a `$`,
    /// where a backslash escapes the next character (`$'\''`). Inside
    /// `"${..}"` bash reads `$'..'` that way only with `extquote` set.
    /// Returns the text between the quotes.
    pub(super) fn skip_single_quoted(&mut self, ansi_c: bool, in_double: bool) -> Span {
        self.out.ambiguous |= ansi_c && in_double;
        let from = self.pos + 1;
        self.pos = quote_end(self.chars, from, '\'', ansi_c).min(self.chars.len());
        (from, self.pos.saturating_sub(1).max(from))
    }

    /// `$'..'`: a backslash escapes the next character, so `$'\''` is one quote.
    pub(super) fn ansi_c_quoted(&mut self) {
        self.word().quoted = true;
        let from = self.pos + 2;
        if from <= self.arith_end {
            self.pos += 1;
            self.decoded_opener(false);
            self.pos -= 1;
        }
        self.pos += 2;
        while let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            match c {
                '\'' => return self.arithmetic_quoted(from),
                '\\' => {
                    let Some(&next) = self.chars.get(self.pos) else {
                        break;
                    };
                    self.pos += 1;
                    push_ansi_c_escape(&mut self.word().value, next);
                }
                _ => {
                    self.out.literal_dollar |= c == '$';
                    self.word().value.push(c);
                }
            }
        }
        self.out.unterminated = true;
    }
}

/// Whether a `$'..'` in `body` decodes to text the shell would read as more
/// than part of a word.
fn writes_syntax(body: &str) -> bool {
    let chars: Vec<char> = body.chars().collect();
    let mut quotes = chars.windows(2).enumerate();
    quotes.any(|(start, pair)| pair == ['$', '\''] && span_writes_syntax(&chars[start + 2..]))
}

/// `writes_syntax` for one `$'..'`, from the text after its quote.
fn span_writes_syntax(text: &[char]) -> bool {
    let syntax = |c: char| ";&|$`()<>\n\"".contains(c);
    let mut at = 0;
    while let Some(&c) = text.get(at) {
        match c {
            '\'' => break,
            '\\' => {
                let value = numeric_escape(&text[at + 1..]).and_then(char::from_u32);
                let named = matches!(text.get(at + 1), Some('n' | '\'' | '"'));
                if named || value.is_some_and(|c| c == '\'' || syntax(c)) {
                    return true;
                }
                at += 2;
            }
            _ if syntax(c) => return true,
            _ => at += 1,
        }
    }
    false
}

/// The character a numeric `$'..'` escape writes, from the text after its
/// backslash: `\x24`, `\x{24}`, `\044`, `\u24`. A byte escape keeps the low
/// eight bits.
fn numeric_escape(text: &[char]) -> Option<u32> {
    let (skip, radix, most) = match text.first()? {
        'x' if text.get(1) == Some(&'{') => (2, 16, usize::MAX),
        'x' => (1, 16, 2),
        'u' => (1, 16, 4),
        'U' => (1, 16, 8),
        '0'..='7' => (0, 8, 3),
        _ => return None,
    };
    let digits = text[skip..].iter().take(most);
    let value = digits
        .map_while(|c| c.to_digit(radix))
        .fold(None, |sum: Option<u32>, digit| {
            Some(sum.unwrap_or(0).wrapping_mul(radix).wrapping_add(digit))
        })?;
    let byte = !matches!(text.first(), Some('u' | 'U'));
    Some(if byte { value & 0xff } else { value })
}

/// Push the character a `$'..'` escape `\<c>` stands for.
fn push_ansi_c_escape(value: &mut String, c: char) {
    let decoded = match c {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'a' => '\x07',
        'b' => '\x08',
        'e' | 'E' => '\x1b',
        'f' => '\x0c',
        'v' => '\x0b',
        '\\' | '\'' | '"' | '?' => c,
        _ => {
            value.push('\\');
            c
        }
    };
    value.push(decoded);
}
