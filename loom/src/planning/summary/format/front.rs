//! Front matter parse and emit.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use super::FormatError;
use crate::fs::docs_root::DocsRoot;
use crate::planning::summary::store;

/// The type of summary described by the front matter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryKind {
    /// A summary of one source document.
    Document,
    /// A summary of a collection of summaries.
    Overview,
}

/// Source and citation metadata stored ahead of a summary body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontMatter {
    /// Whether this summarizes a document or a collection.
    pub kind: SummaryKind,
    /// The source path or `overview/<feature>/product` id.
    pub of: String,
    /// The source document's hash, for document summaries.
    pub file: Option<String>,
    /// A plan summary's brief bundle: each brief's repository path to its content hash, taken
    /// at seal time. Empty for every other summary.
    pub bundle: BTreeMap<String, String>,
    /// Source passages and their hashes.
    pub cites: BTreeMap<String, String>,
    /// Member summary IDs and their hashes.
    pub members: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFront {
    kind: SummaryKind,
    of: String,
    file: Option<String>,
    bundle: Option<BTreeMap<String, String>>,
    cites: BTreeMap<String, String>,
    members: Option<BTreeMap<String, String>>,
}

/// Parse the front matter of summary `id`; `first_line` is the 1-based line of its first key.
pub(crate) fn parse_front(
    yaml: &str,
    first_line: usize,
    id: &str,
) -> Result<FrontMatter, Vec<FormatError>> {
    let raw: RawFront = serde_saphyr::from_str(yaml).map_err(|error| {
        let offset = error
            .location()
            .map_or(0, |loc| loc.line().saturating_sub(1) as usize);
        vec![FormatError {
            line: first_line + offset,
            message: error.to_string(),
        }]
    })?;
    if let Some(message) = shape_problem(&raw, id) {
        return Err(vec![FormatError {
            line: first_line,
            message: message.to_owned(),
        }]);
    }
    Ok(FrontMatter {
        kind: raw.kind,
        of: raw.of,
        file: raw.file,
        bundle: raw.bundle.unwrap_or_default(),
        cites: raw.cites,
        members: raw.members.unwrap_or_default(),
    })
}

/// The keys `raw` holds that its kind (and, for `bundle`, its summary `id`) does not allow.
fn shape_problem(raw: &RawFront, id: &str) -> Option<&'static str> {
    match (&raw.kind, &raw.file, &raw.members, &raw.bundle) {
        (SummaryKind::Document, None, _, _) => Some("document front matter requires file"),
        (SummaryKind::Document, _, Some(_), _) => {
            Some("document front matter must not contain members")
        }
        (SummaryKind::Document, _, _, Some(_)) if !store::is_plan(id) => {
            Some("only a plan summary's front matter may contain bundle")
        }
        (SummaryKind::Overview, Some(_), _, _) => {
            Some("overview front matter must not contain file")
        }
        (SummaryKind::Overview, _, None, _) => Some("overview front matter requires members"),
        (SummaryKind::Overview, _, _, Some(_)) => {
            Some("overview front matter must not contain bundle")
        }
        (SummaryKind::Overview, _, _, _) if !store::is_overview(&raw.of) => {
            Some("overview front matter requires a valid feature overview id")
        }
        _ => None,
    }
}

pub(crate) fn render_front(front: &FrontMatter, root: &DocsRoot) -> String {
    let mut output = String::from("---\nkind: ");
    output.push_str(match front.kind {
        SummaryKind::Document => "document",
        SummaryKind::Overview => "overview",
    });
    output.push_str("\nof: ");
    output.push_str(&plain_or_quoted(&front.of, root));
    output.push('\n');
    if let Some(file) = &front.file {
        output.push_str("file: ");
        output.push_str(&plain_or_quoted(file, root));
        output.push('\n');
    }
    if !front.bundle.is_empty() {
        write_map(&mut output, "bundle", &front.bundle);
    }
    write_map(&mut output, "cites", &front.cites);
    if front.kind == SummaryKind::Overview {
        write_map(&mut output, "members", &front.members);
    }
    output.push_str("---\n");
    output
}

fn write_map(output: &mut String, name: &str, entries: &BTreeMap<String, String>) {
    output.push_str(name);
    if entries.is_empty() {
        output.push_str(": {}\n");
        return;
    }
    output.push_str(":\n");
    for (key, value) in entries {
        output.push_str("  ");
        output.push_str(&quoted(key));
        output.push_str(": ");
        output.push_str(&quoted(value));
        output.push('\n');
    }
}

fn plain_or_quoted(value: &str, root: &DocsRoot) -> String {
    let known_prefix = value.starts_with(&root.prefix()) || value.starts_with("sha256:");
    if (known_prefix || store::is_overview(value))
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':'))
    {
        value.to_owned()
    } else {
        quoted(value)
    }
}

fn quoted(value: &str) -> String {
    let mut output = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(output, "\\u{:04x}", c as u32);
            }
            c => output.push(c),
        }
    }
    output.push('"');
    output
}
