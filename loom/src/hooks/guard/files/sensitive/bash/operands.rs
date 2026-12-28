//! The words of an ordinary command that name files it opens.

use super::super::judge::Rule;
use super::super::message::Hit;
use super::Site;
use crate::parser::shell_lex::Word;

/// Options whose value is no file the command opens for the agent: an env,
/// credential or state file is handed to the program being run, as its own
/// default loading would do, and an exclusion is left unread.
const NOT_OPENED: &[&str] = &[
    "--env-file",
    "--env-file-if-exists",
    "--kubeconfig",
    "-var-file",
    "--var-file",
    "-state",
    "--defaults-file",
    "--defaults-extra-file",
    "--ssl-keyfile",
    "--ssl-certfile",
    "--dart-define-from-file",
    "--exclude",
    "--ignore",
    "--ignore-pattern",
];

/// The first word of `args` that opens a sensitive file.
pub(super) fn opened<'a>(site: Site, args: impl IntoIterator<Item = &'a Word>) -> Option<Hit> {
    without_not_opened(args).iter().find_map(|word| {
        candidates(&word.value)
            .into_iter()
            .find_map(|text| site.open(word, text, Rule::Exists))
    })
}

/// The texts in one word that can be a path: the word, the value glued to a
/// short option (`-f.env`) or after `=` (`--file=.env`, `if=.env`), and each
/// of them behind curl's `@` or `<`, up to its `;type=` suffix.
fn candidates(value: &str) -> Vec<&str> {
    let mut found = vec![value];
    let short = value
        .strip_prefix('-')
        .filter(|rest| !rest.starts_with('-'));
    if let Some((at, _)) = short.and_then(|rest| rest.char_indices().nth(1)) {
        found.push(&value[at + 1..]);
    }
    found.extend(value.split_once('=').map(|(_, tail)| tail));
    let uploads: Vec<&str> = found
        .iter()
        .filter_map(|text| text.strip_prefix(['@', '<']))
        .map(|text| text.split(';').next().unwrap_or(text))
        .collect();
    found.extend(uploads);
    found
}

/// `args` without the [`NOT_OPENED`] options and their values.
fn without_not_opened<'a>(args: impl IntoIterator<Item = &'a Word>) -> Vec<Word> {
    let mut words = args.into_iter();
    let mut kept = Vec::new();
    while let Some(word) = words.next() {
        let value = word.value.as_str();
        if NOT_OPENED.contains(&value) {
            words.next();
        } else if !value
            .split_once('=')
            .is_some_and(|(name, _)| NOT_OPENED.contains(&name))
        {
            kept.push(word.clone());
        }
    }
    kept
}

/// `cp` and its kin: a source is opened; the destination counts only when it
/// is known to exist, since it may be a new file made from a template.
pub(super) fn copied(site: Site, args: &[Word]) -> Option<Hit> {
    // An exclusion may follow the destination.
    let args = &without_not_opened(args);
    let into_dir = args
        .iter()
        .any(|word| word.value == "-t" || word.value.starts_with("--target-directory"));
    let last = args
        .iter()
        .rposition(|word| !word.value.starts_with('-'))
        .filter(|_| !into_dir)
        .unwrap_or(args.len());
    let (sources, destination) = args.split_at(last);
    opened(site, sources).or_else(|| {
        destination
            .iter()
            .find_map(|word| site.open(word, &word.value, Rule::Known))
    })
}
