//! Expansions inside a word: `$..` parameters, `$(..)` and backtick
//! substitutions, `$((..))`/`$[..]` arithmetic and `((..))` commands.
//! Substitutions inside `${..}` and arithmetic are recorded on the word as
//! well, since the shell runs them.

use super::backquote::Backquote;
use super::bash32::{Body, Place};
use super::scan::{Scanner, MAX_NESTING};
use super::syntax::Paren;

/// Subshell nesting past which a `((` is not probed for arithmetic. Each
/// probe walks to the matching parenthesis, so unbounded probing of nested
/// `((` would cost the square of the input; `parse` refuses this nesting.
const MAX_PROBED_PARENS: usize = 64;
/// Characters the `((` and `$((` probes of one scan may walk, per character
/// of its text. A probe the scanner disagrees with (a `'` inside a comment
/// the scanner skips opens a quote for the probe) can walk to the end of the
/// input, and each repeat walks it again: the square of a megabyte would
/// outlast the hook's timeout, which allows the call. Past the budget no
/// further `((` is probed and the scan is refused as too large.
const PROBE_STEPS_PER_CHAR: usize = 16;
/// The budget of a short script, whatever its length.
const PROBE_STEPS_FLOOR: usize = 1 << 16;

/// The arithmetic probe budget of a scan over `len` characters.
pub(super) fn probe_budget(len: usize) -> usize {
    len.saturating_mul(PROBE_STEPS_PER_CHAR)
        .saturating_add(PROBE_STEPS_FLOOR)
}

impl Scanner<'_> {
    pub(super) fn dollar(&mut self, in_double: bool) {
        self.split_dollar();
        let next = self.chars.get(self.pos + 1).copied();
        match next {
            Some('\'') if !in_double => self.ansi_c_quoted(),
            Some('"') if !in_double => {
                self.pos += 1;
                self.double_quoted();
            }
            Some('(') => self.dollar_paren(in_double),
            Some('{') => self.verbatim(2, ('{', '}', 1), in_double),
            Some('[') => self.verbatim(2, ('[', ']', 1), in_double),
            // `$$` is one parameter, so the `$` after the first opens nothing.
            Some('$') => {
                self.out.ambiguous |= in_double && self.opener_after_pid();
                let word = self.word();
                word.expands = true;
                word.value.push_str("$$");
                self.pos += 2;
            }
            _ => {
                self.out.literal_dollar |= !next.is_some_and(starts_parameter);
                let word = self.word();
                word.expands = true;
                word.value.push('$');
                self.pos += 1;
            }
        }
    }

    /// `$((..))` when the parentheses close as arithmetic, else `$(..)`: bash
    /// reads `$((cmd) )` as a substitution running a subshell.
    fn dollar_paren(&mut self, in_double: bool) {
        if self.chars.get(self.pos + 2) == Some(&'(') && self.arithmetic_end(self.pos + 3).is_some()
        {
            self.verbatim(3, ('(', ')', 2), in_double);
        } else {
            self.command_substitution(Place::Word { quoted: in_double });
        }
    }

    /// A `(` operator. When a `((` that could open a subshell closes as
    /// arithmetic (`((x<<2))`), the text still scans as two subshells, so a
    /// guard sees the same commands either way, but up to the closing `))` a
    /// `<` or `>` is a shift or comparison, never a redirection or heredoc,
    /// and no word is a reserved word. `<((` and `a=((` open no arithmetic.
    pub(super) fn open_paren(&mut self) {
        let mut paren = self.paren_kind();
        let probe = paren == Paren::Commands
            && self.pos >= self.arith_end
            && self.parens < MAX_PROBED_PARENS
            && self.joined_char(self.pos + 1) == Some('(');
        let inner = self.joined(self.pos + 1) + 1;
        if let Some(end) = probe.then(|| self.arithmetic_end(inner)).flatten() {
            self.arith_end = end;
            paren = Paren::Arithmetic;
        }
        self.operator();
        self.syntax.open(paren);
    }

    /// The expansion opened by the `skip` characters at the current
    /// position, kept verbatim in the word's value, up to the delimiter that
    /// brings the `(open, close, depth)` nesting to zero.
    fn verbatim(&mut self, skip: usize, nesting: (char, char, usize), in_double: bool) {
        self.word().expands = true;
        let start = self.pos;
        self.pos += skip;
        let (open, close, depth) = nesting;
        self.balanced(open, close, depth, in_double);
        if !self.skim {
            let text = self.slice(start, self.pos);
            self.word().value.push_str(&text);
        }
    }

    /// A `$(..)` standing at `place`. The scan of a body as its own script
    /// checks the substitutions inside it against bash 3.2, so only the
    /// outermost are checked here.
    fn command_substitution(&mut self, place: Place) {
        self.word().expands = true;
        self.pos += 2;
        let (text, body) = self.substitution();
        self.word().substitutions.push(text);
        if let Some(body) = body.filter(|_| self.subst.is_none()) {
            self.bash32_substitution(&body, place);
        }
    }

    /// The body of a `$(..)` whose `(` was just consumed, scanned as a script
    /// so quotes, comments and heredoc bodies inside it never close it. The
    /// inner scan only finds the end: its tokens are dropped, so it skims.
    fn substitution(&mut self) -> (String, Option<Body>) {
        let start = self.pos;
        let nesting = self.subst.map_or(1, |n| n + 1);
        if nesting > MAX_NESTING {
            self.out.too_deep = true;
            self.skip_balanced();
            return (String::new(), None);
        }
        let mut inner = Scanner::new(self.chars, start, Some(nesting), true);
        inner.probe_steps = self.probe_steps;
        inner.run();
        self.probe_steps = inner.probe_steps;
        self.out.unterminated |= inner.out.unterminated;
        self.out.too_deep |= inner.out.too_deep;
        self.out.too_large |= inner.out.too_large;
        self.out.ambiguous |= inner.out.ambiguous;
        self.out.join_hazard |= inner.out.join_hazard;
        let end = inner.pos;
        self.pos = (end + 1).min(self.chars.len());
        let join_hazard = inner.out.join_hazard;
        let body = (!inner.out.unterminated).then_some(Body {
            start,
            end,
            join_hazard,
        });
        let text = if self.skim {
            String::new()
        } else {
            self.slice(start, end)
        };
        (text, body)
    }

    /// Consume up to the `close` that brings `depth` to zero, stepping over
    /// quotes, `$'..'` and escapes and recording the `$(..)` and backtick
    /// substitutions on the way. A `$((` inside counts as parentheses, so
    /// nested arithmetic is one flat walk. As in bash, a `${..}` nests only
    /// at `${` (`${x:-{}` ends at its first `}`), and single quotes quote
    /// inside it even within double quotes when its end is looked for; see
    /// `quoted.rs` for what they hide.
    fn balanced(&mut self, open: char, close: char, mut depth: usize, in_double: bool) {
        let brace = open == '{';
        let mut quoted = false;
        let mut dollar = false;
        let mut literal = Vec::new();
        while let Some(&c) = self.chars.get(self.pos) {
            // An unescaped `$` was the previous character.
            let after_dollar = std::mem::replace(&mut dollar, false);
            match c {
                '\\' => self.pos += 2,
                '\'' => {
                    if self.chars[self.pos - 1] == '$' {
                        self.decoded_opener(in_double || quoted);
                    }
                    if !quoted {
                        literal.push(self.skip_single_quoted(after_dollar, in_double && brace));
                    } else {
                        self.pos += 1;
                    }
                }
                '"' => {
                    quoted = !quoted;
                    self.pos += 1;
                }
                '`' => self.backtick(if in_double || quoted {
                    Backquote::Mixed
                } else {
                    Backquote::Bare
                }),
                '$' => dollar = self.balanced_dollar(in_double || quoted),
                c if c == open && !quoted && (!brace || after_dollar) => {
                    depth += 1;
                    self.pos += 1;
                }
                c if c == close && !quoted => {
                    self.pos += 1;
                    depth -= 1;
                    if depth == 0 {
                        return self.quoted_substitutions(&literal);
                    }
                }
                _ => self.pos += 1,
            }
        }
        self.pos = self.chars.len();
        self.out.unterminated = true;
    }

    /// A `$` inside balanced text: `$$` is one parameter and `$(` a
    /// substitution. Returns whether the `$` was left open to what follows.
    fn balanced_dollar(&mut self, translates: bool) -> bool {
        self.split_dollar();
        if self.chars.get(self.pos + 1) == Some(&'$') {
            self.out.ambiguous |= self.opener_after_pid();
            self.pos += 2;
            false
        } else if self.chars.get(self.pos + 1) == Some(&'(') && self.runs_commands(self.pos) {
            self.command_substitution(Place::Construct { quoted: translates });
            if translates {
                self.translated_quotes();
            }
            false
        } else {
            self.pos += 1;
            true
        }
    }

    /// Whether the `$$` at the current position is followed by `(`, `{` or
    /// `[`. Inside double quotes or `${..}` bash's parser reads the second
    /// `$` as opening a substitution while its expansion reads `$$` and
    /// plain text, so the quoting after it is read two ways.
    fn opener_after_pid(&self) -> bool {
        matches!(self.joined_char(self.pos + 2), Some('(' | '{' | '['))
    }

    /// The `$` at the current position is split by backslash-newlines from
    /// an opener bash joins it with (`$\<newline>(`): the scanner reads a
    /// plain `$`, so it may miss a command bash runs or misread a word.
    fn split_dollar(&mut self) {
        let at = self.joined(self.pos + 1);
        let opener = matches!(self.chars.get(at), Some('(' | '{' | '[' | '\'' | '"' | '$'));
        self.out.ambiguous |= at > self.pos + 1 && opener;
    }

    /// Step over a `$(..)` too deeply nested to scan, counting parentheses
    /// and stepping over quotes and escapes, without recursing.
    fn skip_balanced(&mut self) {
        let mut depth = 1usize;
        while let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            match c {
                '\\' => self.pos += 1,
                '\'' | '"' | '`' => self.pos = quote_end(self.chars, self.pos, c, c != '\''),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
        self.pos = self.chars.len();
        self.out.unterminated = true;
    }

    /// Whether the `$(` at `at` is a substitution: a `$((..))` that closes
    /// as arithmetic runs only what is found inside it.
    pub(super) fn runs_commands(&mut self, at: usize) -> bool {
        self.chars.get(at + 2) != Some(&'(') || self.arithmetic_end(at + 3).is_none()
    }

    /// Where the `((` whose text starts at `from` ends when it closes as
    /// arithmetic: the `)` matching its inner `(` is directly followed by
    /// another `)`. The walk is charged to the scan's probe budget; one cut
    /// short by it marks the scan too large.
    fn arithmetic_end(&mut self, from: usize) -> Option<usize> {
        let limit = from.saturating_add(self.probe_steps).min(self.chars.len());
        let window = &self.chars[..limit];
        let mut depth = 1usize;
        let mut at = from;
        let mut close = None;
        while let Some(&c) = window.get(at) {
            at += 1;
            match c {
                '\\' => at += 1,
                '\'' | '"' | '`' => at = quote_end(window, at, c, c != '\''),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(at);
                        break;
                    }
                }
                _ => {}
            }
        }
        self.probe_steps -= at.min(limit).saturating_sub(from);
        let Some(at) = close else {
            self.out.too_large |= limit < self.chars.len();
            return None;
        };
        (self.chars.get(at) == Some(&')')).then_some(at + 1)
    }
}

/// The position after the `quote` that closes the quoted text at `at`; a
/// backslash inside escapes the next character when `escapes` is set. As in
/// bash, backquotes inside double quotes are stepped over whole, so a `"`
/// among them closes nothing.
pub(super) fn quote_end(chars: &[char], mut at: usize, quote: char, escapes: bool) -> usize {
    while let Some(&c) = chars.get(at) {
        at += 1;
        if c == '\\' && escapes {
            at += 1;
        } else if c == quote {
            break;
        } else if c == '`' && quote == '"' {
            at = quote_end(chars, at, '`', true);
        }
    }
    at
}

/// Whether `c`, following a `$`, starts a parameter expansion; any other
/// character leaves the `$` literal.
fn starts_parameter(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '{' | '?' | '$' | '!' | '#' | '@' | '*' | '-')
}
