//! Where the next word stands in a simple command: where bash reads a
//! reserved word, and where a command name may stand.

use super::super::Word;
use super::{Case, Frame, Syntax};

/// A word that changes where the next word stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lead {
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

/// Reserved words after which bash reads the next word as a reserved word
/// too, when they themselves were read as reserved words.
const LEADING_KEYWORDS: &[&str] = &[
    "then", "do", "else", "elif", "if", "while", "until", "!", "{", "}", "fi", "done",
];

impl Syntax {
    /// Where a command name may stand: an extended glob there is refused.
    pub(in crate::parser::shell_lex) fn name_may_stand(&self) -> bool {
        self.command || self.name || self.lead == Some(Lead::Name)
    }

    /// A word in command position: whether bash reads it as a reserved word.
    pub(super) fn keyword(&mut self, value: &str) -> bool {
        match value {
            "[[" => {
                self.frames.push(Frame::Conditional);
                self.regex.begin();
            }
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
    pub(super) fn follow(&mut self, lead: Option<Lead>, plain: Option<&str>) {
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
}

/// Whether bash may read `word` as an assignment: `NAME=`, `NAME+=`,
/// `NAME[i]=`. Its value stands in for the text, which a skimming scan does
/// not keep. Any word with a `=` after a leading letter or `_` passes: one
/// taken for an assignment wrongly only refuses an extended glob after it.
pub(super) fn may_assign(word: &Word) -> bool {
    word.value.contains('=')
        && word
            .value
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}
