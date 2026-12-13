//! The shell grammar the scanner tracks while it reads operators: which `)`
//! ends a `case` pattern rather than a subshell or a `$(..)`, which `(..)`
//! holds words rather than commands, and where bash reads a reserved word.
//!
//! A mismatch with bash in either direction can hide a command: a `case`
//! taken where bash reads a word lets a pattern `)` swallow the real end of
//! a substitution, and a `case` missed lets the pattern `)` end it early. So
//! the command position is kept the way bash keeps it (`reserved_word_acceptable`
//! in its parser), and a context that cannot be read one way only marks the
//! scan ambiguous, which `parse` refuses.

mod conditional;
mod hash;
mod position;

use super::scan::Scanner;
use super::Word;
use conditional::RegexOperand;
pub(super) use hash::Hash;
use position::{may_assign, Lead};

/// Where the scanner is inside one `case` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    /// After `case`, before `in`.
    Subject,
    /// Reading a pattern list, up to its `)`; `started` once a word, `(` or
    /// `|` of it was read, after which `esac` is a pattern word.
    Pattern { started: bool },
    /// Reading the commands of a branch, up to `;;`, `;&`, `;;&` or `esac`.
    Body,
}

/// What an open `(` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Paren {
    /// A subshell or a function definition's `()`.
    Commands,
    /// A process substitution `<(..)` or `>(..)`: commands, read as a word.
    Process,
    /// The words of an array assignment `a=(..)`.
    Array,
    /// An extended glob `@(..)`, `!(..)`, `*(..)`, `+(..)` or `?(..)`.
    Extglob,
    /// A `((..))` arithmetic command, or a parenthesis inside one.
    Arithmetic,
    /// A group or regex parenthesis inside `[[ .. ]]`.
    Conditional,
    /// A `!(..)` inside `[[ .. ]]`: a negated group with extglob off and a
    /// pattern with it on.
    NegationOrExtglob,
}

impl Paren {
    /// Whether the words inside are never commands.
    fn holds_words(self) -> bool {
        !matches!(self, Paren::Commands | Paren::Process)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    Case(Case),
    Paren(Paren),
    /// Inside `[[ .. ]]`, outside any parenthesis of it.
    Conditional,
}

/// The open frames, innermost last, and whether the next word sits where
/// bash reads a reserved word.
#[derive(Debug)]
pub(super) struct Syntax {
    frames: Vec<Frame>,
    command: bool,
    /// A command name may stand at the next word: only assignments and
    /// redirections came before it in this command.
    name: bool,
    /// The next word is the target of a redirection.
    target: bool,
    lead: Option<Lead>,
    /// What the last `)` read closed; `None` for one that closed no
    /// parenthesis, such as a `case` pattern's. Read only for a `#` glued
    /// to that `)`. A newline clears it: a comment may end in `)\`, where
    /// bash joins no lines, and that `)` must not stand for an earlier one.
    closed: Option<Paren>,
    regex: RegexOperand,
    /// For each process substitution open, innermost last: whether a
    /// command name may stand after the word it is, as `name` would be.
    process_names: Vec<bool>,
    /// The word bash is reading goes on into the next token: the last word
    /// read is glued to a process substitution, or one just closed.
    in_word: bool,
    /// The current `case` pattern list opened with a `(`.
    pattern_paren: bool,
    /// bash 3.2 may have ended a process substitution before this scanner.
    pub(super) process_skewed: bool,
    /// Text read two ways, depending on context the scanner cannot settle.
    pub(super) ambiguous: bool,
    /// An extended glob stands where a command name may.
    pub(super) extglob_command: bool,
}

impl Default for Syntax {
    fn default() -> Self {
        Syntax {
            frames: Vec::new(),
            command: true,
            name: false,
            target: false,
            lead: None,
            closed: None,
            regex: RegexOperand::default(),
            process_names: Vec::new(),
            in_word: false,
            pattern_paren: false,
            process_skewed: false,
            ambiguous: false,
            extglob_command: false,
        }
    }
}

impl Syntax {
    fn top(&self) -> Option<Frame> {
        self.frames.last().copied()
    }

    /// Inside text whose words are never commands.
    pub(super) fn in_words(&self) -> bool {
        match self.top() {
            Some(Frame::Paren(paren)) => paren.holds_words(),
            Some(Frame::Conditional) => true,
            _ => false,
        }
    }

    /// Directly inside a `[[ .. ]]` or one of its groups.
    fn in_conditional(&self) -> bool {
        matches!(
            self.top(),
            Some(Frame::Conditional | Frame::Paren(Paren::Conditional))
        )
    }

    /// Reading a `case` pattern: a `(` opens it and a `)` ends it.
    pub(super) fn in_pattern(&self) -> bool {
        matches!(self.top(), Some(Frame::Case(Case::Pattern { .. })))
    }

    fn pattern_started(&self) -> bool {
        self.top() == Some(Frame::Case(Case::Pattern { started: true }))
    }

    /// A word, `(` or `|` of the current pattern list was read.
    pub(super) fn start_pattern(&mut self) {
        if let Some(frame @ Frame::Case(Case::Pattern { .. })) = self.frames.last_mut() {
            *frame = Frame::Case(Case::Pattern { started: true });
        }
    }

    fn begin_pattern(&mut self) {
        self.pattern_paren = false;
        if let Some(frame @ Frame::Case(_)) = self.frames.last_mut() {
            *frame = Frame::Case(Case::Pattern { started: false });
        }
    }

    /// A `(` opening the current pattern list was read.
    pub(super) fn open_pattern(&mut self) {
        self.pattern_paren = true;
        self.start_pattern();
    }

    /// The `)` that ends a pattern was read: the branch body follows. bash
    /// 3.2 finds the end of a process substitution counting every `)`, so
    /// inside one a pattern `)` without its `(` may end the substitution
    /// before this scanner does.
    pub(super) fn end_pattern(&mut self) {
        if let Some(frame @ Frame::Case(_)) = self.frames.last_mut() {
            *frame = Frame::Case(Case::Body);
        }
        self.process_skewed |= self.processes() > 0 && !std::mem::take(&mut self.pattern_paren);
        self.closed = None;
        self.lead = None;
        self.command = true;
    }

    /// An operator other than `(` or `)`, or a newline, was read. After a
    /// control operator a command name follows; after a redirection its
    /// target does, and bash reads no reserved word after either (`>f [[`
    /// runs a program `[[`), though a command name may still follow the
    /// target. `;;`, `;&` and `;;&` end a branch. `process` marks a `<` or
    /// `>` that opens a process substitution, a word `open` reads.
    pub(super) fn operator(&mut self, op: &str, control: bool, process: bool) {
        self.lead = None;
        let conditional = self.in_conditional();
        self.ambiguous |= self.regex.operator(op, conditional, process);
        if process {
            return;
        }
        self.in_word = false;
        let name = self.name_may_stand();
        self.command = control && !self.in_words();
        self.name = !control && name && !self.in_words();
        self.target = !control;
        if op == "\n" {
            self.closed = None;
        }
        if self.in_pattern() && op == "|" {
            self.start_pattern();
        } else if matches!(op, ";;" | ";&" | ";;&") && self.top() == Some(Frame::Case(Case::Body)) {
            self.begin_pattern();
        }
    }

    /// A `(` holding `paren` was read.
    pub(super) fn open(&mut self, paren: Paren) {
        if paren == Paren::Process {
            self.open_process();
        }
        self.frames.push(Frame::Paren(paren));
        self.regex.open(paren);
        self.lead = None;
        self.in_word = false;
        // An array's words are read without touching `name`, which its
        // `)` hands on to the word after it (`a=(1) @(x)`).
        self.name &= paren == Paren::Array;
        self.command = !paren.holds_words();
    }

    /// A process substitution is a word. Where it is a redirection's
    /// target (`> >(cat) @(x)`) a command name may still stand after it;
    /// as the command name or an argument it leaves no room for one. Glued
    /// to a word (`X=1<(:)`) it continues that word, which already decided.
    fn open_process(&mut self) {
        let after = if self.in_word {
            self.name
        } else {
            (self.name || self.command) && self.target
        };
        self.process_names.push(after);
        self.target = false;
    }

    /// A `)` that ends no `case` pattern was read. bash reads a reserved
    /// word after the `)` of a subshell or a `((..))`, never after one that
    /// ends a word. A `)` while a `case` or `[[` is open is a syntax error
    /// bash may read differently, so it marks the scan ambiguous.
    pub(super) fn close(&mut self) {
        self.lead = None;
        self.closed = None;
        let reserved = match self.top() {
            Some(Frame::Paren(paren)) => {
                self.frames.pop();
                self.closed = Some(paren);
                matches!(paren, Paren::Commands | Paren::Arithmetic)
            }
            Some(_) => {
                self.ambiguous = true;
                true
            }
            None => true,
        };
        self.regex.close(self.closed);
        self.in_word = self.closed == Some(Paren::Process);
        if self.in_word {
            self.name = self.process_names.pop().unwrap_or(false);
            self.target = false;
        } else {
            self.name &= self.closed == Some(Paren::Array);
        }
        self.command = reserved && !self.in_words();
    }

    /// The process substitutions open.
    pub(super) fn processes(&self) -> usize {
        self.process_names.len()
    }

    /// Inside a parenthesis group of the operand of `=~`.
    pub(super) fn in_regex_group(&self) -> bool {
        self.regex.in_group()
    }

    /// An unquoted blank was read: it ends the operand of `=~`.
    pub(super) fn blank(&mut self) {
        self.in_word = false;
        self.regex.blank();
    }

    /// Whether every frame opened in this text was closed.
    pub(super) fn closed(&self) -> bool {
        self.frames.is_empty()
    }

    /// Track one scanned word: the keywords it opens or closes, and whether
    /// the word after it is in command position. A quoted word, or one that
    /// expands (`$(:)case`, `` `:`case ``), is never a reserved word or an
    /// operator, and neither is one `continued` by a process substitution
    /// glued to its end (`]]<(:)`, `!<(:)`), which bash reads as one word,
    /// or one glued to the end of a process substitution, whose `)` already
    /// moved the command position on.
    pub(super) fn word(&mut self, word: &Word, continued: bool) {
        let after_process = std::mem::replace(&mut self.in_word, continued);
        let at_command = std::mem::replace(&mut self.command, false);
        let target = std::mem::replace(&mut self.target, false);
        let lead = self.lead.take();
        let plain = (!word.quoted && !word.expands && !continued && !after_process)
            .then_some(word.value.as_str());
        let conditional = self.in_conditional();
        let continues = self.regex.word(plain, conditional);
        match self.top() {
            Some(Frame::Conditional) => {
                if plain == Some("]]") && !continues {
                    self.regex.end();
                    self.frames.pop();
                    self.command = !self.in_words();
                }
                return;
            }
            Some(Frame::Paren(paren)) if paren.holds_words() => return,
            Some(Frame::Case(Case::Subject)) => {
                if plain == Some("in") {
                    self.begin_pattern();
                }
                return;
            }
            Some(Frame::Case(Case::Pattern { started })) => {
                if plain == Some("esac") && !started {
                    self.esac();
                } else {
                    self.start_pattern();
                }
                return;
            }
            _ if after_process => return,
            _ => {}
        }
        let at_name = std::mem::replace(&mut self.name, false) || at_command;
        self.name = at_name && (target || may_assign(word));
        let reserved = at_command && plain.is_some_and(|value| self.keyword(value));
        if !reserved {
            self.follow(lead, plain);
        }
    }

    fn esac(&mut self) {
        self.frames.pop();
        self.command = !self.in_words();
    }
}

impl Scanner<'_> {
    /// Whether a `)` here ends a `case` pattern. In `esac)` at the start of
    /// a pattern list the `)` comes after the `case` ended, so it is the
    /// shell's own; in `(esac)` or `a|esac)` the `esac` is a pattern.
    pub(super) fn closes_pattern(&self) -> bool {
        self.syntax.in_pattern() && (self.syntax.pattern_started() || !self.building("esac"))
    }

    /// Whether the word in progress is the plain word `keyword`.
    fn building(&self, keyword: &str) -> bool {
        self.word
            .as_ref()
            .is_some_and(|(_, word)| !word.quoted && !word.expands && word.value == keyword)
    }
}
