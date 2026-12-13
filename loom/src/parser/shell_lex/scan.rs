//! The character scanner behind `super::lex` and `super::parse`: quoting,
//! escapes, expansions, substitutions, comments and heredoc bodies.

use super::backquote::Backquote;
use super::expand::probe_budget;
use super::syntax::{Hash, Syntax};
use super::{Heredoc, ParseError, Word};

/// Deepest `$(..)` nesting scanned as a script. A deeper substitution is
/// skipped as balanced text and the scan reports `too_deep`, so adversarial
/// input cannot exhaust the stack.
pub(super) const MAX_NESTING: usize = 32;

/// One operator as scanned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OpTok {
    pub text: &'static str,
    /// A control operator, as opposed to a redirection.
    pub control: bool,
    /// The descriptor digits written directly before a redirection (`2>`).
    pub fd: Option<u32>,
    /// The operator directly follows a word character.
    pub glued: bool,
    /// The index into `Scan::heredocs` of the heredoc a `<<`/`<<-` opens.
    pub heredoc: Option<usize>,
    /// The `)` ending a `case` pattern, which closes no subshell.
    pub case_pattern: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Tok {
    Word(Word),
    Op(OpTok),
    Newline,
}

/// The scanner's output.
#[derive(Debug, Default)]
pub(super) struct Scan {
    pub toks: Vec<Tok>,
    pub heredocs: Vec<Heredoc>,
    /// Input ended inside a quote, a backtick or a substitution.
    pub unterminated: bool,
    /// Substitutions nested deeper than `MAX_NESTING`.
    pub too_deep: bool,
    /// The text holds a `$` bash keeps literal.
    pub literal_dollar: bool,
    /// The arithmetic probes spent the scan's work budget.
    pub too_large: bool,
    /// An extended glob stands where a command name may: bash reads it
    /// one way with extglob on and another with it off.
    pub extglob_command: bool,
    /// Text bash reads one of two ways the scanner cannot tell apart.
    pub ambiguous: bool,
    /// The text holds a comment or heredoc body that removing its
    /// backslash-newlines may read differently.
    pub join_hazard: bool,
}

impl Scan {
    /// Why `parse` refuses this scan, if it does.
    pub(super) fn error(&self) -> Option<ParseError> {
        if self.unterminated {
            Some(ParseError::Unterminated)
        } else if self.too_deep {
            Some(ParseError::SpliceTooDeep)
        } else if self.too_large {
            Some(ParseError::TooLarge)
        } else if self.extglob_command {
            Some(ParseError::ExtglobCommand)
        } else {
            self.ambiguous.then_some(ParseError::Ambiguous)
        }
    }
}

/// Scan a whole script.
pub(super) fn scan(chars: &[char]) -> Scan {
    let mut scanner = Scanner::new(chars, 0, None, false);
    scanner.probe_steps = probe_budget(chars.len());
    scanner.run();
    scanner.out
}

pub(super) struct Scanner<'a> {
    pub(super) chars: &'a [char],
    pub(super) pos: usize,
    pub(super) out: Scan,
    /// The word being built and the position it started at.
    pub(super) word: Option<(usize, Word)>,
    /// Heredocs whose bodies start after the next newline, each with the
    /// number of process substitutions open where it was opened.
    pub(super) pending: Vec<(usize, usize)>,
    /// `Some(nesting)` while scanning a `$(..)` body: stop at an unmatched `)`.
    pub(super) subst: Option<usize>,
    /// `(` operators not yet closed in this body.
    pub(super) parens: usize,
    /// Only the end of the text matters, as for a `$(..)` body found while
    /// scanning its holder: word text and substitution bodies are not
    /// copied. Each body is scanned again as its own script by `parse`, and
    /// copying it at every enclosing level would cost nesting times length.
    pub(super) skim: bool,
    pub(super) syntax: Syntax,
    /// The end of the `((..))` arithmetic command being scanned, if any.
    pub(super) arith_end: usize,
    /// Characters the arithmetic probes may still walk in this scan, shared
    /// with the `$(..)` bodies scanned inside it.
    pub(super) probe_steps: usize,
    /// Where the last `plain_comment` check stopped, and its answer.
    plain_line: (usize, bool),
}

impl<'a> Scanner<'a> {
    pub(super) fn new(chars: &'a [char], pos: usize, subst: Option<usize>, skim: bool) -> Self {
        Scanner {
            chars,
            pos,
            out: Scan::default(),
            word: None,
            pending: Vec::new(),
            subst,
            parens: 0,
            skim,
            syntax: Syntax::default(),
            arith_end: 0,
            probe_steps: 0,
            plain_line: (0, false),
        }
    }

    pub(super) fn run(&mut self) {
        while let Some(&c) = self.chars.get(self.pos) {
            match c {
                // A carriage return is word text to bash, never a blank.
                ' ' | '\t' => {
                    self.finish_word();
                    self.syntax.blank();
                    self.pos += 1;
                }
                '\n' => self.newline(),
                '#' if self.word.is_none() => self.hash(),
                '\'' => self.single_quoted(),
                '"' => self.double_quoted(),
                '\\' => self.escaped(),
                '$' => self.dollar(false),
                '`' => self.backtick(Backquote::Bare),
                '(' if self.syntax.in_pattern() && self.word.is_none() => {
                    self.syntax.open_pattern();
                    self.pos += 1;
                }
                ')' if self.closes_pattern() => self.operator(),
                ')' if self.subst.is_some() && self.parens == 0 => {
                    self.finish_word();
                    self.settle();
                    return;
                }
                // A shift or comparison, or regex text: never a redirection.
                // A `<(` or `>(` in a regex group is a process substitution.
                '<' | '>'
                    if self.pos < self.arith_end
                        || (self.syntax.in_regex_group()
                            && self.joined_char(self.pos + 1) != Some('(')) =>
                {
                    self.literal(c)
                }
                '(' => self.open_paren(),
                '|' | '&' | ';' | ')' | '<' | '>' => self.operator(),
                _ => self.literal(c),
            }
        }
        self.finish_word();
        if self.subst.is_some() {
            self.out.unterminated = true;
        }
        self.settle();
    }

    /// Carry the grammar's verdict into the scan. A `$(..)` body that ends
    /// with a `case` or `[[` still open is a syntax error bash reads its own way.
    fn settle(&mut self) {
        self.syntax.ambiguous |= self.subst.is_some() && !self.syntax.closed();
        self.out.ambiguous |= self.syntax.ambiguous;
        self.out.extglob_command |= self.syntax.extglob_command;
    }

    /// A newline ends a command. Inside words (`[[ x =~ (a\nb) ]]`) bash
    /// reads it as part of the construct, so heredoc bodies pending here
    /// would start at a line bash does not agree on.
    fn newline(&mut self) {
        self.finish_word();
        self.syntax.ambiguous |=
            self.syntax.in_words() && !self.pending.is_empty() || self.newline_splits_process();
        self.syntax.operator("\n", true, false);
        self.push_tok(Tok::Newline);
        self.pos += 1;
        self.heredoc_bodies();
    }

    /// The position of the character bash reads next from `at`: past the
    /// backslash-newline pairs, which it removes before reading tokens, so
    /// `&\<newline>&` is `&&` and `<\<newline>(` opens a substitution.
    pub(super) fn joined(&self, mut at: usize) -> usize {
        while self.chars.get(at..at + 2) == Some(&['\\', '\n']) {
            at += 2;
        }
        at
    }

    /// The character bash reads next from `at`, past backslash-newlines.
    pub(super) fn joined_char(&self, at: usize) -> Option<char> {
        self.chars.get(self.joined(at)).copied()
    }

    /// The character bash read before `at`, past backslash-newlines.
    pub(super) fn char_before(&self, mut at: usize) -> Option<char> {
        while at >= 2 && self.chars[at - 2..at] == ['\\', '\n'] {
            at -= 2;
        }
        at.checked_sub(1).map(|at| self.chars[at])
    }

    /// A `#` starting a word: a comment, except where bash reads text.
    fn hash(&mut self) {
        let after = self.char_before(self.pos);
        let plain = self.syntax.processes() > 0 && self.plain_comment();
        match self.syntax.hash(after, plain) {
            Hash::Comment => self.skip_comment(),
            Hash::Literal => self.literal('#'),
        }
    }

    /// Whether the text from here to the next `)` or the end of the line
    /// holds no quote, escape, expansion or other operator. The answer
    /// holds for every position before the character the check stopped
    /// at, so it is kept: a line of many `#` is walked once.
    fn plain_comment(&mut self) -> bool {
        let (stop, plain) = self.plain_line;
        if self.pos < stop {
            return plain;
        }
        let rest = &self.chars[self.pos..];
        let special = |c: &char| "\n)'\"\\$`(<>;|&".contains(*c);
        let stop = rest
            .iter()
            .position(special)
            .map_or(self.chars.len(), |at| self.pos + at);
        let plain = self
            .chars
            .get(stop)
            .is_none_or(|&c| matches!(c, '\n' | ')'));
        self.plain_line = (stop, plain);
        plain
    }

    fn literal(&mut self, c: char) {
        self.word().value.push(c);
        self.pos += 1;
    }

    /// The word in progress, started at the current position if there is none.
    pub(super) fn word(&mut self) -> &mut Word {
        let pos = self.pos;
        &mut self.word.get_or_insert_with(|| (pos, Word::default())).1
    }

    pub(super) fn slice(&self, start: usize, end: usize) -> String {
        let len = self.chars.len();
        self.chars[start.min(len)..end.min(len)].iter().collect()
    }

    pub(super) fn finish_word(&mut self) {
        let Some((start, mut word)) = self.word.take() else {
            return;
        };
        if !self.skim {
            word.raw = self.slice(start, self.pos);
        }
        if let Some(Tok::Op(op)) = self.out.toks.last_mut() {
            if matches!(op.text, "<<" | "<<-") && op.heredoc.is_none() {
                // bash ends the body at the delimiter's literal text, which
                // the word's value does not keep for a substitution.
                self.out.ambiguous |= word.expands;
                let index = self.out.heredocs.len();
                self.out.heredocs.push(Heredoc {
                    delimiter: word.value.clone(),
                    quoted: word.quoted,
                    strip_tabs: op.text == "<<-",
                    body: String::new(),
                });
                op.heredoc = Some(index);
                self.pend_heredoc(index);
            }
        }
        let continued = matches!(self.chars.get(self.pos), Some('<' | '>'))
            && self.joined_char(self.pos + 1) == Some('(');
        self.syntax.word(&word, continued);
        self.push_tok(Tok::Word(word));
    }

    /// Emit a token. A skimming scan keeps only the last one, which the
    /// heredoc and keyword tracking read.
    pub(super) fn push_tok(&mut self, tok: Tok) {
        if self.skim {
            self.out.toks.clear();
        }
        self.out.toks.push(tok);
    }

    fn single_quoted(&mut self) {
        self.word().quoted = true;
        self.pos += 1;
        let from = self.pos;
        while let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            if c == '\'' {
                return self.arithmetic_quoted(from);
            }
            self.out.literal_dollar |= c == '$';
            self.word().value.push(c);
        }
        self.out.unterminated = true;
    }

    pub(super) fn double_quoted(&mut self) {
        self.word().quoted = true;
        self.pos += 1;
        while let Some(&c) = self.chars.get(self.pos) {
            match c {
                '"' => {
                    self.pos += 1;
                    return;
                }
                '\\' => match self.chars.get(self.pos + 1).copied() {
                    Some(next @ ('$' | '`' | '"' | '\\')) => {
                        self.out.literal_dollar |= next == '$';
                        self.word().value.push(next);
                        self.pos += 2;
                    }
                    Some('\n') => self.pos += 2,
                    _ => {
                        self.word().value.push('\\');
                        self.pos += 1;
                    }
                },
                '$' => self.dollar(true),
                '`' => self.backtick(Backquote::Quoted),
                _ => {
                    self.word().value.push(c);
                    self.pos += 1;
                }
            }
        }
        self.out.unterminated = true;
    }

    fn escaped(&mut self) {
        match self.chars.get(self.pos + 1).copied() {
            Some('\n') => {}
            Some(next) => {
                self.out.literal_dollar |= next == '$';
                let word = self.word();
                word.quoted = true;
                word.value.push(next);
            }
            None => self.word().value.push('\\'),
        }
        self.pos += 2;
    }

    fn skip_comment(&mut self) {
        while self.chars.get(self.pos).is_some_and(|&c| c != '\n') {
            self.pos += 1;
        }
        // bash 3.2 joins the next line to the comment, even after `\\`: in a
        // `<(..)` always, in a `$(..)` where `bash32_substitution` says it matters.
        let joins = self.pos < self.chars.len() && self.chars[self.pos - 1] == '\\';
        self.out.join_hazard |= joins;
        self.out.ambiguous |= joins && self.syntax.processes() > 0;
    }
}
