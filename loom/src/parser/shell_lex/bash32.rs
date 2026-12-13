//! How bash 3.2 reads a `$(..)`. This scanner follows the full parse of
//! newer bash. bash 3.2 instead finds where a substitution ends with a flat
//! walk that counts parentheses, steps over quotes and reads a `#` as a
//! comment only first in the body or after a blank or newline, and never in
//! a `$(` inside double quotes, knowing nothing of heredocs or `case`
//! (`parse_matched_pair` in its parser). When
//! it expands the word, a second walk finds the body it runs, reading a `#`
//! straight after `$(` as text (`extract_delimited_string`). Both walks
//! remove every backslash-newline outside single quotes first.
//!
//! Where either walk ends the substitution elsewhere, bash 3.2 may run text
//! this scanner reads as data: `echo $(:;# ) ; git add -A`, a newline and a
//! `)` runs `git add -A`, and so does a heredoc body line holding `)`.

use super::scan::Scanner;

/// Quotes and groups nested deeper than this end a walk as too large. It
/// leaves room for `MAX_NESTING` substitutions each inside a `$((1+(..)))`.
const MAX_WALK_DEPTH: usize = 128;

/// A `$(..)` body as this scanner read it: the text from `start` up to the
/// `)` at `end`, and whether it holds a comment or a heredoc body that
/// removing backslash-newlines may read differently.
pub(super) struct Body {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) join_hazard: bool,
}

/// Where a `$(..)` stands, which decides how bash 3.2 reads it.
#[derive(Clone, Copy)]
pub(super) enum Place {
    /// In a word of a command; `quoted` inside double quotes.
    Word { quoted: bool },
    /// In `${..}` or arithmetic; `quoted` with double quotes around it.
    Construct { quoted: bool },
    /// In single quotes inside `${..}` or arithmetic: the parser steps over
    /// it, so only the walk that expands the word reads it.
    Span,
}

/// A walk ran out of the scan's work budget or nested too deep.
struct Spent;

/// Where a walk ended: the index of its closing character, or `None` when
/// the text ran out first, which bash 3.2 reports as an error.
type Ended = Result<Option<usize>, Spent>;

impl Scanner<'_> {
    /// Refuse the `$(..)` `body` when bash 3.2 may read it so that it runs
    /// text this scanner takes for data.
    ///
    /// Where bash 3.2 never finds the end, it rejects the command and runs
    /// nothing; so it does where it ends earlier outside quotes and any
    /// construct, and meets `;;` on the same line in plain words after
    /// (`x=$(case a in a) :;; esac)`). Where both walks end at this
    /// scanner's `)`, it runs the body this scanner parses, unless it joined
    /// a line this scanner keeps apart in a comment or heredoc body and the
    /// join changes what runs (`Body::join_hazard`). In
    /// double quotes an earlier end leaves the rest up to the `)` as text of
    /// the string: harmless while it holds no quote, backtick or
    /// substitution. Expanding the word then runs the whole body, or a
    /// prefix of it cut at a `)` no later than the parse's end, which holds
    /// only commands this scanner sees. Anywhere else the rest is read as
    /// commands and arguments.
    ///
    /// Inside `${..}` or arithmetic the rest is text of the construct on the
    /// same terms, except that outside double quotes a `}`, `]` or `)` in it
    /// may close the construct early and a `'` may move where it closes.
    pub(super) fn bash32_substitution(&mut self, body: &Body, place: Place) {
        let mut walk = Walk {
            chars: self.chars,
            at: body.start,
            steps: self.probe_steps,
            depth: 0,
            joined: false,
        };
        let outside = matches!(place, Place::Word { quoted: false }) && self.syntax.closed();
        let verdict = walk.verdict(body, place, outside);
        self.probe_steps = walk.steps;
        match verdict {
            Ok(agrees) => self.out.ambiguous |= !agrees,
            Err(Spent) => self.out.too_large = true,
        }
    }
}

struct Walk<'a> {
    chars: &'a [char],
    at: usize,
    /// Characters the walk may still read, charged to the scan's budget.
    steps: usize,
    depth: usize,
    /// A backslash-newline was removed outside single quotes.
    joined: bool,
}

impl Walk<'_> {
    /// Where the parser ends the body, `None` when it rejects the command.
    fn parsed_end(&mut self, body: &Body, place: Place) -> Ended {
        let comments = match place {
            Place::Word { quoted } => !quoted,
            Place::Construct { .. } => false,
            Place::Span => return Ok(Some(body.end)),
        };
        self.nest(|walk| walk.parse_group('(', ')', comments))
    }

    fn verdict(&mut self, body: &Body, place: Place, outside: bool) -> Result<bool, Spent> {
        let Some(parsed) = self.parsed_end(body, place)? else {
            return Ok(true);
        };
        if outside && parsed < body.end && rejects_line(&self.chars[parsed + 1..body.end]) {
            return Ok(true);
        }
        if self.joined && body.join_hazard {
            return Ok(false);
        }
        self.at = body.start;
        let Some(expanded) = self.nest(Walk::expand_group)? else {
            return Ok(false);
        };
        if parsed == body.end && expanded == body.end {
            return Ok(true);
        }
        let runs_known = expanded <= parsed || expanded == body.end;
        if matches!(place, Place::Word { quoted: false }) || !runs_known || parsed > body.end {
            return Ok(false);
        }
        let rest = &self.chars[parsed.min(expanded) + 1..body.end];
        let closes = matches!(place, Place::Construct { quoted: false })
            && rest.iter().any(|c| "'}])".contains(*c));
        Ok(!closes && plain_in_quotes(rest))
    }

    /// The next character, removing a backslash-newline before it when
    /// `join`.
    fn next(&mut self, join: bool) -> Result<Option<char>, Spent> {
        loop {
            self.steps = self.steps.checked_sub(1).ok_or(Spent)?;
            let Some(&c) = self.chars.get(self.at) else {
                return Ok(None);
            };
            if join && c == '\\' && self.chars.get(self.at + 1) == Some(&'\n') {
                self.at += 2;
                self.joined = true;
                continue;
            }
            self.at += 1;
            return Ok(Some(c));
        }
    }

    /// Whether the next character is `c`, which a caller then consumes.
    fn takes(&mut self, c: char) -> bool {
        let found = self.chars.get(self.at) == Some(&c);
        self.at += usize::from(found);
        found
    }

    fn nest<T>(&mut self, inner: impl FnOnce(&mut Self) -> Result<T, Spent>) -> Result<T, Spent> {
        if self.depth >= MAX_WALK_DEPTH {
            return Err(Spent);
        }
        self.depth += 1;
        let result = inner(self);
        self.depth -= 1;
        result
    }

    /// `parse_matched_pair` over a group after its `open`: the `(` of `$(`,
    /// where with `comments` a comment starts first or after a blank or
    /// newline, the `{` of `${`, which nests only at `${`, or the `[` of
    /// `$[`. bash 3.2 reads comments only in the `$(` the lexer reads
    /// outside quotes: one nested in a quote is read without them.
    fn parse_group(&mut self, open: char, close: char, comments: bool) -> Ended {
        let (mut count, mut prev, mut comment, mut dollar) = (1usize, None, false, false);
        while let Some(c) = self.next(true)? {
            if comment {
                comment = c != '\n';
            } else if comments && c == '#' && prev.is_none_or(|p| matches!(p, ' ' | '\t' | '\n')) {
                comment = true;
            } else if c == '\\' {
                prev = self.next(false)?;
                dollar = false;
                continue;
            } else if c == close {
                count -= 1;
                if count == 0 {
                    return Ok(Some(self.at - 1));
                }
            } else if c == open && (open != '{' || dollar) {
                count += 1;
            } else if !self.parse_quote(c, dollar)? {
                return Ok(None);
            }
            prev = Some(c);
            dollar = c == '$' && !comment;
        }
        Ok(None)
    }

    /// Step over the quote `c` opens, if it opens one; `$'..'` honours
    /// backslashes. Returns false when the text ran out inside it.
    fn parse_quote(&mut self, c: char, dollar: bool) -> Result<bool, Spent> {
        match c {
            '\'' => self.single(dollar),
            '"' | '`' => self.nest(|walk| walk.parse_quoted(c)),
            _ => Ok(true),
        }
    }

    /// A single-quoted string after its `'`.
    fn single(&mut self, escapes: bool) -> Result<bool, Spent> {
        while let Some(c) = self.next(false)? {
            match c {
                '\'' => return Ok(true),
                '\\' if escapes => {
                    self.next(false)?;
                }
                _ => {}
            }
        }
        Ok(false)
    }

    /// `parse_matched_pair` over double-quoted or backtick text after its
    /// opening `close`: a backslash escapes, and inside double quotes only
    /// a backtick, `$(`, `${` and `$[` nest. Inside backticks they are text.
    fn parse_quoted(&mut self, close: char) -> Result<bool, Spent> {
        let mut dollar = false;
        while let Some(c) = self.next(true)? {
            let closed = match c {
                '\\' => {
                    self.next(false)?;
                    true
                }
                _ if c == close => return Ok(true),
                _ if close == '`' => true,
                '`' => self.nest(|walk| walk.parse_quoted('`'))?,
                '(' if dollar => self
                    .nest(|walk| walk.parse_group('(', ')', false))?
                    .is_some(),
                '{' if dollar => self
                    .nest(|walk| walk.parse_group('{', '}', false))?
                    .is_some(),
                '[' if dollar => self
                    .nest(|walk| walk.parse_group('[', ']', false))?
                    .is_some(),
                _ => true,
            };
            if !closed {
                return Ok(false);
            }
            dollar = c == '$';
        }
        Ok(false)
    }

    /// `extract_delimited_string` over the text after a `$(` or `(`: a `#`
    /// after a blank or newline starts a comment, `(` and `$(` nest, and
    /// quotes and backticks are stepped over.
    fn expand_group(&mut self) -> Ended {
        let (mut prev, mut comment) = ('(', false);
        while let Some(c) = self.next(true)? {
            if comment {
                comment = c != '\n';
            } else if c == '#' && matches!(prev, ' ' | '\t' | '\n') {
                comment = true;
            } else if c == ')' {
                return Ok(Some(self.at - 1));
            } else if !self.expand_nested(c)? {
                return Ok(None);
            }
            prev = self.chars[self.at - 1];
        }
        Ok(None)
    }

    /// Step over what `c` opens in `extract_delimited_string`. Returns
    /// false when the text ran out inside it.
    fn expand_nested(&mut self, c: char) -> Result<bool, Spent> {
        match c {
            '\\' => self.next(false).map(|_| true),
            '(' => self.expand_subgroup(),
            '$' if self.takes('(') => self.expand_subgroup(),
            '`' => self.backticks(),
            '\'' => self.single(false),
            '"' => self.nest(Walk::expand_double),
            _ => Ok(true),
        }
    }

    fn expand_subgroup(&mut self) -> Result<bool, Spent> {
        Ok(self.nest(Walk::expand_group)?.is_some())
    }

    /// Backtick text up to the next unescaped backtick.
    fn backticks(&mut self) -> Result<bool, Spent> {
        while let Some(c) = self.next(true)? {
            match c {
                '\\' => {
                    self.next(false)?;
                }
                '`' => return Ok(true),
                _ => {}
            }
        }
        Ok(false)
    }

    /// `skip_double_quoted`: a backslash escapes, `$(` and `${` nest and a
    /// backtick runs to the next one.
    fn expand_double(&mut self) -> Result<bool, Spent> {
        while let Some(c) = self.next(true)? {
            let closed = match c {
                '"' => return Ok(true),
                '\\' => self.next(false).map(|_| true)?,
                '`' => self.backticks()?,
                '$' if self.takes('(') => self.expand_subgroup()?,
                '$' if self.takes('{') => self.nest(Walk::expand_brace)?,
                _ => true,
            };
            if !closed {
                return Ok(false);
            }
        }
        Ok(false)
    }

    /// `extract_dollar_brace_string` after a `${`: it nests at `${`.
    fn expand_brace(&mut self) -> Result<bool, Spent> {
        let mut open = 1usize;
        while let Some(c) = self.next(true)? {
            let closed = match c {
                '}' => {
                    open -= 1;
                    if open == 0 {
                        return Ok(true);
                    }
                    true
                }
                '$' if self.takes('{') => {
                    open += 1;
                    true
                }
                '(' => true,
                _ => self.expand_nested(c)?,
            };
            if !closed {
                return Ok(false);
            }
        }
        Ok(false)
    }
}

/// Whether bash, reading `text` as the rest of a command line outside any
/// construct, meets `;;` in plain words before anything that could change
/// how it reads the line: a syntax error, so it runs nothing of the line.
fn rejects_line(text: &[char]) -> bool {
    let plain = text.iter().position(|c| "\n'\"`\\$#<>()|&;".contains(*c));
    plain.is_some_and(|at| text[at..].starts_with(&[';', ';']))
}

/// Whether `text`, read inside a double-quoted string, neither ends the
/// string nor runs anything, and ends outside any construct. `$NAME` and
/// `${NAME}` expand without running anything.
fn plain_in_quotes(text: &[char]) -> bool {
    let mut at = 0;
    while let Some(&c) = text.get(at) {
        at += match (c, text.get(at + 1)) {
            ('"' | '`', _) | ('$', Some('(' | '[')) => return false,
            ('\\', _) => 2,
            ('$', Some('{')) => match braced_name(&text[at + 2..]) {
                Some(len) => len + 3,
                None => return false,
            },
            _ => 1,
        };
    }
    true
}

/// The length of the name in `NAME}` at the start of `text`.
fn braced_name(text: &[char]) -> Option<usize> {
    let len = text
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
        .count();
    (len > 0 && text.get(len) == Some(&'}')).then_some(len)
}
