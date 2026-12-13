//! Backquoted command substitutions: the body bash takes from between the
//! backquotes, which is then parsed as its own script.

use super::scan::Scanner;

/// Where a backquote stands, which decides what bash does with a `\"` in its
/// body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Backquote {
    /// Outside double quotes: the backslash stays.
    Bare,
    /// Directly in a double-quoted string: bash removes the backslash.
    Quoted,
    /// In `${..}` or arithmetic with double quotes around or inside it: bash
    /// 3.2 removes the backslash in some such places and keeps it in others,
    /// so a body holding `\"` is refused.
    Mixed,
}

impl Scanner<'_> {
    pub(super) fn backtick(&mut self, place: Backquote) {
        self.word().expands = true;
        self.pos += 1;
        let mut body = String::new();
        while let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            match c {
                '`' => {
                    self.word().substitutions.push(body);
                    return;
                }
                // Inside backticks a backslash quotes `\`, `` ` ``, `$` and,
                // in double quotes, `"`. bash drops it with a following
                // newline as it reads the text, before it sees the quotes and
                // comments inside.
                '\\' => match self.chars.get(self.pos).copied() {
                    Some(next @ ('\\' | '`' | '$')) => {
                        body.push(next);
                        self.pos += 1;
                    }
                    Some('"') if place == Backquote::Quoted => {
                        body.push('"');
                        self.pos += 1;
                    }
                    Some('\n') => self.pos += 1,
                    next => {
                        self.out.ambiguous |= next == Some('"') && place == Backquote::Mixed;
                        body.push('\\');
                    }
                },
                _ => body.push(c),
            }
        }
        self.out.unterminated = true;
        self.word().substitutions.push(body);
    }
}
