//! Commands from a script: `parse` and what it returns.

use std::fmt;

use super::groups::{assign_groups, Subshell};
use super::scan::{scan, OpTok, Scan, Tok};
use super::{Command, Heredoc, Redirect, Terminator, Word};

/// `sh -c` and `env -S` scripts parsed inside one another at most this deep.
const MAX_SPLICE_LEVELS: u8 = 2;
/// The longest `sh -c` or `env -S` script parsed.
const MAX_SPLICE_BYTES: usize = 16384;
/// Nesting depth past which a script is refused rather than recursed into.
/// It bounds `(..)` subshells as well as nested scripts: each level adds a
/// command `depth` and a group entry to every command below it, and the
/// depth is a `u8` that must not saturate into a wrong answer.
const MAX_DEPTH: u8 = 64;
/// The most commands one parse returns, nested scripts included. Guards
/// read every command, some of them against its neighbours, and an
/// allocation failure aborts the process (fail open), so a payload past
/// this is refused as unparsed instead. Real tool calls stay far below it.
const MAX_COMMANDS: usize = 16384;
/// The most script text one parse scans, summed over the top-level script
/// and every substitution and `sh -c` script parsed in turn. Each nested
/// script is scanned again as its own text, so 32 nested `$(..)` around a
/// megabyte would scan 32 megabytes; eight times the 1 MiB payload cap
/// leaves room for a large heredoc a few substitutions deep.
const MAX_SCANNED_BYTES: usize = 8 << 20;
const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh"];

/// Why a command could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParseError {
    /// Input ended inside a quote, a backtick or a substitution.
    Unterminated,
    /// `sh -c` scripts (or substitutions) nest deeper than the parser follows.
    SpliceTooDeep,
    /// An `sh -c` script is longer than the parser follows.
    SpliceTooLong,
    /// Groups or subshells nest deeper than the parser follows.
    NestedTooDeep,
    /// The script holds more commands, more nested script text, or more
    /// arithmetic to probe than the parser follows.
    TooLarge,
    /// Text bash reads two ways depending on context (see `syntax.rs`).
    Ambiguous,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ParseError::Unterminated => "unterminated quote or substitution",
            ParseError::SpliceTooDeep => "sh -c scripts or substitutions nested too deeply",
            ParseError::SpliceTooLong => "sh -c script longer than 16384 bytes",
            ParseError::NestedTooDeep => "groups or subshells nested too deeply",
            ParseError::TooLarge => "more than 16384 commands or 8 MiB of nested scripts, or arithmetic too costly to probe",
            ParseError::Ambiguous => "shell syntax that reads two ways depending on context",
        })
    }
}

impl std::error::Error for ParseError {}

/// A parsed script: every command, nested ones following the command that
/// holds them, in source order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub commands: Vec<Command>,
    /// The script holds a `$` bash keeps literal (inside single quotes, after
    /// a backslash, or followed by no name).
    pub literal_dollar: bool,
}

impl Parsed {
    /// Whether some whitespace-free word of any command satisfies `pred`.
    pub(crate) fn has_plain_word(&self, pred: impl Fn(&str) -> bool) -> bool {
        self.commands
            .iter()
            .flat_map(|c| {
                c.words
                    .iter()
                    .chain(c.redirects.iter().filter_map(|r| r.target.as_ref()))
            })
            .any(|word| word.is_plain() && pred(&word.value))
    }

    /// The indices of the commands joined to `commands[index]` by pipes at
    /// its depth, `index` included, in source order; nested commands between
    /// them are excluded.
    pub(crate) fn pipeline(&self, index: usize) -> Vec<usize> {
        let Some(depth) = self.commands.get(index).map(|c| c.depth) else {
            return Vec::new();
        };
        let mut members = vec![index];
        let mut i = index;
        while let Some(prev) = self.sibling_before(i, depth) {
            if !self.commands[prev].terminator.is_pipe() {
                break;
            }
            members.insert(0, prev);
            i = prev;
        }
        let mut last = index;
        while self.commands[last].terminator.is_pipe() {
            let Some(next) = self.sibling_after(last, depth) else {
                break;
            };
            members.push(next);
            last = next;
        }
        members
    }

    fn sibling_before(&self, index: usize, depth: u8) -> Option<usize> {
        let i = (0..index)
            .rev()
            .find(|&i| self.commands[i].depth <= depth)?;
        (self.commands[i].depth == depth).then_some(i)
    }

    fn sibling_after(&self, index: usize, depth: u8) -> Option<usize> {
        let i = (index + 1..self.commands.len()).find(|&i| self.commands[i].depth <= depth)?;
        (self.commands[i].depth == depth).then_some(i)
    }
}

/// Parse `src` into commands.
pub(crate) fn parse(src: &str) -> Result<Parsed, ParseError> {
    let mut builder = Builder::default();
    builder.script(src, 0, 0)?;
    assign_groups(&mut builder.commands, &builder.scopes, &builder.subshells)?;
    Ok(Parsed {
        commands: builder.commands,
        literal_dollar: builder.literal_dollar,
    })
}

#[derive(Default)]
struct Builder {
    commands: Vec<Command>,
    /// Script text scanned so far, nested scripts included.
    scanned_bytes: usize,
    /// The script each command came from, parallel to `commands`: groups
    /// never span two scripts.
    scopes: Vec<usize>,
    next_scope: usize,
    subshells: Vec<Subshell>,
    literal_dollar: bool,
}

/// The command being collected.
#[derive(Default)]
struct Draft {
    words: Vec<Word>,
    redirects: Vec<Redirect>,
    heredocs: Vec<Heredoc>,
    /// Substitution bodies in source order, each with the count of words
    /// up to and including the word that holds it.
    substitutions: Vec<(usize, String)>,
    expect_target: bool,
    /// A `)` just closed the subshell whose body starts at this command
    /// index: this draft is its closer, which takes the redirects and the
    /// separator after the `)`.
    closes: Option<usize>,
}

impl Draft {
    fn is_empty(&self) -> bool {
        self.words.is_empty() && self.redirects.is_empty()
    }

    /// Whether a closer ending with `terminator` changes where the
    /// subshell's output goes.
    fn carries_output(&self, terminator: Terminator) -> bool {
        !self.is_empty() || terminator.is_pipe() || terminator == Terminator::Background
    }

    fn word(&mut self, word: Word) {
        let target = std::mem::take(&mut self.expect_target)
            .then(|| self.redirects.last_mut())
            .flatten();
        let bodies = word.substitutions.clone();
        match target {
            Some(redirect) => redirect.target = Some(word),
            None => self.words.push(word),
        }
        let held_by = self.words.len();
        self.substitutions
            .extend(bodies.into_iter().map(|body| (held_by, body)));
    }

    fn redirect(&mut self, op: &OpTok, heredoc: Option<Heredoc>) {
        self.redirects.push(Redirect {
            op: op.text,
            fd: op.fd,
            target: None,
            glued: op.glued,
        });
        self.heredocs.extend(heredoc);
        self.expect_target = true;
    }
}

impl Builder {
    /// Scan one script, refusing it past the depth and size limits.
    fn checked_scan(&mut self, src: &str, depth: u8) -> Result<Scan, ParseError> {
        if depth > MAX_DEPTH {
            return Err(ParseError::SpliceTooDeep);
        }
        self.scanned_bytes += src.len();
        if self.scanned_bytes > MAX_SCANNED_BYTES {
            return Err(ParseError::TooLarge);
        }
        let chars: Vec<char> = src.chars().collect();
        let scanned = scan(&chars);
        drop(chars);
        scanned.error().map_or(Ok(scanned), Err)
    }

    fn script(&mut self, src: &str, depth: u8, splices: u8) -> Result<(), ParseError> {
        let scanned = self.checked_scan(src, depth)?;
        self.literal_dollar |= scanned.literal_dollar;
        let scope = self.next_scope;
        self.next_scope += 1;
        let mut heredocs: Vec<Option<Heredoc>> = scanned.heredocs.into_iter().map(Some).collect();
        let mut draft = Draft::default();
        // Where the body of each open subshell starts.
        let mut open: Vec<usize> = Vec::new();
        let level = |open: &Vec<usize>| Level {
            depth: depth.saturating_add(u8::try_from(open.len()).unwrap_or(u8::MAX)),
            scope,
            splices,
        };
        for tok in scanned.toks {
            let at = level(&open);
            match tok {
                Tok::Word(word) => draft.word(word),
                Tok::Newline => self.finish(&mut draft, Terminator::Newline, at)?,
                Tok::Op(op) if op.control => {
                    let (terminator, paren) = control(&op, !open.is_empty());
                    self.finish(&mut draft, terminator, at)?;
                    match paren {
                        Paren::Open if at.depth >= MAX_DEPTH => {
                            return Err(ParseError::NestedTooDeep)
                        }
                        Paren::Open => open.push(self.commands.len()),
                        Paren::Close => draft.closes = open.pop(),
                        Paren::None => {}
                    }
                }
                Tok::Op(op) => {
                    let heredoc = op.heredoc.and_then(|i| heredocs.get_mut(i)?.take());
                    draft.redirect(&op, heredoc);
                }
            }
        }
        self.finish(&mut draft, Terminator::End, level(&open))
    }

    /// Emit the draft as a command, then the scripts it holds.
    fn finish(
        &mut self,
        draft: &mut Draft,
        terminator: Terminator,
        at: Level,
    ) -> Result<(), ParseError> {
        if draft.is_empty() && draft.closes.is_none() {
            draft.substitutions.clear();
            return Ok(());
        }
        if self.commands.len() >= MAX_COMMANDS {
            return Err(ParseError::TooLarge);
        }
        let draft = std::mem::take(draft);
        if let Some(start) = draft.closes {
            self.subshells.push(Subshell {
                scope: at.scope,
                start,
                closer: self.commands.len(),
                kept: draft.carries_output(terminator),
            });
        }
        let command = Command {
            words: draft.words,
            redirects: draft.redirects,
            terminator,
            depth: at.depth,
            heredocs: draft.heredocs,
            groups: Vec::new(),
            nested: 0,
        };
        let payloads = splice_payloads(&command);
        let index = self.commands.len();
        self.commands.push(command);
        self.scopes.push(at.scope);
        self.nested(draft.substitutions, payloads, at)?;
        self.commands[index].nested = self.commands.len() - index - 1;
        Ok(())
    }

    /// The substitutions and scripts a command holds, one level deeper, in
    /// source order: a script follows the substitutions of the words up to
    /// its own.
    fn nested(
        &mut self,
        substitutions: Vec<(usize, String)>,
        payloads: Vec<(usize, String)>,
        at: Level,
    ) -> Result<(), ParseError> {
        let inner = at.depth.saturating_add(1);
        let mut substitutions = substitutions.into_iter().peekable();
        for (index, script) in payloads {
            while let Some((_, body)) = substitutions.next_if(|(held_by, _)| *held_by <= index + 1)
            {
                self.script(&body, inner, at.splices)?;
            }
            if at.splices >= MAX_SPLICE_LEVELS {
                return Err(ParseError::SpliceTooDeep);
            }
            if script.len() > MAX_SPLICE_BYTES {
                return Err(ParseError::SpliceTooLong);
            }
            self.script(&script, inner, at.splices + 1)?;
        }
        for (_, body) in substitutions {
            self.script(&body, inner, at.splices)?;
        }
        Ok(())
    }
}

/// Where a command sits: its depth, its script and the `sh -c` levels above it.
#[derive(Clone, Copy)]
struct Level {
    depth: u8,
    scope: usize,
    splices: u8,
}

/// What a control operator does to the subshells open in its script.
enum Paren {
    Open,
    Close,
    None,
}

/// The terminator a control operator gives the command it ends, and whether
/// it opens or closes a subshell. A `case` pattern's `)`, or a `)` while no
/// `(` is open, closes nothing.
fn control(op: &OpTok, in_subshell: bool) -> (Terminator, Paren) {
    if op.case_pattern {
        return (Terminator::Semi, Paren::None);
    }
    match op.text {
        "&&" => (Terminator::And, Paren::None),
        "||" => (Terminator::Or, Paren::None),
        "|" => (Terminator::Pipe, Paren::None),
        "|&" => (Terminator::PipeAmp, Paren::None),
        "&" => (Terminator::Background, Paren::None),
        "(" => (Terminator::Semi, Paren::Open),
        ")" if in_subshell => (Terminator::End, Paren::Close),
        _ => (Terminator::Semi, Paren::None),
    }
}

/// The scripts a command runs from its own words, each with the index of the
/// word holding it, in source order: every `env -S` string, and the script
/// word of a shell's first `-c` flag.
fn splice_payloads(command: &Command) -> Vec<(usize, String)> {
    let mut payloads: Vec<(usize, String)> = command
        .split_strings()
        .into_iter()
        .map(|(index, script)| (index, script.to_string()))
        .collect();
    payloads.extend(shell_payload(command).map(|(index, word)| (index, word.value.clone())));
    payloads.sort_by_key(|(index, _)| *index);
    payloads
}

/// The script word of a shell's first `-c` flag (`-c`, `-lc`, `-xc`), with
/// its index in the command's words.
fn shell_payload(command: &Command) -> Option<(usize, &Word)> {
    let effective = command.effective();
    if !SHELLS.contains(&effective.first()?.command_name()) {
        return None;
    }
    let flag = effective
        .iter()
        .skip(1)
        .position(|word| is_c_flag(&word.value))?;
    let index = command.words.len() - effective.len() + 1 + flag + 1;
    command.words.get(index).map(|word| (index, word))
}

fn is_c_flag(value: &str) -> bool {
    value
        .strip_prefix('-')
        .and_then(|rest| rest.strip_suffix('c'))
        .is_some_and(|middle| middle.chars().all(|c| c.is_ascii_alphabetic()))
}
