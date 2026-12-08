//! A findings chip: resolved from the feature's ledger, and read back from its header line.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::planning::discover::read_doc;
use crate::planning::findings::{ledger_path, parse, LEDGER_FILE, MAX_GROUP_MEMBERS};
use crate::planning::kinds::is_feature_name;
use crate::planning::project::Project;
use crate::utils::text::single_line;

use super::format::quote_lines;
use super::parse::unescape_name;
use super::{Attachment, AttachmentError, AttachmentKind, FindingsAttachmentInput, FindingsMeta};

/// The longest chip label, in characters.
const LABEL_CHARS: usize = 120;

/// Validate `input` against its own feature's ledger and quote each entry as `F-<n> <text>`, in
/// the order given. An id the ledger lacks gets the error a missing document gets.
pub fn resolve_findings(
    project: &Project,
    input: FindingsAttachmentInput,
) -> Result<Attachment, AttachmentError> {
    let meta = FindingsMeta {
        feature: input.feature,
        ids: input.ids,
        group: input.group,
        label: input.label,
    };
    if !well_formed(&meta) {
        return Err(AttachmentError::NotADocument);
    }
    let rel = ledger_path(&meta.feature, &project.tree.docs_root);
    let ledger = read_doc(&project.root, &rel).map_err(|_| AttachmentError::NotADocument)?;
    let ledger = parse(&ledger);
    let texts: HashMap<&str, &str> = ledger
        .findings
        .iter()
        .map(|f| (f.id.as_str(), f.text.as_str()))
        .collect();
    let lines = meta
        .ids
        .iter()
        .map(|id| {
            let text = texts.get(id.as_str())?;
            Some(format!("{id} {}", single_line(text)))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(AttachmentError::NotADocument)?;
    let path = rel.to_str().ok_or(AttachmentError::NotADocument)?;
    let quote = quote_lines(&lines.join("\n")).join("\n");
    let label = single_line(&meta.label);
    Ok(chip(path, quote, FindingsMeta { label, ..meta }))
}

/// `<ledger path> F-1,F-2[ group=G-3] "<label>"`. The feature is the ledger's directory.
pub(super) fn findings_chip(rest: &str) -> Option<Attachment> {
    let (fields, quoted) = rest.split_once(" \"")?;
    let label = unescape_name(quoted.strip_suffix('"')?)?;
    let (fields, group) = match fields.rsplit_once(" group=") {
        Some((fields, group)) => (fields, Some(group.to_owned())),
        None => (fields, None),
    };
    let (path, ids) = fields.rsplit_once(' ')?;
    let ledger = Path::new(path);
    if ledger.file_name()? != LEDGER_FILE {
        return None;
    }
    let meta = FindingsMeta {
        feature: ledger.parent()?.file_name()?.to_str()?.to_owned(),
        ids: ids.split(',').map(str::to_owned).collect(),
        group,
        label,
    };
    well_formed(&meta).then(|| chip(path, String::new(), meta))
}

/// A feature name, 1 to 200 distinct `F-<n>` ids, a `G-<n>` group or none, and a short label.
fn well_formed(meta: &FindingsMeta) -> bool {
    let distinct: HashSet<&String> = meta.ids.iter().collect();
    is_feature_name(&meta.feature)
        && (1..=MAX_GROUP_MEMBERS).contains(&meta.ids.len())
        && distinct.len() == meta.ids.len()
        && meta.ids.iter().all(|id| is_id(id, "F-"))
        && meta.group.as_deref().is_none_or(|group| is_id(group, "G-"))
        && meta.label.chars().count() <= LABEL_CHARS
}

fn is_id(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix).is_some_and(|digits| {
        digits.starts_with(|c| matches!(c, '1'..='9')) && digits.bytes().all(|b| b.is_ascii_digit())
    })
}

fn chip(path: &str, quote: String, findings: FindingsMeta) -> Attachment {
    Attachment {
        kind: AttachmentKind::Findings,
        path: path.to_owned(),
        anchor: None,
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote,
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: Some(findings),
    }
}
