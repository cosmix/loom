//! Program text given to an interpreter inline. What it does with a file is not
//! read, so naming a protected one is enough.

use super::{Command, Site};
use crate::hooks::guard::files::control::surfaces::{Found, Touch};
use crate::hooks::guard::files::control::{refuse, After, Refusal};
use crate::hooks::guard::files::sensitive::shell;

/// Ways code names the home directory.
const HOME_WORDS: &[&str] = &["home", "expanduser", "~"];

/// Judge the operands and program texts of the interpreter `name`.
pub(super) fn judge(site: Site, name: &str, command: &Command) -> Option<Refusal> {
    let args = command.args();
    // sed and yq scripts are only text; an awk program can write a file.
    let runs_code = !matches!(name, "sed" | "gsed" | "yq");
    let inline = args.iter().filter(|word| is_code(&word.value));
    let mut texts = inline
        .map(|word| word.value.as_str())
        .chain(shell::fed(command))
        .filter(|text| !matches!(name, "awk" | "gawk") || text.contains(['>', '|']));
    let named = runs_code
        .then(|| texts.find_map(|text| program_text(site, text)))
        .flatten();
    // The operands of a one-line filter (`perl -ne`) are its input.
    let filters = !shell::is_interpreter(name) || matches!(name, "perl" | "ruby");
    named.or_else(|| {
        // The first operand is the program run, unless it comes from stdin.
        let program = usize::from(!args.iter().any(|word| word.value == "-"));
        let operands = args.iter().filter(|word| !word.value.starts_with('-'));
        (!filters)
            .then(|| {
                operands
                    .skip(program)
                    .find_map(|word| site.judge(word, &word.value, Touch::NAMED, &After::Unknown))
            })
            .flatten()
    })
}

fn is_code(text: &str) -> bool {
    text.contains(['\'', '"', '(', '>', ' ', '\n'])
}

fn program_text(site: Site, code: &str) -> Option<Refusal> {
    let names: Vec<&str> = code
        .split(|c: char| c.is_whitespace() || "'\"`(),;[]<>=|".contains(c))
        .filter(|name| !name.is_empty())
        .collect();
    let named = names.iter().find_map(|name| {
        let whole = site.surfaces.reached(site.dir, name, false, Touch::NAMED);
        let ending = site.surfaces.by_ending(name);
        whole
            .into_iter()
            .chain(ending)
            .find_map(|found| refuse(found, &After::Unknown, site.said))
    });
    named.or_else(|| {
        let lower = code.to_lowercase();
        let from_home = HOME_WORDS.iter().any(|word| lower.contains(word));
        from_home
            .then(|| joined_pieces(site, &names))
            .flatten()
            .and_then(|found| refuse(found, &After::Unknown, site.said))
    })
}

/// A path joined from its parts: `Path.home() / ".loom" / "config.toml"`.
fn joined_pieces(site: Site, names: &[&str]) -> Option<Found> {
    site.surfaces
        .pieces()
        .find(|(pieces, _)| pieces.len() > 1 && pieces.iter().all(|piece| names.contains(piece)))
        .map(|(_, found)| found)
}
