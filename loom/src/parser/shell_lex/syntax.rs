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

use super::scan::{Scanner, Tok};
use super::Word;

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

/// A word that changes where the next word stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lead {
    /// `time`: a `-p` or `--` keeps the command position.
    Time,
    /// `time -p`: a `--` keeps it.
    TimeOpt,
    /// `coproc`, `function`: the word after the next one is in it.
    Name,
    /// `for`, `select`: after the variable name, `do` is a reserved word.
    ForName,
    ForDo,
}

/// What a `#` that starts a word does here.
pub(super) enum Hash {
    Comment,
    Literal,
    /// bash reads it as a comment or as text depending on what the `(`
    /// before it opened (`[[ ( -n #x ) ]]` against `[[ x =~ (a #) ]]`).
    Ambiguous,
}

/// The open frames, innermost last, and whether the next word sits where
/// bash reads a reserved word.
#[derive(Debug)]
pub(super) struct Syntax {
    frames: Vec<Frame>,
    command: bool,
    lead: Option<Lead>,
    /// What the last `)` read closed; `None` for one that closed no
    /// parenthesis, such as a `case` pattern's. Read only for a `#` glued
    /// to that `)`. A newline clears it: a comment may end in `)\`, where
    /// bash joins no lines, and that `)` must not stand for an earlier one.
    closed: Option<Paren>,
    /// Text read two ways, depending on context the scanner cannot settle.
    pub(super) ambiguous: bool,
}

impl Default for Syntax {
    fn default() -> Self {
        Syntax {
            frames: Vec::new(),
            command: true,
            lead: None,
            closed: None,
            ambiguous: false,
        }
    }
}

/// Reserved words after which bash reads the next word as a reserved word
/// too, when they themselves were read as reserved words.
const LEADING_KEYWORDS: &[&str] = &[
    "then", "do", "else", "elif", "if", "while", "until", "!", "{", "}", "fi", "done",
];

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
        if let Some(frame @ Frame::Case(_)) = self.frames.last_mut() {
            *frame = Frame::Case(Case::Pattern { started: false });
        }
    }

    /// The `)` that ends a pattern was read: the branch body follows.
    pub(super) fn end_pattern(&mut self) {
        if let Some(frame @ Frame::Case(_)) = self.frames.last_mut() {
            *frame = Frame::Case(Case::Body);
        }
        self.closed = None;
        self.lead = None;
        self.command = true;
    }

    /// An operator other than `(` or `)`, or a newline, was read. After a
    /// control operator a command name follows; after a redirection its
    /// target does, and bash reads no reserved word after either (`>f [[`
    /// runs a program `[[`). `;;`, `;&` and `;;&` end a branch.
    pub(super) fn operator(&mut self, op: &str, control: bool) {
        self.lead = None;
        self.command = control && !self.in_words();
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
        self.frames.push(Frame::Paren(paren));
        self.lead = None;
        self.command = !paren.holds_words();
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
        self.command = reserved && !self.in_words();
    }

    /// What a `#` starting a word does inside the innermost frame, directly
    /// `after` the character before it. One glued to the `)` ending a word
    /// (`>(:)#`, `a=(1)#`) continues that word. Glued to the `)` of a `[[`
    /// parenthesis or a `|` inside `[[`, bash reads it as regex text after
    /// `=~` and as a comment elsewhere.
    pub(super) fn hash(&self, after: Option<char>) -> Hash {
        let glued = match after {
            Some(')') => self.closed,
            _ => None,
        };
        let in_conditional = self.top() == Some(Frame::Conditional);
        match (glued, self.top()) {
            (Some(Paren::Process | Paren::Array | Paren::Extglob), _) => Hash::Literal,
            (Some(Paren::Conditional), _) => Hash::Ambiguous,
            _ if in_conditional && after == Some('|') => Hash::Ambiguous,
            (_, Some(Frame::Paren(Paren::Arithmetic | Paren::Extglob))) => Hash::Literal,
            (_, Some(Frame::Paren(Paren::Conditional))) => Hash::Ambiguous,
            _ => Hash::Comment,
        }
    }

    /// Whether every frame opened in this text was closed.
    pub(super) fn closed(&self) -> bool {
        self.frames.is_empty()
    }

    /// Track one scanned word: the keywords it opens or closes, and whether
    /// the word after it is in command position. A quoted word, or one that
    /// expands (`$(:)case`, `` `:`case ``), is never a reserved word.
    pub(super) fn word(&mut self, word: &Word) {
        let at_command = std::mem::replace(&mut self.command, false);
        let lead = self.lead.take();
        let plain = (!word.quoted && !word.expands).then_some(word.value.as_str());
        match self.top() {
            Some(Frame::Conditional) => {
                if plain == Some("]]") {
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
            _ => {}
        }
        let reserved = at_command && plain.is_some_and(|value| self.keyword(value));
        if !reserved {
            self.follow(lead, plain);
        }
    }

    /// A word in command position: whether bash reads it as a reserved word.
    fn keyword(&mut self, value: &str) -> bool {
        match value {
            "[[" => self.frames.push(Frame::Conditional),
            "case" => self.frames.push(Frame::Case(Case::Subject)),
            "esac" if self.top() == Some(Frame::Case(Case::Body)) => self.esac(),
            "time" => self.lead_on(Lead::Time),
            // `coproc case ..` and `coproc NAME case ..` both run the `case`.
            "coproc" => self.lead_on(Lead::Name),
            "function" => self.lead = Some(Lead::Name),
            "for" | "select" => self.lead = Some(Lead::ForName),
            _ if LEADING_KEYWORDS.contains(&value) => self.command = true,
            _ => return false,
        }
        true
    }

    /// A reserved word after which bash reads another, leading `lead`.
    fn lead_on(&mut self, lead: Lead) {
        self.command = true;
        self.lead = Some(lead);
    }

    /// A word that is not a reserved word, after `lead`.
    fn follow(&mut self, lead: Option<Lead>, plain: Option<&str>) {
        match (lead, plain) {
            (Some(Lead::Time), Some("-p")) => {
                self.command = true;
                self.lead = Some(Lead::TimeOpt);
            }
            (Some(Lead::Time | Lead::TimeOpt), Some("--")) | (Some(Lead::Name), _) => {
                self.command = true
            }
            (Some(Lead::ForName), _) => self.lead = Some(Lead::ForDo),
            (Some(Lead::ForDo), Some("do")) => self.command = true,
            _ => {}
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

    /// What the `(` at the current position opens, judged before the word
    /// it may be glued to is finished. A `(` glued to `<` or `>` starts a
    /// process substitution, even inside `[[ .. ]]`; otherwise inside words
    /// every `(` holds words. One glued to `a=` opens an array, one glued to
    /// `@`, `!`, `*`, `+` or `?` an extended glob. Where a function name
    /// may stand (`!(..)`, `@()`, `function @()`) that glob reads as a
    /// reserved word or function name with extglob off and as a pattern
    /// with it on, so it is ambiguous.
    pub(super) fn paren_kind(&mut self) -> Paren {
        if self.word.is_none() && self.after_redirection() {
            return Paren::Process;
        }
        match self.syntax.top() {
            Some(Frame::Conditional | Frame::Paren(Paren::Conditional)) => {
                return Paren::Conditional
            }
            Some(Frame::Paren(paren)) if paren.holds_words() => return paren,
            _ => {}
        }
        let Some((_, word)) = &self.word else {
            return Paren::Commands;
        };
        match word.value.chars().last() {
            Some('=') => Paren::Array,
            Some('@' | '!' | '*' | '+' | '?') => {
                self.syntax.ambiguous |=
                    self.syntax.command || self.syntax.lead == Some(Lead::Name);
                Paren::Extglob
            }
            _ => Paren::Commands,
        }
    }

    /// Whether the previous token is a redirection operator ending right
    /// at the current position, as in `<(`.
    fn after_redirection(&self) -> bool {
        let adjacent = self.pos > 0 && matches!(self.chars[self.pos - 1], '<' | '>');
        adjacent && matches!(self.out.toks.last(), Some(Tok::Op(op)) if !op.control)
    }
}
