//! `cp` and its kin: a source is read, or moved away, and the destination is
//! written.

use std::path::Path;

use super::{has_flag, Site};
use crate::hooks::guard::files::control::surfaces::Touch;
use crate::hooks::guard::files::control::{After, Refusal};
use crate::parser::shell_lex::Word;

pub(super) fn judge(site: Site, name: &str, args: &[Word]) -> Option<Refusal> {
    let (sources, dest, dest_text) = operands(args)?;
    let left = match name {
        "mv" => Some((Touch::ENTRY.holding(true), After::Text(String::new()))),
        // A new name for the file would let a later write through.
        "ln" => Some((Touch::NAMED, After::Unknown)),
        _ => None,
    };
    if let Some((touch, after)) = left {
        let refused = sources
            .iter()
            .find_map(|word| site.judge(word, &word.value, touch, &after));
        if refused.is_some() {
            return refused;
        }
    }
    let after = match sources.as_slice() {
        [source] => copy_of(site, source),
        _ => After::Unknown,
    };
    let replaces = name == "rsync" && args.iter().any(|w| w.value.starts_with("--delete"));
    let onto = match name {
        // A link there is replaced, and its target left alone.
        "ln" | "mv" => Touch::ENTRY,
        _ => Touch::WRITTEN.holding(replaces),
    };
    let whole = matches!(name, "mv" | "rsync" | "scp")
        || has_flag(args, &['r', 'R', 'a'], "--recursive")
        || has_flag(args, &[], "--archive");
    site.judge(dest, dest_text, onto, &after).or_else(|| {
        sources
            .iter()
            .find_map(|source| into(site, source, dest, dest_text, whole))
    })
}

pub(super) fn copy_of(site: Site, source: &Word) -> After {
    site.surfaces
        .path(site.dir, &source.value)
        .filter(|_| source.substitutions.is_empty())
        .map_or(After::Unknown, After::CopyOf)
}

/// The source words, and the destination word with the path in it.
fn operands(args: &[Word]) -> Option<(Vec<&Word>, &Word, &str)> {
    let mut named = None;
    let mut operands = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let value = word.value.as_str();
        if matches!(value, "-t" | "--target-directory") {
            named = words.next().map(|dir| (dir, dir.value.as_str()));
        } else if let Some(dir) = value.strip_prefix("--target-directory=") {
            named = Some((word, dir));
        } else if !value.starts_with('-') {
            operands.push(word);
        }
    }
    let (dest, text) = match named {
        Some(named) => named,
        None => {
            let last = operands.pop()?;
            (last, last.value.as_str())
        }
    };
    Some((operands, dest, text))
}

/// A source copied into the directory `dest`, under its own name.
fn into(site: Site, source: &Word, dest: &Word, dest_text: &str, whole: bool) -> Option<Refusal> {
    let path = site.surfaces.path(site.dir, &source.value)?;
    let contents = source.value.ends_with(['/', '.']);
    if let Some(name) = path.file_name().filter(|_| !contents) {
        let inside = format!("{}/{}", dest_text.trim_end_matches('/'), name.display());
        let refused = site.judge(dest, &inside, Touch::WRITTEN, &copy_of(site, source));
        if refused.is_some() {
            return refused;
        }
    }
    whole.then(|| overlaid(site, &path, dest_text)).flatten()
}

/// A directory copied over one that holds a protected path, which the source
/// holds as well.
fn overlaid(site: Site, source: &Path, dest_text: &str) -> Option<Refusal> {
    let dest = site.surfaces.path(site.dir, dest_text)?;
    let inside = source.file_name().map(|name| dest.join(name));
    [Some(dest), inside].into_iter().flatten().find_map(|dest| {
        let below = site.surfaces.closed_below(&dest);
        let hit = below
            .into_iter()
            .find(|below| !below.as_os_str().is_empty() && source.join(below).exists())?;
        Some(Refusal::Closed(dest.join(hit).display().to_string()))
    })
}
