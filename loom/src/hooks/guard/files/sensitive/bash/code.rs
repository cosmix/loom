//! Program text given to an interpreter. Only a quoted string that is a whole
//! path counts, so `open('.env')` is refused and `process.env.PORT` is not.

use super::super::judge::Rule;
use super::super::message::Hit;
use super::Site;
use crate::fs::sensitive::is_sensitive_name;
use crate::parser::shell_lex::Word;

const INTERPRETERS: &[&str] = &[
    "python", "pypy", "node", "nodejs", "bun", "deno", "ruby", "perl", "php", "tsx", "ts-node",
];

/// Whether `program` is an interpreter, a version suffix (`python3.12`) aside.
pub(super) fn is_interpreter(program: &str) -> bool {
    let name = program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    INTERPRETERS.contains(&name)
}

/// Judge the program texts among an interpreter's words.
pub(super) fn arguments(site: Site, args: &[Word]) -> Option<Hit> {
    args.windows(2)
        .filter(|pair| takes_code(&pair[0].value))
        .find_map(|pair| judge(site, &pair[1].value))
}

/// `-c`, `-e`, `-r`, `-p` and `-E`, alone or ending a cluster (`perl -ne`),
/// their long forms, and `deno eval`.
fn takes_code(flag: &str) -> bool {
    if matches!(flag, "--eval" | "--print" | "eval") {
        return true;
    }
    flag.strip_prefix('-').is_some_and(|cluster| {
        cluster.chars().all(|c| c.is_ascii_alphabetic())
            && cluster.ends_with(['c', 'e', 'r', 'p', 'E'])
    })
}

pub(super) fn judge(site: Site, code: &str) -> Option<Hit> {
    code.lines()
        .flat_map(literals)
        .find_map(|text| literal(site, text))
}

/// A literal counts when it names an existing sensitive file, a listed one
/// included, so a script that only mentions the name of one that exists is
/// refused too. An env file's or
/// SSH key's name built from an interpolation counts by itself, the path being
/// unknown. Other sensitive names are ordinary text in code: `'.pem'` in a
/// suffix test, `'event.key'`.
fn literal(site: Site, text: &str) -> Option<Hit> {
    let name = text.rsplit('/').next().unwrap_or(text);
    if !is_sensitive_name(name) {
        let extras = site.judge.policy().has_extras();
        let path = extras.then(|| site.judge.path(site.dir, text, Rule::Known));
        return path.flatten().map(|path| Hit::File { path });
    }
    if name.contains(char::is_whitespace) {
        return None;
    }
    let rule = if !(name.starts_with(".env") || name.starts_with("id_")) {
        Rule::Known
    } else if interpolates(text) {
        Rule::Named
    } else {
        Rule::Exists
    };
    let path = site.judge.path(site.dir, text, rule)?;
    Some(Hit::File { path })
}

/// Whether `text` holds a placeholder of one of the interpreters: `{d}`,
/// `${d}`, `#{d}`, `$d` or `%s`.
fn interpolates(text: &str) -> bool {
    text.contains(['{', '$']) || text.contains("%s")
}

/// The quoted strings of one line, without their quotes. Strings are matched
/// within a line, so an apostrophe in a comment misreads that line alone.
fn literals(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut open: Option<(char, usize)> = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        if std::mem::take(&mut escaped) {
            continue;
        }
        match open {
            _ if c == '\\' => escaped = true,
            Some((quote, start)) if c == quote => {
                found.push(&line[start..at]);
                open = None;
            }
            None if matches!(c, '\'' | '"' | '`') => open = Some((c, at + 1)),
            _ => {}
        }
    }
    found
}
