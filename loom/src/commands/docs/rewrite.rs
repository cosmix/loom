//! Pure text rewrites for `loom docs move`: each takes a file's content and
//! returns the new content, or `None` when nothing names the old root.

use anyhow::{Context, Result};

use crate::fs::docs_root::DocsRoot;

/// Split `line` into its content and its line ending (`\r\n`, `\n` or none).
fn split_ending(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}

/// Apply `rewrite` to every line's content, keeping line endings; `None` when
/// no line changed.
fn rewrite_lines(text: &str, mut rewrite: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut changed = false;
    let mut output = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (body, ending) = split_ending(line);
        match rewrite(body) {
            Some(new_body) => {
                changed = true;
                output.push_str(&new_body);
            }
            None => output.push_str(body),
        }
        output.push_str(ending);
    }
    changed.then_some(output)
}

/// `value` with a leading `<old>` component replaced by `<new>`: `value` is
/// `<old>` itself or starts with `<old>/`.
fn swap_root(value: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    let rest = value.strip_prefix(old.name())?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{rest}", new.name()))
}

/// [`swap_root`] for a path that starts with `<old>/` (never the bare root).
fn swap_root_path(value: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    let rest = value.strip_prefix(&old.prefix())?;
    Some(format!("{}{rest}", new.prefix()))
}

/// One `.gitignore` pattern: after an optional `!` and an optional `/`, the
/// pattern is `<old>` or starts with `<old>/`.
fn gitignore_line(line: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    let (negation, rest) = match line.strip_prefix('!') {
        Some(rest) => ("!", rest),
        None => ("", line),
    };
    let (anchor, rest) = match rest.strip_prefix('/') {
        Some(rest) => ("/", rest),
        None => ("", rest),
    };
    swap_root(rest, old, new).map(|swapped| format!("{negation}{anchor}{swapped}"))
}

/// Rewrite root `.gitignore` patterns naming the old root; comments, other
/// lines and line endings are kept.
pub(super) fn gitignore(text: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    rewrite_lines(text, |line| gitignore_line(line, old, new))
}

/// Rewrite `[retrieval] prose_roots` entries equal to or under the old root in
/// `.loom/config.toml`. A file that does not parse is an error; a file that
/// leaves `prose_roots` unset (or not an array) is unchanged.
pub(super) fn prose_roots(text: &str, old: &DocsRoot, new: &DocsRoot) -> Result<Option<String>> {
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing .loom/config.toml")?;
    let Some(roots) = doc
        .get_mut("retrieval")
        .and_then(|table| table.get_mut("prose_roots"))
        .and_then(|item| item.as_array_mut())
    else {
        return Ok(None);
    };
    let mut changed = false;
    for value in roots.iter_mut() {
        let Some(swapped) = value.as_str().and_then(|root| swap_root(root, old, new)) else {
            continue;
        };
        let decor = value.decor().clone();
        let mut replaced = toml_edit::Value::from(swapped);
        *replaced.decor_mut() = decor;
        *value = replaced;
        changed = true;
    }
    Ok(changed.then(|| doc.to_string()))
}

/// A front-matter value, plain or double-quoted, starting with `<old>/`.
fn swap_quoted(value: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    match value.strip_prefix('"') {
        Some(inner) => swap_root_path(inner, old, new).map(|swapped| format!("\"{swapped}")),
        None => swap_root_path(value, old, new),
    }
}

/// Rewrite a summary file's front matter: `of:` values, and the keys of the
/// `bundle:` and `cites:` maps, that start with `<old>/`. The body after the
/// closing `---` is never touched.
pub(super) fn summary_front(text: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    let mut line_no = 0usize;
    let mut in_front = false;
    let mut in_map = false;
    rewrite_lines(text, |line| {
        line_no += 1;
        if line == "---" {
            in_front = line_no == 1;
            in_map = false;
            return None;
        }
        if !in_front {
            return None;
        }
        if in_map {
            if let Some(entry) = line.strip_prefix("  ") {
                return swap_quoted(entry, old, new).map(|swapped| format!("  {swapped}"));
            }
            in_map = false;
        }
        if line == "cites:" || line == "bundle:" {
            in_map = true;
            return None;
        }
        let value = line.strip_prefix("of: ")?;
        swap_quoted(value, old, new).map(|swapped| format!("of: {swapped}"))
    })
}

/// Rewrite the `allow <old>/loom/knowledge/` line of `target-guard.refs`.
pub(super) fn guard_refs(text: &str, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    let from = format!("allow {}", old.knowledge_prefix());
    let to = format!("allow {}", new.knowledge_prefix());
    rewrite_lines(text, |line| (line == from).then(|| to.clone()))
}
