//! The search pattern of an `rg`/`grep` command, and whether it names one
//! identifier.

use std::sync::LazyLock;

use regex::Regex;

use crate::parser::shell_lex::{Command, Word};

/// Long `rg` flags whose value is the next word unless given as `--flag=value`.
const RG_LONG_VALUES: &[&str] = &[
    "after-context",
    "before-context",
    "color",
    "colors",
    "context",
    "context-separator",
    "dfa-size-limit",
    "encoding",
    "engine",
    "field-context-separator",
    "field-match-separator",
    "glob",
    "hostname-bin",
    "hyperlink-format",
    "iglob",
    "ignore-file",
    "max-columns",
    "max-count",
    "max-depth",
    "max-filesize",
    "maxdepth",
    "path-separator",
    "pre",
    "pre-glob",
    "regex-size-limit",
    "replace",
    "sort",
    "sortr",
    "threads",
    "type",
    "type-add",
    "type-clear",
    "type-not",
];

/// Long `grep` flags with a required value.
const GREP_LONG_VALUES: &[&str] = &[
    "after-context",
    "before-context",
    "binary-files",
    "context",
    "devices",
    "directories",
    "exclude",
    "exclude-dir",
    "exclude-from",
    "group-separator",
    "include",
    "label",
    "max-count",
];

/// The search programs whose flags are read. Their value-taking flags differ
/// (`rg -r` takes a replacement and `grep -r` is recursion; `grep -T` is bare
/// and `rg -T` takes a type), so each has its own table. A flag outside a table
/// is taken as self-contained (`-n`, `--glob=*.rs`): a value flag a newer
/// release adds belongs in the table, or its value reads as the pattern.
#[derive(Clone, Copy)]
pub(in crate::hooks::guard) enum Tool {
    Rg,
    Grep,
}

impl Tool {
    fn of(command: &Command) -> Option<Tool> {
        if command.invokes("rg") {
            Some(Tool::Rg)
        } else if command.invokes("grep") {
            Some(Tool::Grep)
        } else {
            None
        }
    }

    /// Short flags whose value is the rest of the cluster, else the next word.
    /// `-e` and `-f` are not here: they name patterns and have their own rule.
    pub(in crate::hooks::guard) fn short_values(self) -> &'static str {
        match self {
            Tool::Rg => "ABCEMTdgjmrt",
            Tool::Grep => "ABCDdm",
        }
    }

    /// Long flags whose value is the next word unless given as `--flag=value`.
    pub(in crate::hooks::guard) fn long_values(self) -> &'static [&'static str] {
        match self {
            Tool::Rg => RG_LONG_VALUES,
            Tool::Grep => GREP_LONG_VALUES,
        }
    }
}

/// Definition keywords a search may put before the name, across languages.
const KEYWORDS: &[&str] = &[
    "fn",
    "struct",
    "enum",
    "trait",
    "impl",
    "type",
    "mod",
    "def",
    "class",
    "function",
    "interface",
    "func",
    "const",
    "let",
    "var",
];

static IDENTIFIER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]{3,}$").expect("identifier pattern"));

/// The pattern `command` searches for, when it runs `rg` or `grep` and is
/// the first command of its pipeline: a pipeline consumer filters another
/// command's output and never searches the tree. `commands[index]` is the
/// command; the slice is the whole parsed script.
pub(super) fn search_pattern(commands: &[Command], index: usize) -> Option<&str> {
    let command = commands.get(index)?;
    let tool = Tool::of(command)?;
    if consumes_pipe(commands, index) {
        return None;
    }
    pattern_argument(command, tool)
}

/// Whether the command at `index` reads the previous command's output. A
/// producer's nested substitutions sit between it and its consumer, so the
/// producer is the nearest earlier command no deeper than this one.
fn consumes_pipe(commands: &[Command], index: usize) -> bool {
    let depth = commands[index].depth;
    commands[..index]
        .iter()
        .rev()
        .find(|previous| previous.depth <= depth)
        .is_some_and(|previous| previous.depth == depth && previous.terminator.is_pipe())
}

/// One argument of a search command, as far as the pattern is concerned.
enum Flag<'a> {
    /// Not a flag: a pattern or a path.
    Word,
    /// A flag that stands alone, or carries its value.
    Bare,
    /// A flag whose value is the next word.
    Value,
    /// `-e`/`--regexp`: the pattern, inline or the next word.
    Pattern(Option<&'a str>),
    /// `-f`/`--file`/`--files`: patterns come from a file, or there is none.
    Elsewhere,
}

/// The single pattern the command searches for: the value of the one `-e` or
/// `--regexp`, else the first operand that is not a flag or a flag's value.
/// `None` for a second `-e` or any pattern file, where no one word is the
/// search, and when a word up to the pattern holds a command substitution:
/// its output is left out of the word's value, and it may be the pattern or a
/// flag that changes which word is. A substitution after the pattern is taken
/// to be a path, as it almost always is (`rg name $(git ls-files)`).
fn pattern_argument(command: &Command, tool: Tool) -> Option<&str> {
    let words = command.args();
    let (index, pattern) = pattern_word(words, tool)?;
    let opaque = words[..=index]
        .iter()
        .any(|word| !word.substitutions.is_empty());
    (!opaque).then_some(pattern)
}

/// [`pattern_argument`] before the substitution check, with the index of the
/// word the pattern was read from.
fn pattern_word(words: &[Word], tool: Tool) -> Option<(usize, &str)> {
    let mut explicit = None;
    let mut operand = None;
    let mut args = words.iter().map(|word| word.value.as_str()).enumerate();
    while let Some((index, arg)) = args.next() {
        if arg == "--" {
            return explicit.or(operand).or_else(|| args.next());
        }
        match flag(tool, arg) {
            Flag::Word => {
                operand.get_or_insert((index, arg));
            }
            Flag::Bare => {}
            Flag::Value => {
                args.next();
            }
            Flag::Pattern(inline) => {
                if explicit.is_some() {
                    return None;
                }
                explicit = Some(inline.map(|value| (index, value)).or_else(|| args.next())?);
            }
            Flag::Elsewhere => return None,
        }
    }
    explicit.or(operand)
}

fn flag(tool: Tool, arg: &str) -> Flag<'_> {
    if let Some(long) = arg.strip_prefix("--") {
        let (name, inline) = long
            .split_once('=')
            .map_or((long, None), |(name, value)| (name, Some(value)));
        return match name {
            "regexp" => Flag::Pattern(inline),
            "file" | "files" => Flag::Elsewhere,
            _ if inline.is_none() && tool.long_values().contains(&name) => Flag::Value,
            _ => Flag::Bare,
        };
    }
    match arg.strip_prefix('-').filter(|flags| !flags.is_empty()) {
        Some(cluster) => short_cluster(tool, cluster),
        None => Flag::Word,
    }
}

/// A short-flag cluster such as `-nA3` or `-ne`: the first flag taking a value
/// ends it, the value being the rest of the cluster or the next word.
fn short_cluster(tool: Tool, cluster: &str) -> Flag<'_> {
    for (at, flag) in cluster.char_indices() {
        let rest = &cluster[at + flag.len_utf8()..];
        match flag {
            'e' => return Flag::Pattern((!rest.is_empty()).then_some(rest)),
            'f' => return Flag::Elsewhere,
            _ if tool.short_values().contains(flag) => {
                return if rest.is_empty() {
                    Flag::Value
                } else {
                    Flag::Bare
                };
            }
            _ => {}
        }
    }
    Flag::Bare
}

/// The identifier `pattern` names: surrounding `\b`, one leading definition
/// keyword (followed by whitespace or `\s+`) and one trailing `\(` or `(`
/// stripped, the rest `^[A-Za-z_][A-Za-z0-9_]{3,}$`. Anything else, regex
/// syntax, a phrase or a path, is no identifier.
pub(super) fn identifier(pattern: &str) -> Option<&str> {
    let mut text = pattern.strip_prefix(r"\b").unwrap_or(pattern);
    text = text.strip_suffix(r"\b").unwrap_or(text);
    text = strip_keyword(text);
    text = text
        .strip_suffix(r"\(")
        .or_else(|| text.strip_suffix('('))
        .unwrap_or(text);
    text = text.strip_suffix(r"\b").unwrap_or(text);
    IDENTIFIER.is_match(text).then_some(text)
}

/// `text` without one leading definition keyword and the separator after it.
fn strip_keyword(text: &str) -> &str {
    KEYWORDS
        .iter()
        .find_map(|keyword| {
            let rest = text.strip_prefix(keyword)?;
            rest.strip_prefix(r"\s+").or_else(|| {
                let trimmed = rest.trim_start_matches([' ', '\t']);
                (trimmed.len() < rest.len()).then_some(trimmed)
            })
        })
        .unwrap_or(text)
}
