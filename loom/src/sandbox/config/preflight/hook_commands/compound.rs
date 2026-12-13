//! Where the first compound construct of a command list starts, and whether one
//! can run code again after the shell has moved.

use super::session_cwd::Join;
use super::walk::{names_function, PREFIX_WORDS};
use crate::parser::shell_lex::{simple_commands, SimpleCommand, Token};

/// Words that make a `cd` at or after them unreliable: the command after them is
/// conditional or deferred, `!` passes `&&` only when the `cd` failed, a `{`
/// group may sit right of `&&`, and `time` is a program to some shells.
const COMPOUND_WORDS: [&str; 10] = [
    "if", "while", "until", "for", "case", "select", "function", "!", "{", "time",
];

#[derive(Clone, Copy)]
pub(super) struct Compound {
    /// The first step at or inside a compound construct.
    pub step: usize,
    /// A loop or function body moves the shell, so code in it that reads as
    /// running before the move can run after it.
    pub moves_again: bool,
}

impl Compound {
    pub(super) fn first(tokens: &[Token], steps: &[(Join, SimpleCommand<'_>)]) -> Option<Self> {
        let punctuated = tokens
            .iter()
            .position(|token| matches!(token, Token::Control("(" | ")" | ";;")))
            .map(|at| simple_commands(&tokens[..at]).len());
        let worded = steps.iter().position(|(_, command)| {
            let first = command.words.first();
            first.is_some_and(|word| COMPOUND_WORDS.contains(&word.value.as_str()))
        });
        let step = punctuated.into_iter().chain(worded).min()?;
        let tail = steps.get(step..).unwrap_or_default();
        let defines_function = tokens
            .windows(2)
            .any(|pair| matches!(pair, [Token::Control("("), Token::Control(")")]));
        let repeats = defines_function || tail.iter().any(|(_, command)| repeats(command));
        let moves_again = repeats && tail.iter().any(|(_, command)| moves(command));
        Some(Self { step, moves_again })
    }
}

/// The program's position, after reserved words, a function's name and
/// assignments.
fn program_at(command: &SimpleCommand<'_>) -> usize {
    let mut at = 0;
    while let Some(word) = command.words.get(at) {
        if !PREFIX_WORDS.contains(&word.value.as_str()) && word.assignment_name().is_none() {
            break;
        }
        at += 1 + usize::from(names_function(&command.words, at));
    }
    at
}

/// Whether this step opens a loop or a function.
fn repeats(command: &SimpleCommand<'_>) -> bool {
    command
        .words
        .iter()
        .take(program_at(command) + 1)
        .any(|word| {
            matches!(
                word.value.as_str(),
                "while" | "until" | "for" | "select" | "function"
            )
        })
}

/// Whether this step can move the shell. A name anywhere counts, since
/// `function f { cd x` is one command.
fn moves(command: &SimpleCommand<'_>) -> bool {
    let named = command.words.iter().any(|word| {
        matches!(
            word.value.as_str(),
            "cd" | "pushd" | "popd" | "source" | "eval"
        )
    });
    named
        || command
            .words
            .get(program_at(command))
            .is_some_and(|word| word.value == ".")
}
