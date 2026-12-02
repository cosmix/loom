//! One parsed command and the questions guards ask of it.

use super::Word;

/// A simple command as `super::parse` returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Command {
    /// The words, redirection targets excluded.
    pub words: Vec<Word>,
    pub redirects: Vec<Redirect>,
    /// The separator that ended the command.
    pub terminator: Terminator,
    /// 0 at top level; one more inside each `$(..)`, backtick, `(..)`
    /// subshell, `sh -c` script and `env -S` string.
    pub depth: u8,
    /// The heredocs this command's own `<<`/`<<-` redirects open, in order.
    pub heredocs: Vec<Heredoc>,
    /// Indices of the closer commands of every group (`}`, `fi`, `done`,
    /// `esac`) and subshell enclosing this command in its script, innermost
    /// first. A subshell's closer is a wordless command one level shallower
    /// than its body, present only when a pipe, redirect or `&` follows the
    /// `)`; it carries those.
    pub groups: Vec<usize>,
    /// How many commands directly after this one come from the
    /// substitutions and scripts in its own words. They are as deep as a
    /// subshell that consumes its output, which follows them.
    pub nested: usize,
}

/// One redirection of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Redirect {
    pub op: &'static str,
    /// The descriptor digits directly before the operator (`2>f` is `Some(2)`).
    pub fd: Option<u32>,
    pub target: Option<Word>,
    /// The operator directly follows a word character.
    pub glued: bool,
}

/// The separator that ended a command. `;;` and a `case` pattern's `)` are
/// `Semi`; a `)` closing a subshell is `End` for the subshell's last command,
/// as is the end of the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Terminator {
    End,
    Semi,
    Newline,
    And,
    Or,
    Pipe,
    PipeAmp,
    Background,
}

impl Terminator {
    /// Whether the command's output feeds the next command.
    pub(crate) fn is_pipe(self) -> bool {
        matches!(self, Terminator::Pipe | Terminator::PipeAmp)
    }
}

/// A heredoc a command opens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Heredoc {
    /// The marker with quotes removed.
    pub delimiter: String,
    /// Any part of the marker was quoted or escaped, so the body is literal;
    /// an unquoted body expands `$(..)` and backticks.
    pub quoted: bool,
    /// Opened by `<<-`: leading tabs are stripped from the body lines.
    pub strip_tabs: bool,
    /// The body lines without the terminator line, joined with `\n`.
    pub body: String,
}

/// Words that occupy the command position without being the command.
const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "do", "while", "until", "!", "{", "}", "fi", "done",
];

/// Command prefixes that run the rest of their words as a command. `eval` is
/// deliberately absent: its argument is a string, a risk signal of its own.
const WRAPPERS: &[&str] = &[
    "sudo", "doas", "env", "xargs", "time", "nohup", "command", "exec", "builtin", "setsid",
    "nice", "stdbuf", "timeout", "gtimeout", "npx", "bunx",
];

/// Wrapper flags that consume the following word as their value. An unlisted
/// flag is taken as self-contained, which at worst stops the unwrap early.
/// A combined short cluster (`env -iu NAME`) is not split.
const WRAPPER_FLAGS_WITH_VALUE: &[(&str, &str)] = &[
    ("env", "-u"),
    ("env", "--unset"),
    ("env", "-C"),
    ("env", "--chdir"),
    ("env", "-S"),
    ("env", "--split-string"),
    ("nice", "-n"),
    ("exec", "-a"),
    ("doas", "-u"),
    ("doas", "-C"),
    ("xargs", "-n"),
    ("xargs", "-I"),
    ("xargs", "-P"),
    ("xargs", "-L"),
    ("xargs", "-s"),
    ("timeout", "-s"),
    ("timeout", "-k"),
    ("gtimeout", "-s"),
    ("gtimeout", "-k"),
    ("stdbuf", "-i"),
    ("stdbuf", "-o"),
    ("stdbuf", "-e"),
    ("npx", "-p"),
    ("npx", "--package"),
    ("bunx", "-p"),
    ("bunx", "--package"),
];

impl Command {
    /// The words from the effective command word on: `VAR=value` words, the
    /// transparent keywords and wrapper commands (with their own flags, and a
    /// `timeout` duration) are skipped.
    pub(crate) fn effective(&self) -> &[Word] {
        let start = unwrap(&self.words, |_, _| {});
        &self.words[start..]
    }

    /// The `env -S`/`--split-string` strings among the wrapper options, each
    /// with the index of the word holding it. env splits the string into the
    /// command it runs, so a guard must see that command as a script.
    pub(super) fn split_strings(&self) -> Vec<(usize, &str)> {
        let mut found = Vec::new();
        unwrap(&self.words, |wrapper, i| {
            if wrapper == "env" {
                found.extend(split_string(&self.words, i));
            }
        });
        found
    }

    /// The basename of the effective command word.
    pub(crate) fn program(&self) -> Option<&str> {
        self.effective().first().map(Word::command_name)
    }

    /// Whether the effective command is `name` (by basename).
    pub(crate) fn invokes(&self, name: &str) -> bool {
        self.program() == Some(name)
    }

    /// The effective words after the program.
    pub(crate) fn args(&self) -> &[Word] {
        self.effective().get(1..).unwrap_or(&[])
    }

    /// Whether some argument's value is exactly `arg`.
    pub(crate) fn has_arg(&self, arg: &str) -> bool {
        self.args().iter().any(|word| word.value == arg)
    }

    /// Whether two adjacent arguments are `first` then `second`.
    pub(crate) fn has_arg_pair(&self, first: &str, second: &str) -> bool {
        self.args()
            .windows(2)
            .any(|pair| pair[0].value == first && pair[1].value == second)
    }
}

/// The index of the effective command word (`words.len()` when there is
/// none). `option` sees each wrapper option word with its wrapper.
fn unwrap(words: &[Word], mut option: impl FnMut(&str, usize)) -> usize {
    let mut i = 0;
    while let Some(word) = words.get(i) {
        if is_assignment(&word.value) || KEYWORDS.contains(&word.value.as_str()) {
            i += 1;
            continue;
        }
        let base = word.command_name();
        let Some(&wrapper) = WRAPPERS.iter().find(|w| **w == base) else {
            break;
        };
        i = skip_wrapper_options(words, i + 1, wrapper, &mut option);
        if matches!(wrapper, "timeout" | "gtimeout") && i < words.len() {
            i += 1;
        }
    }
    i.min(words.len())
}

/// The string of the `env` option at `words[i]` (`-S STR`, `-SSTR`,
/// `--split-string STR`, `--split-string=STR`) with the index of its word.
fn split_string(words: &[Word], i: usize) -> Option<(usize, &str)> {
    let value = words.get(i)?.value.as_str();
    if matches!(value, "-S" | "--split-string") {
        return words.get(i + 1).map(|word| (i + 1, word.value.as_str()));
    }
    value
        .strip_prefix("--split-string=")
        .or_else(|| value.strip_prefix("-S"))
        .filter(|script| !script.is_empty())
        .map(|script| (i, script))
}

/// The index after `wrapper`'s own option words, starting at `i`.
fn skip_wrapper_options(
    words: &[Word],
    mut i: usize,
    wrapper: &str,
    visit: &mut impl FnMut(&str, usize),
) -> usize {
    while let Some(word) = words.get(i) {
        let option = word.value.as_str();
        if option.starts_with('-') {
            visit(wrapper, i);
        }
        if WRAPPER_FLAGS_WITH_VALUE.contains(&(wrapper, option)) {
            i = (i + 2).min(words.len());
        } else if option.starts_with('-') || is_assignment(option) {
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// Whether `value` reads as `NAME=value`.
fn is_assignment(value: &str) -> bool {
    let Some((name, _)) = value.split_once('=') else {
        return false;
    };
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
