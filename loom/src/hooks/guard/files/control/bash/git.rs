//! `git`: the subcommands that change the files they name.

use super::{each, Site};
use crate::hooks::guard::files::control::surfaces::Touch;
use crate::hooks::guard::files::control::{After, Refusal};
use crate::parser::shell_lex::Word;

/// Global options whose value is the next word.
const VALUED: &[&str] = &["-C", "-c", "--git-dir", "--work-tree", "--namespace"];

pub(super) fn judge(site: Site, args: &[Word]) -> Option<Refusal> {
    let mut at = 0;
    let mut moved = None;
    while let Some(word) = args.get(at).filter(|word| word.value.starts_with('-')) {
        if word.value == "-C" {
            moved = args.get(at + 1);
        }
        at += if VALUED.contains(&word.value.as_str()) {
            2
        } else {
            1
        };
    }
    let dir = match moved {
        Some(dir) => site.surfaces.path(site.dir, &dir.value),
        None => site.dir.map(ToOwned::to_owned),
    };
    let site = Site {
        dir: dir.as_deref(),
        ..site
    };
    let rest = args.get(at + 1..)?;
    let removed = After::Text(String::new());
    match args[at].value.as_str() {
        "rm" if rest.iter().any(|word| word.value == "--cached") => None,
        "rm" | "mv" => each(site, rest, Touch::ENTRY.holding(true), &removed),
        "checkout" | "restore" | "clean" | "config" => {
            each(site, rest, Touch::NAMED, &After::Unknown)
        }
        _ => rest.iter().find_map(|word| {
            let file = word.value.strip_prefix("--output=")?;
            site.judge(word, file, Touch::WRITTEN, &After::Unknown)
        }),
    }
}
