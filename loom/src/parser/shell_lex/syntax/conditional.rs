//! The words of a `[[ .. ]]` expression as bash reads them, and the right
//! operand of `=~`, which bash reads as one regular expression word.
//!
//! The scanner splits a word at a `(` or `)` and at `<` and `>`, but bash
//! reads `a<(:)b`, `<(:)]]`, `@(x)y` and `a|]]` after `=~` as one word. A
//! word the scanner reads straight after such a piece continues the word
//! bash is reading: it neither counts toward the term nor closes the `[[`.

use super::super::scan::{Scanner, Tok};
use super::{Frame, Hash, Paren};

/// Where the next word stands in one term of a `[[ .. ]]` expression, as
/// bash's `cond_term` reads it: `!` and a `(` start a new term, a unary
/// operator takes one operand, and a binary operator is the second word.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Term {
    /// Before the first word of a term.
    #[default]
    Start,
    /// After a unary operator such as `-n`: its operand follows.
    Unary,
    /// After `-v` or `-R`, unary operators in bash 4.2 and 4.3 on but
    /// plain words in bash 3.2, where a binary operator follows them.
    MaybeUnary,
    /// After the left operand: the binary operator follows.
    Left,
    /// Past the operator.
    Rest,
}

/// Unary operators in every bash since 3.2, by their letter after `-`.
const UNARY: &str = "abcdefghknoprstuwxzGLNOS";

/// Unary operators only from bash 4.2 (`-v`) and 4.3 (`-R`) on.
const NEWER_UNARY: &str = "vR";

/// Where the scanner stands against the words of `[[ .. ]]` and the
/// operand of `=~`.
///
/// When `=~` is the binary operator of a term, bash reads the next word as
/// a regular expression. That word starts at the first non-blank
/// character; until then the operand is only armed, and a `#` starts a
/// comment as anywhere else in `[[ .. ]]`. Once it started, `|` is word
/// text and every `(` opens a group whose blanks, newlines and operators
/// belong to the word, so a `#` that starts a scanner word inside the
/// operand is regex text. A `<(` or `>(` inside it is a process
/// substitution, which bash runs. The operand ends at a blank or newline
/// outside its own groups, at any other operator outside them, at a `)`
/// that closes no group of its own, and when the `[[` closes.
///
/// A `=~` after `-v` or `-R` is the operator in bash 3.2 and the operand of
/// a unary test in newer bash: that operand is `uncertain`.
///
/// A process substitution saves the whole state, since a `[[` may open
/// inside it, and restores it when it closes.
#[derive(Debug, Default)]
pub(super) struct RegexOperand {
    /// The previous plain word directly inside the `[[` was the operator
    /// `=~` and no character of its operand was read yet.
    armed: bool,
    /// The scanner is inside the operand.
    inside: bool,
    /// The operand's parenthesis groups still open.
    depth: usize,
    /// bash reads the `=~` before the operand as an operator or as text,
    /// depending on its version.
    uncertain: bool,
    term: Term,
    /// A word read now continues the word bash is reading: the last token
    /// was a word, or the `)` of a substitution or glob ending one.
    glue: bool,
    /// Inside a process substitution opened in a group of the operand,
    /// whose extent bash 3.2 finds reading a `#` as text.
    group_process: bool,
    /// The states of enclosing text, each saved when a process
    /// substitution inside it opened.
    saved: Vec<RegexOperand>,
}

impl RegexOperand {
    /// Whether the text at the scanner belongs to the operand of `=~`.
    pub(super) fn reading(&self) -> bool {
        self.armed || self.inside
    }

    /// Whether the scanner is inside a parenthesis group of the operand,
    /// where bash reads `<` and `>` as regex text.
    pub(super) fn in_group(&self) -> bool {
        self.inside && self.depth > 0
    }

    /// Inside a process substitution opened in a group of the operand.
    pub(super) fn in_group_process(&self) -> bool {
        self.group_process
    }

    /// What a `#` starting a word does here, if the operand decides it,
    /// and whether bash may read it the other way.
    pub(super) fn hash(&self) -> Option<(Hash, bool)> {
        if self.inside {
            Some((Hash::Literal, self.uncertain))
        } else if self.armed {
            Some((Hash::Comment, false))
        } else {
            None
        }
    }

    /// A `[[` opened.
    pub(super) fn begin(&mut self) {
        self.end();
        self.term = Term::Start;
        self.glue = false;
    }

    /// A word was read, `conditional` when directly inside a `[[` or one
    /// of its groups. Returns whether it continues the word bash is
    /// reading, so it is no `]]`.
    pub(super) fn word(&mut self, plain: Option<&str>, conditional: bool) -> bool {
        if self.reading() {
            let continues = self.inside;
            self.start();
            return continues;
        }
        if !conditional {
            return false;
        }
        let continues = std::mem::replace(&mut self.glue, true);
        if !continues {
            self.term = self.next_term(plain);
        }
        continues
    }

    /// The term after the word `plain`, arming the operand after `=~`.
    fn next_term(&mut self, plain: Option<&str>) -> Term {
        let unary = plain
            .and_then(|word| word.strip_prefix('-'))
            .filter(|letter| letter.len() == 1);
        match (self.term, plain) {
            (Term::Start, Some("!")) => Term::Start,
            (Term::Start, _) => match unary {
                Some(letter) if UNARY.contains(letter) => Term::Unary,
                Some(letter) if NEWER_UNARY.contains(letter) => Term::MaybeUnary,
                _ => Term::Left,
            },
            (Term::Left | Term::MaybeUnary, Some("=~")) => {
                self.armed = true;
                self.uncertain = self.term == Term::MaybeUnary;
                Term::Rest
            }
            _ => Term::Rest,
        }
    }

    /// A `(` opening `paren` was read.
    pub(super) fn open(&mut self, paren: Paren) {
        if paren == Paren::Process {
            self.enter_process();
            return;
        }
        if self.reading() {
            self.start();
            self.depth += 1;
            return;
        }
        // An extended glob's `(` continues the word before it, and its `)`
        // sets `glue` again.
        self.glue = false;
        if paren == Paren::Conditional {
            self.term = Term::Start;
        }
    }

    /// A `)` closing `paren` was read: it closes a group of the operand,
    /// ends a word bash goes on reading, or ends the operand.
    pub(super) fn close(&mut self, paren: Option<Paren>) {
        if paren == Some(Paren::Process) {
            self.leave_process();
            return;
        }
        if self.in_group() {
            self.depth -= 1;
            return;
        }
        self.end();
        self.glue = false;
        match paren {
            Some(Paren::Conditional) => self.term = Term::Rest,
            Some(Paren::Extglob) => self.glue = true,
            // With extglob on, `!(x)` at the start of a term is its left
            // operand; with it off, any word after its `)` is a syntax error.
            Some(Paren::NegationOrExtglob) => {
                self.glue = true;
                if self.term == Term::Start {
                    self.term = Term::Left;
                }
            }
            _ => {}
        }
    }

    fn enter_process(&mut self) {
        let mut outer = std::mem::take(self);
        self.saved = std::mem::take(&mut outer.saved);
        self.group_process = outer.in_group() || outer.group_process;
        self.saved.push(outer);
    }

    /// The `)` of a process substitution: the text around it continues,
    /// and so does the word bash is reading.
    fn leave_process(&mut self) {
        let mut saved = std::mem::take(&mut self.saved);
        *self = saved.pop().unwrap_or_default();
        self.saved = saved;
        self.glue = !self.inside;
    }

    /// An operator other than `(` or `)`, or a newline, was read,
    /// `conditional` when directly inside a `[[` or one of its groups, and
    /// `process` when it opens a process substitution. Inside a group of
    /// the operand it is word text; outside one only a `|`, `||` or a
    /// process substitution is. Elsewhere `&&` and `||` start a term, a
    /// newline is skipped, a process substitution glued to a word continues
    /// it and any other operator stands where a word would.
    ///
    /// Returns whether bash reads the operator two ways: a `||` starting an
    /// `uncertain` operand is regex text to bash 3.2 and, after the unary
    /// `-v =~` of newer bash, the operator starting the next term.
    pub(super) fn operator(&mut self, op: &str, conditional: bool, process: bool) -> bool {
        if self.reading() {
            if self.depth > 0 {
                return false;
            }
            if process || matches!(op, "|" | "||") {
                let ambiguous = op == "||" && self.uncertain;
                self.start();
                return ambiguous;
            }
            self.end();
        }
        let glued = std::mem::replace(&mut self.glue, false);
        match op {
            _ if !conditional => {}
            "&&" | "||" => self.term = Term::Start,
            "\n" => {}
            _ if process && glued => {}
            _ => self.term = self.next_term(None),
        }
        false
    }

    /// An unquoted blank was read after the word before it was finished.
    pub(super) fn blank(&mut self) {
        self.glue = false;
        if self.inside && self.depth == 0 {
            self.end();
        }
    }

    /// The operand ended, or the `[[` closed.
    pub(super) fn end(&mut self) {
        self.armed = false;
        self.inside = false;
        self.depth = 0;
        self.uncertain = false;
    }

    fn start(&mut self) {
        self.armed = false;
        self.inside = true;
    }
}

impl Scanner<'_> {
    /// What the `(` at the current position opens, judged before the word
    /// it may be glued to is finished. A `(` glued to `<` or `>` starts a
    /// process substitution, even inside `[[ .. ]]` and inside the operand
    /// of `=~`, where bash runs it too. Inside that operand every other
    /// `(` is a regex group. Elsewhere inside words every `(` holds words.
    /// One glued to `a=` opens an array, one glued to `@`, `!`, `*`, `+`
    /// or `?` an extended glob. Where a command name may stand (`!(..)`,
    /// `X=1 @()`, `function @()`) that glob reads as a reserved word or
    /// name with extglob off and as a pattern with it on, which `parse`
    /// refuses with its own error.
    pub(in crate::parser::shell_lex) fn paren_kind(&mut self) -> Paren {
        if self.word.is_none() && self.after_redirection() {
            return Paren::Process;
        }
        if self.syntax.regex.reading() {
            return Paren::Conditional;
        }
        let glued = self.word.as_ref().map(|(_, word)| word.value.as_str());
        let last = glued.and_then(|value| value.chars().last());
        let extglob = matches!(last, Some('@' | '!' | '*' | '+' | '?'));
        match self.syntax.top() {
            Some(Frame::Conditional | Frame::Paren(Paren::Conditional)) => {
                return match glued {
                    Some("!") => Paren::NegationOrExtglob,
                    _ if extglob => Paren::Extglob,
                    _ => Paren::Conditional,
                };
            }
            Some(Frame::Paren(paren)) if paren.holds_words() => return paren,
            _ => {}
        }
        match last {
            Some('=') => Paren::Array,
            _ if extglob => {
                self.syntax.extglob_command |= self.syntax.name_may_stand();
                Paren::Extglob
            }
            _ => Paren::Commands,
        }
    }

    /// Whether the previous token is a redirection operator ending right
    /// at the current position, as in `<(` or `<\<newline>(`.
    fn after_redirection(&self) -> bool {
        let adjacent = matches!(self.char_before(self.pos), Some('<' | '>'));
        adjacent && matches!(self.out.toks.last(), Some(Tok::Op(op)) if !op.control)
    }
}
