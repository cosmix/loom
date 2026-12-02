//! The character scanner behind `super::lex` and `super::parse`: quoting,
//! escapes, expansions, substitutions, comments and heredoc bodies.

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
    /// Text bash reads one of two ways the scanner cannot tell apart.
    pub ambiguous: bool,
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
    /// Heredocs whose bodies start after the next newline.
    pub(super) pending: Vec<usize>,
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
        }
    }

    pub(super) fn run(&mut self) {
        while let Some(&c) = self.chars.get(self.pos) {
            match c {
                // A carriage return is word text to bash, never a blank.
                ' ' | '\t' => {
                    self.finish_word();
                    self.pos += 1;
                }
                '\n' => self.newline(),
                '#' if self.word.is_none() => self.hash(),
                '\'' => self.single_quoted(),
                '"' => self.double_quoted(),
                '\\' => self.escaped(),
                '$' => self.dollar(false),
                '`' => self.backtick(),
                '(' if self.syntax.in_pattern() && self.word.is_none() => {
                    self.syntax.start_pattern();
                    self.pos += 1;
                }
                ')' if self.closes_pattern() => self.operator(),
                ')' if self.subst.is_some() && self.parens == 0 => {
                    self.finish_word();
                    self.settle();
                    return;
                }
                '<' | '>' if self.pos < self.arith_end => self.literal(c),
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
    }

    /// A newline ends a command. Inside words (`[[ x =~ (a\nb) ]]`) bash
    /// reads it as part of the construct, so heredoc bodies pending here
    /// would start at a line bash does not agree on.
    fn newline(&mut self) {
        self.finish_word();
        self.syntax.ambiguous |= self.syntax.in_words() && !self.pending.is_empty();
        self.syntax.operator("\n", true);
        self.push_tok(Tok::Newline);
        self.pos += 1;
        self.heredoc_bodies();
    }

    /// A `#` starting a word: a comment, except where bash reads text.
    fn hash(&mut self) {
        // Bash removes line continuations first, so look past them.
        let mut end = self.pos;
        while end >= 2 && self.chars[end - 2..end] == ['\\', '\n'] {
            end -= 2;
        }
        let after = end.checked_sub(1).map(|at| self.chars[at]);
        match self.syntax.hash(after) {
            Hash::Comment => self.skip_comment(),
            Hash::Literal => self.literal('#'),
            Hash::Ambiguous => {
                self.syntax.ambiguous = true;
                self.literal('#');
            }
        }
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
                self.pending.push(index);
            }
        }
        self.syntax.word(&word);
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
        while let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            if c == '\'' {
                return;
            }
            self.out.literal_dollar |= c == '$';
            self.word().value.push(c);
        }
        self.out.unterminated = true;
    }

    /// `$'..'`: a backslash escapes the next character, so `$'\''` is one quote.
    pub(super) fn ansi_c_quoted(&mut self) {
        self.word().quoted = true;
        self.pos += 2;
        while let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            match c {
                '\'' => return,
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
                '`' => self.backtick(),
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
    }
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
