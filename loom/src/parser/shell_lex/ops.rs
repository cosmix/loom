//! Shell operators: control operators and redirections.

use super::scan::{OpTok, Scanner, Tok};
use super::Word;

/// Operators, longest first so a prefix never shadows a longer match; the
/// flag marks control operators as opposed to redirections.
const OPERATORS: [(&str, bool); 23] = [
    (";;&", true),
    ("&>>", false),
    ("<<<", false),
    ("<<-", false),
    ("||", true),
    ("|&", true),
    ("&&", true),
    (";;", true),
    (";&", true),
    (">>", false),
    ("<<", false),
    (">&", false),
    ("<&", false),
    ("&>", false),
    ("<>", false),
    (">|", false),
    ("|", true),
    ("&", true),
    (";", true),
    ("(", true),
    (")", true),
    ("<", false),
    (">", false),
];

impl Scanner<'_> {
    /// Scan the operator at the current position. A redirection takes the
    /// unquoted digits written directly before it as its descriptor.
    pub(super) fn operator(&mut self) {
        let (ahead, ends) = self.operator_chars();
        let (text, control) = OPERATORS
            .iter()
            .copied()
            .find(|(op, _)| ahead.starts_with(op))
            .unwrap_or((";", true));
        let end = ends
            .get(text.len() - 1)
            .copied()
            .unwrap_or(self.chars.len());
        let glued = self.word.is_some();
        let mut fd = None;
        match self.word.take() {
            Some((_, word)) if !control && is_fd_number(&word) => fd = word.value.parse().ok(),
            word => {
                self.word = word;
                self.finish_word();
            }
        }
        let case_pattern = text == ")" && self.syntax.in_pattern();
        // A heredoc opened where bash reads `<<` as text (`@(a<<E)`) would
        // hide the lines after it as its body.
        self.syntax.ambiguous |= matches!(text, "<<" | "<<-") && self.syntax.in_words();
        let process = matches!(text, "<" | ">") && self.joined_char(end) == Some('(');
        match text {
            _ if case_pattern => self.syntax.end_pattern(),
            // `open_paren` records what the `(` opens once its token is out.
            "(" => self.parens += 1,
            ")" => {
                self.parens = self.parens.saturating_sub(1);
                let open = self.syntax.processes();
                self.syntax.close();
                self.syntax.ambiguous |=
                    self.syntax.processes() < open && self.process_holds_pending(open);
            }
            _ => self.syntax.operator(text, control, process),
        }
        self.pos = end;
        self.push_tok(Tok::Op(OpTok {
            text,
            control,
            fd,
            glued,
            heredoc: None,
            case_pattern,
        }));
    }

    /// The first three characters bash reads from the current position,
    /// each with the position after it: bash joins an operator split by
    /// backslash-newlines (`;\<newline>;`), so they are skipped between
    /// characters, though never after the last.
    fn operator_chars(&self) -> (String, Vec<usize>) {
        let mut ahead = String::new();
        let mut ends = Vec::with_capacity(3);
        let mut at = self.pos;
        while let Some(&c) = self.chars.get(at).filter(|_| ends.len() < 3) {
            ahead.push(c);
            ends.push(at + 1);
            at = self.joined(at + 1);
        }
        (ahead, ends)
    }
}

/// Whether `word` is the file-descriptor number of a redirection, as in `2>`.
fn is_fd_number(word: &Word) -> bool {
    !word.quoted && !word.expands && word.value.bytes().all(|b| b.is_ascii_digit())
}
