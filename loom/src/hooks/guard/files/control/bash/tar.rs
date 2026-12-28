//! `tar`: it reads what it packs and writes the archive, or what it unpacks.

use super::{each, Site};
use crate::hooks::guard::files::control::surfaces::Touch;
use crate::hooks::guard::files::control::{After, Refusal};
use crate::parser::shell_lex::Word;

/// An archive being made or listed reads its members; the archive is written.
pub(super) fn judge(site: Site, args: &[Word]) -> Option<Refusal> {
    let mode = |letter: char| {
        args.iter().enumerate().any(|(at, word)| {
            let flags = word.value.strip_prefix('-');
            (at == 0 || flags.is_some_and(|flags| !flags.starts_with('-')))
                && flags.unwrap_or(&word.value).contains(letter)
        })
    };
    let reads = ['c', 't'].into_iter().any(mode)
        || args
            .iter()
            .any(|w| matches!(w.value.as_str(), "--create" | "--list"));
    if !reads {
        return each(site, args, Touch::NAMED, &After::Unknown);
    }
    let archive = args.windows(2).find(|pair| {
        let flag = pair[0].value.as_str();
        flag == "--file" || (!flag.starts_with("--") && flag.ends_with('f'))
    })?;
    site.judge(
        &archive[1],
        &archive[1].value,
        Touch::WRITTEN,
        &After::Unknown,
    )
}
