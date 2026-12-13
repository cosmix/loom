//! Shell command lexing shared by the criterion hazard lints, the base-tree
//! evaluator and the built-in hook guards.
//!
//! A lexer, not a shell: it splits a command into words and operators the way
//! `sh` does, removes quotes, and records what each word would expand or
//! substitute without doing either. Quoted text stays data, so an operator
//! inside a quoted `rg` pattern (`rg -q "a || true" src`) is part of a word.
//!
//! Two views share one scanner (`scan`): `lex` returns the flat token
//! stream with comments and heredoc bodies dropped, and `parse` returns
//! commands with their redirects, terminators, nesting depth, heredoc bodies
//! and enclosing groups, with `$(..)`, backtick, `sh -c` and `env -S` scripts
//! parsed in turn.

mod backquote;
#[cfg(test)]
mod backquote_tests;
mod bash32;
#[cfg(test)]
mod bash32_tests;
#[cfg(test)]
mod bash_differential_tests;
mod command;
#[cfg(test)]
mod conditional_tests;
#[cfg(test)]
mod continuation_tests;
mod expand;
#[cfg(test)]
mod grammar_tests;
mod groups;
mod heredoc;
#[cfg(test)]
mod nesting_tests;
mod ops;
mod parse;
mod quoted;
#[cfg(test)]
mod quoted_tests;
mod scan;
mod splice;
mod syntax;
#[cfg(test)]
mod tests;

pub(crate) use command::{Command, Heredoc, Redirect, Terminator};
pub(crate) use parse::{parse, ParseError, Parsed};

use scan::Tok;

/// A word after quote removal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Word {
    /// The word as written, quotes included.
    pub raw: String,
    /// The word with quotes and escapes removed. Parameter expansions stay
    /// verbatim (`${TMPDIR:-/tmp}`); command substitutions are left out and
    /// kept in `substitutions` instead. `$'..'` and `$".."` lose their `$`.
    pub value: String,
    /// Whether any part of the word was quoted or escaped.
    pub quoted: bool,
    /// Whether the word holds a `$` or backtick outside single quotes.
    pub expands: bool,
    /// Bodies of the `$(...)` and backtick command substitutions in the word.
    pub substitutions: Vec<String>,
}

impl Word {
    /// The variable name when this word is a `NAME=value` assignment.
    pub(crate) fn assignment_name(&self) -> Option<&str> {
        let (name, _) = self.raw.split_once('=')?;
        let mut chars = name.chars();
        let starts_well = chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        let valid = starts_well && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        valid.then_some(name)
    }

    /// The command name this word invokes: its value without a directory.
    pub(crate) fn command_name(&self) -> &str {
        self.value.rsplit('/').next().unwrap_or(&self.value)
    }

    /// Whether the value holds no whitespace: a path, flag or assignment
    /// rather than prose carried as one quoted argument.
    pub(crate) fn is_plain(&self) -> bool {
        !self
            .value
            .chars()
            .any(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    Word(Word),
    /// `|`, `||`, `&&`, `;`, `;;`, `&`, `|&`, `(` or `)`; a newline lexes as `;`.
    Control(&'static str),
    /// A redirection operator; a leading file-descriptor number is dropped.
    Redirect(&'static str),
}

/// One simple command: its words in order, and its redirection targets.
#[derive(Debug, Default)]
pub(crate) struct SimpleCommand<'a> {
    pub words: Vec<&'a Word>,
    pub redirect_targets: Vec<&'a Word>,
}

/// Lex `command` into words and operators.
pub(crate) fn lex(command: &str) -> Vec<Token> {
    let chars: Vec<char> = command.chars().collect();
    scan::scan(&chars)
        .toks
        .into_iter()
        .map(|tok| match tok {
            Tok::Word(word) => Token::Word(word),
            Tok::Newline => Token::Control(";"),
            Tok::Op(op) if op.control => Token::Control(op.text),
            Tok::Op(op) => Token::Redirect(op.text),
        })
        .collect()
}

/// Split a token stream at its control operators into simple commands.
pub(crate) fn simple_commands(tokens: &[Token]) -> Vec<SimpleCommand<'_>> {
    let mut commands = vec![SimpleCommand::default()];
    let mut expect_target = false;
    for token in tokens {
        match token {
            Token::Control(_) => {
                commands.push(SimpleCommand::default());
                expect_target = false;
            }
            Token::Redirect(_) => expect_target = true,
            Token::Word(word) => {
                if let Some(current) = commands.last_mut() {
                    if std::mem::take(&mut expect_target) {
                        current.redirect_targets.push(word);
                    } else {
                        current.words.push(word);
                    }
                }
            }
        }
    }
    commands.retain(|c| !c.words.is_empty() || !c.redirect_targets.is_empty());
    commands
}
