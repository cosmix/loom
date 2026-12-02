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
        let len = self.chars.len();
        let ahead: String = self.chars[self.pos..(self.pos + 3).min(len)]
            .iter()
            .collect();
        let (text, control) = OPERATORS
            .iter()
            .copied()
            .find(|(op, _)| ahead.starts_with(op))
            .unwrap_or((";", true));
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
        // A heredoc opened where bash reads `<<` as text (`[[ x =~ (a<<E) ]]`,
        // `@(a<<E)`) would hide the lines after it as its body.
        self.syntax.ambiguous |= matches!(text, "<<" | "<<-") && self.syntax.in_words();
        match text {
            _ if case_pattern => self.syntax.end_pattern(),
            // `open_paren` records what the `(` opens once its token is out.
            "(" => self.parens += 1,
            ")" => {
                self.parens = self.parens.saturating_sub(1);
                self.syntax.close();
            }
            _ => self.syntax.operator(text, control),
        }
        self.pos += text.len();
        self.push_tok(Tok::Op(OpTok {
            text,
            control,
            fd,
            glued,
            heredoc: None,
            case_pattern,
        }));
    }
}

/// Whether `word` is the file-descriptor number of a redirection, as in `2>`.
fn is_fd_number(word: &Word) -> bool {
    !word.quoted && !word.expands && word.value.bytes().all(|b| b.is_ascii_digit())
}
