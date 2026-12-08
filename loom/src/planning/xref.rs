//! Cross-references between documents of the docs root tree.

use std::path::{Component, Path, PathBuf};

use crate::fs::docs_root::DocsRoot;
use crate::fs::knowledge::splice::fence_mask;
use crate::fs::lexical::normalize_lexically;
use crate::plan::schema::extract_prefixed_paths;
use crate::planning::discover::DocTree;
use crate::planning::kinds::DocId;
use crate::planning::metaplan::{entries, is_metaplan};
use crate::planning::sections::DocSections;
use crate::planning::slug::{plan_slug, plan_state};

/// The syntax used to name a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefForm {
    /// A Markdown link with a relative destination.
    RelativeLink,
    /// A repository-relative docs root path in text.
    PathToken,
    /// A backticked plan filename.
    PlanFile,
}

/// A reference and its resolved document and optional heading anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The syntax used for this reference.
    pub form: RefForm,
    /// The destination or token as written.
    pub raw: String,
    /// Source line, zero-based.
    pub line: usize,
    /// Resolved document and heading anchor, or `None` if broken.
    pub target: Option<(DocId, Option<String>)>,
}

/// Extract document references without accessing the filesystem. Fenced code blocks hold
/// examples and templates, so their lines yield no reference; line numbers are unchanged.
pub fn references(
    doc_rel: &Path,
    text: &str,
    tree: &DocTree,
    sections: &dyn Fn(&Path) -> Option<DocSections>,
) -> Vec<Reference> {
    let lines: Vec<&str> = text.lines().collect();
    let mask = fence_mask(&lines);
    let planned = planned_entry_lines(doc_rel, text, &tree.docs_root);
    let mut refs = Vec::new();
    for (line_no, line) in lines.iter().enumerate().filter(|(i, _)| !mask[*i]) {
        let (links, remaining) = links_on_line(line);
        for raw in links {
            if let Some(path) = link_path(doc_rel, &raw, &tree.docs_root) {
                let anchor = raw.split_once('#').map(|(_, a)| a.to_owned());
                let target = resolve(&path, anchor, tree, sections);
                refs.push(Reference {
                    form: RefForm::RelativeLink,
                    raw,
                    line: line_no,
                    target,
                });
            }
        }
        let tokens = path_tokens(&remaining, &tree.docs_root);
        for raw in tokens
            .into_iter()
            .filter(|raw| !names_no_document(raw, tree))
        {
            let target = resolve(Path::new(&raw), None, tree, sections);
            refs.push(Reference {
                form: RefForm::PathToken,
                raw,
                line: line_no,
                target,
            });
        }
        let declared = planned.contains(&line_no);
        refs.extend(plan_file_refs(&remaining, line_no, declared, tree));
    }
    refs
}

/// Backticked plan filenames on one line. On a line that declares a metaplan entry, a plan
/// that does not exist yet is skipped.
fn plan_file_refs(text: &str, line: usize, declared: bool, tree: &DocTree) -> Vec<Reference> {
    backticked_plans(text)
        .into_iter()
        .map(|raw| (plan_file_target(&raw, tree), raw))
        .filter(|(target, _)| target.is_some() || !declared)
        .map(|(target, raw)| Reference {
            form: RefForm::PlanFile,
            raw,
            line,
            target,
        })
        .collect()
}

/// Zero-based lines of a metaplan's entry headings that name a plan file. Such a heading
/// declares the plan before it is written, so its filename is no reference until the plan
/// exists; the metaplan's missing-plan gap covers it meanwhile.
fn planned_entry_lines(doc_rel: &Path, text: &str, root: &DocsRoot) -> Vec<usize> {
    if !is_metaplan(doc_rel, root) {
        return Vec::new();
    }
    entries(text)
        .into_iter()
        .filter(|entry| entry.plan_file.is_some())
        .map(|entry| entry.line)
        .collect()
}

fn plan_file_target(raw: &str, tree: &DocTree) -> Option<(DocId, Option<String>)> {
    let plan = tree.plan(&plan_slug(raw)?)?;
    tree.get(&plan.path).map(|doc| (doc.id.clone(), None))
}

/// Whether a path token names something that is never a single document: the summary store,
/// a dotfile (discovery skips both) or a directory that has documents under it.
fn names_no_document(raw: &str, tree: &DocTree) -> bool {
    let path = Path::new(raw);
    let dotted = path.components().any(|part| match part {
        Component::Normal(name) => name.to_str().is_some_and(|name| name.starts_with('.')),
        _ => false,
    });
    path.starts_with(tree.docs_root.summaries()) || dotted || tree.has_dir(path)
}

fn resolve(
    path: &Path,
    anchor: Option<String>,
    tree: &DocTree,
    sections: &dyn Fn(&Path) -> Option<DocSections>,
) -> Option<(DocId, Option<String>)> {
    let doc = tree.get(path).or_else(|| {
        plan_state(path, &tree.docs_root)?;
        let slug = plan_slug(path.file_name()?.to_str()?)?;
        tree.get(&tree.plan(&slug)?.path)
    })?;
    if let Some(ref value) = anchor {
        let headings = sections(&doc.path)?;
        if !headings
            .headings
            .iter()
            .any(|heading| heading.anchor == *value)
        {
            return None;
        }
    }
    Some((doc.id.clone(), anchor))
}

fn link_path(doc_rel: &Path, raw: &str, root: &DocsRoot) -> Option<PathBuf> {
    let path = raw.split('#').next().unwrap_or_default();
    if path.starts_with('/') || path.starts_with("//") || path.contains(':') {
        return None;
    }
    let joined = if path.is_empty() {
        doc_rel.to_path_buf()
    } else {
        doc_rel.parent()?.join(path)
    };
    // A link climbing above the repository root names no document.
    let result = normalize_lexically(&joined)?;
    result.starts_with(root.path()).then_some(result)
}

fn links_on_line(line: &str) -> (Vec<String>, String) {
    let mut links = Vec::new();
    let mut remaining = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        remaining.push_str(&rest[..start]);
        let candidate = &rest[start..];
        let Some(mid) = candidate.find("](") else {
            remaining.push_str(candidate);
            return (links, remaining);
        };
        let Some(end) = candidate[mid + 2..].find(')') else {
            remaining.push_str(candidate);
            return (links, remaining);
        };
        let end = mid + 2 + end;
        links.push(candidate[mid + 2..end].to_owned());
        remaining.push(' ');
        rest = &candidate[end + 1..];
    }
    remaining.push_str(rest);
    (links, remaining)
}

/// Docs root paths in `text` that start at a token start (optionally after `./` or
/// `../`), via the shared prefixed-path extractor. Everything from the first `:` on (a line
/// or range suffix) is cut; directory mentions, globs and `$`/`{}` placeholders are dropped.
fn path_tokens(text: &str, root: &DocsRoot) -> Vec<String> {
    extract_prefixed_paths(text, &root.prefix())
        .into_iter()
        .filter(|path| at_token_start(text, path))
        .map(|path| match path.split_once(':') {
            Some((base, _)) => base.to_owned(),
            None => path,
        })
        .filter(|path| !path.ends_with('/') && !path.contains(['*', '?', '$', '{', '}']))
        .collect()
}

/// Whether `path` occurs in `text` right after a token boundary, ignoring any
/// `./` or `../` segments in front of it. The extractor cuts a token at the
/// root match, so `target/doc/x` and `src/doc/x` need this check.
fn at_token_start(text: &str, path: &str) -> bool {
    text.match_indices(path)
        .any(|(idx, _)| starts_token(&text[..idx]))
}

/// Whether a path written right after `before` starts a token.
fn starts_token(mut before: &str) -> bool {
    while let Some(rest) = before
        .strip_suffix("../")
        .or_else(|| before.strip_suffix("./"))
    {
        before = rest;
    }
    before.chars().next_back().is_none_or(is_boundary)
}

fn is_boundary(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';' | '|' | '`'
        )
}

/// The anchor written after each occurrence of the path token `raw` on `line`, which
/// [`references`] drops. An occurrence counts as it does there: outside links, at a token
/// start, and not as the beginning of a longer path.
pub(crate) fn token_anchors(line: &str, raw: &str) -> Vec<Option<String>> {
    let (_, text) = links_on_line(line);
    text.match_indices(raw)
        .map(|(at, _)| (&text[..at], &text[at + raw.len()..]))
        .filter(|(before, after)| starts_token(before) && ends_token(after))
        .map(|(_, after)| anchor_after(after))
        .collect()
}

/// Whether a path followed by `after` ends there: at a boundary, an anchor or a line suffix,
/// with any full stops in front.
fn ends_token(after: &str) -> bool {
    let next = after.trim_start_matches('.').chars().next();
    next.is_none_or(|c| matches!(c, '#' | ':') || is_boundary(c))
}

/// The anchor of a leading `#<anchor>`, `None` when there is none or it is empty.
fn anchor_after(after: &str) -> Option<String> {
    let anchor: String = after
        .strip_prefix('#')?
        .chars()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    (!anchor.is_empty()).then_some(anchor)
}

fn backticked_plans(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut parts = text.split('`');
    while parts.next().is_some() {
        let Some(token) = parts.next() else {
            break;
        };
        if plan_slug(token).is_some() && !token.contains(['*', '?', '<', '>']) {
            result.push(token.to_owned());
        }
    }
    result
}

#[cfg(test)]
#[path = "xref_link_tests.rs"]
mod link_tests;
