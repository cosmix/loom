//! What a `#` starting a word does: a comment, or text where bash reads
//! it inside a word, a regex operand or arithmetic.

use super::{Frame, Paren, Syntax};

/// What a `#` that starts a word does here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::parser::shell_lex) enum Hash {
    Comment,
    Literal,
}

impl Syntax {
    /// What a `#` starting a word does inside the innermost frame, directly
    /// `after` the character before it. Inside the operand of `=~` it is
    /// regex text. One glued to the `)` ending a word (`>(:)#`, `a=(1)#`)
    /// continues that word; inside or glued to a `!(..)` in `[[ .. ]]`
    /// bash reads it as text with extglob on and as a comment with it off,
    /// so the scan is ambiguous.
    ///
    /// bash 3.2 finds the end of a process substitution reading a `#` as a
    /// comment only after a blank or newline or as its first character, and
    /// in one opened in a regex group never; it then runs the body reading
    /// the `#` as a comment. The two readings run the same commands only for
    /// a `#` directly inside the substitution whose text up to its `)` or
    /// the line's end is `plain`, holding nothing the scanner reads as a
    /// quote, expansion or operator: that `#` is text, any other ambiguous.
    pub(in crate::parser::shell_lex) fn hash(&mut self, after: Option<char>, plain: bool) -> Hash {
        if let Some((hash, uncertain)) = self.regex.hash() {
            self.ambiguous |= uncertain;
            return hash;
        }
        let hash = self.frame_hash(after);
        if self.regex.in_group_process() || (hash == Hash::Comment && !self.process_comment(after))
        {
            self.ambiguous |= !plain || self.top() != Some(Frame::Paren(Paren::Process));
            return Hash::Literal;
        }
        hash
    }

    /// Whether bash 3.2, finding the end of the process substitutions open
    /// here, reads a `#` directly `after` this character as a comment. It
    /// reads the outermost one's text whole, so the `(` of a nested one is
    /// no start of a body.
    fn process_comment(&self, after: Option<char>) -> bool {
        let first = self.processes() == 1
            && after == Some('(')
            && self.top() == Some(Frame::Paren(Paren::Process));
        self.processes() == 0 || first || matches!(after, Some(' ' | '\t' | '\n'))
    }

    /// What a `#` starting a word does in the innermost frame.
    fn frame_hash(&mut self, after: Option<char>) -> Hash {
        let glued = match after {
            Some(')') => self.closed,
            _ => None,
        };
        match (glued, self.top()) {
            (Some(Paren::NegationOrExtglob), _)
            | (_, Some(Frame::Paren(Paren::NegationOrExtglob))) => {
                self.ambiguous = true;
                Hash::Literal
            }
            (Some(Paren::Process | Paren::Array | Paren::Extglob), _) => Hash::Literal,
            (_, Some(Frame::Paren(Paren::Arithmetic | Paren::Extglob))) => Hash::Literal,
            _ => Hash::Comment,
        }
    }
}
