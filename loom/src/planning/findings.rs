//! A feature's Markdown findings ledger, with level-two finding and group headings.

pub mod apply;
mod body;
mod edit;
mod import;
pub mod pending;
mod same;
mod status;
mod text;
pub mod write;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod apply_contract_tests;

#[cfg(test)]
mod apply_tests;

#[cfg(test)]
mod write_contract_tests;

#[cfg(test)]
mod write_tests;

#[cfg(test)]
mod import_tests;

#[cfg(test)]
mod ledger_contract_tests;

use std::collections::HashSet;
use std::path::PathBuf;

use crate::fs::docs_root::DocsRoot;
use crate::planning::kinds;
use crate::planning::sections::{normalized_hash, sections_of};
use crate::planning::trace::settle::short_hash;
use crate::utils::text::single_line;
use body::{scan, Body};

pub use edit::{
    append_entry, set_group, set_importance, set_note, set_pinned, set_sorted, set_status,
    upsert_group, NewEntry,
};
pub use import::import_review;
pub(crate) use import::import_run_review;
pub use pending::import_pending;
pub use same::same_finding;
pub use status::{FindingStatus, Importance};
pub use text::{paragraph, reason, title};

pub const LEDGER_FILE: &str = "findings.md";
pub const MAX_GROUP_MEMBERS: usize = 200;

pub const BAD_ENTRY: &str = "findings-bad-entry";
pub const DUPLICATE_ID: &str = "findings-duplicate-id";
pub const BAD_STATUS: &str = "findings-bad-status";
pub const OLD_FORMAT: &str = "findings-old-format";
pub const UNKNOWN_GROUP: &str = "findings-unknown-group";

/// One ledger entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub text: String,
    pub where_: Option<String>,
    pub source: Option<String>,
    pub group: Option<String>,
    pub importance: Importance,
    pub status: FindingStatus,
    pub decided_by: Option<String>,
    pub note: Option<String>,
    pub sorted: Option<String>,
    pub pinned: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindingGroup {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub importance: Importance,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerProblem {
    pub code: &'static str,
    /// The 1-based line of the problem.
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    pub findings: Vec<Finding>,
    pub groups: Vec<FindingGroup>,
    pub problems: Vec<LedgerProblem>,
}

/// What an entry's `Sorted:` line records of the text it was sorted with.
pub fn sorted_hash(text: &str) -> String {
    short_hash(&normalized_hash(text))
}

pub fn ledger_path(feature: &str, root: &DocsRoot) -> PathBuf {
    kinds::plans_dir(Some(feature), root).join(LEDGER_FILE)
}

pub fn parse(text: &str) -> Ledger {
    let doc = sections_of(text);
    let lines: Vec<_> = text.lines().collect();
    let mut ledger = Ledger::default();
    let mut ids = HashSet::new();
    let mut group_refs = Vec::new();
    let mut warned_legacy = false;
    for heading in doc.headings.iter().filter(|h| h.level == 2) {
        let line = heading.span.start_line + 1;
        let Some((id, title)) = split_heading(&heading.title) else {
            ledger.problem(
                BAD_ENTRY,
                line,
                format!("invalid ledger heading: {}", heading.title),
            );
            continue;
        };
        let end = heading.span.end_line.min(lines.len());
        let lines = &lines[line.min(end)..end];
        let body = scan(lines);
        if !warned_legacy {
            warned_legacy = ledger.record_legacy(&body, line, lines);
        }
        if !ids.insert(id) {
            ledger.problem(
                DUPLICATE_ID,
                line,
                format!("{id} is used by more than one entry"),
            );
            continue;
        }
        let text = text::unescape(&lines[body.text_start..].join("\n"));
        if id.starts_with("G-") {
            ledger.groups.push(read_group(id, title, text, &body));
            continue;
        }
        if let Some((at, _)) = body.get("Group:") {
            group_refs.push((ledger.findings.len(), line + at + 1));
        }
        ledger.push_finding(finding_fields(id, title, text, &body), &body, line);
    }
    ledger.resolve_groups(group_refs);
    ledger
}

impl Ledger {
    fn push_finding(&mut self, mut finding: Finding, body: &Body<'_>, line: usize) {
        match read_status(body) {
            Some(status) => finding.status = status,
            None => self.problem(
                BAD_STATUS,
                line,
                format!(
                    "{} has a missing or unknown Status, read as open",
                    finding.id
                ),
            ),
        }
        self.findings.push(finding);
    }

    fn problem(&mut self, code: &'static str, line: usize, message: String) {
        self.problems.push(LedgerProblem {
            code,
            line,
            message,
        });
    }

    fn record_legacy(&mut self, body: &Body<'_>, heading: usize, lines: &[&str]) -> bool {
        let status_line = lines[..body.text_start].iter().position(|line| {
            line.strip_prefix("Status:")
                .is_some_and(|value| FindingStatus::parse_legacy(value.trim()).is_some())
        });
        let first = body.first_legacy.into_iter().chain(status_line).min();
        let Some(at) = first else {
            return false;
        };
        let line = heading + at + 1;
        self.problem(
            OLD_FORMAT,
            line,
            format!("old findings format at line {line}"),
        );
        true
    }

    fn resolve_groups(&mut self, references: Vec<(usize, usize)>) {
        let known: HashSet<_> = self.groups.iter().map(|g| g.id.as_str()).collect();
        for (index, line) in references {
            let finding = &mut self.findings[index];
            if finding
                .group
                .as_deref()
                .is_some_and(|group| !known.contains(group))
            {
                let group = finding.group.take().unwrap_or_default();
                self.problems.push(LedgerProblem {
                    code: UNKNOWN_GROUP,
                    line,
                    message: format!("{} names missing group {group}", finding.id),
                });
            }
        }
    }
}

fn read_status(body: &Body<'_>) -> Option<FindingStatus> {
    let value = body.value("Status:")?;
    FindingStatus::parse(value).or_else(|| FindingStatus::parse_legacy(value))
}

fn finding_fields(id: &str, title: &str, text: String, body: &Body<'_>) -> Finding {
    let value = |key| body.value(key).map(str::to_owned);
    Finding {
        id: id.to_owned(),
        title: title.to_owned(),
        text,
        where_: value("Where:"),
        source: value("Source:"),
        group: value("Group:"),
        importance: read_importance(body),
        decided_by: value("Decided-by:"),
        note: body.value("Note:").and_then(reason),
        sorted: value("Sorted:"),
        pinned: body.value("Pinned:") == Some("yes"),
        status: FindingStatus::Open,
    }
}

fn read_group(id: &str, title: &str, summary: String, body: &Body<'_>) -> FindingGroup {
    FindingGroup {
        id: id.to_owned(),
        title: title.to_owned(),
        summary,
        importance: read_importance(body),
        pinned: body.value("Pinned:") == Some("yes"),
    }
}

fn read_importance(body: &Body<'_>) -> Importance {
    body.value("Importance:")
        .and_then(Importance::parse)
        .unwrap_or_default()
}

fn split_heading(heading: &str) -> Option<(&str, &str)> {
    let (id, title) = heading.split_once(' ')?;
    let title = title.trim();
    let valid = id_number(id, "F-").is_some() || id_number(id, "G-").is_some();
    (valid && !title.is_empty()).then_some((id, title))
}

fn id_number(id: &str, prefix: &str) -> Option<u64> {
    let digits = id.strip_prefix(prefix)?;
    let number: u64 = digits.parse().ok()?;
    (number >= 1 && digits == number.to_string()).then_some(number)
}

pub fn next_id(ledger: &Ledger) -> String {
    next_entry_id("F-", ledger.findings.iter().map(|f| f.id.as_str()))
}

pub fn next_group_id(ledger: &Ledger) -> String {
    next_entry_id("G-", ledger.groups.iter().map(|g| g.id.as_str()))
}

fn next_entry_id<'a>(prefix: &str, ids: impl Iterator<Item = &'a str> + Clone) -> String {
    let numbers = ids.filter_map(|id| id_number(id, prefix));
    let highest = numbers.clone().max().unwrap_or(0);
    let next = highest.checked_add(1).unwrap_or_else(|| {
        let occupied: HashSet<_> = numbers.collect();
        (1..).find(|n| !occupied.contains(n)).expect("an unused id")
    });
    format!("{prefix}{next}")
}

/// Render one finding in ledger format.
pub fn entry_text(finding: &Finding) -> String {
    let mut out = format!("## {} {}\n\n", finding.id, title(&finding.title));
    let clean = |value: &Option<String>| value.as_deref().map(single_line);
    for (key, value) in [
        ("Where:", clean(&finding.where_)),
        ("Source:", clean(&finding.source)),
        ("Group:", clean(&finding.group)),
        ("Importance:", Some(finding.importance.as_str().to_owned())),
        ("Status:", Some(finding.status.render())),
        ("Decided-by:", clean(&finding.decided_by)),
        ("Note:", finding.note.as_deref().and_then(reason)),
        ("Sorted:", clean(&finding.sorted)),
        ("Pinned:", finding.pinned.then(|| "yes".to_owned())),
    ] {
        if let Some(value) = value {
            out.push_str(&format!("{key} {value}\n"));
        }
    }
    out.push_str(&format!("\n{}\n", paragraph(&finding.text)));
    out
}

/// Render one group in ledger format.
pub fn group_text(group: &FindingGroup) -> String {
    let pinned = if group.pinned { "Pinned: yes\n" } else { "" };
    format!(
        "## {} {}\n\nImportance: {}\n{pinned}\n{}\n",
        group.id,
        title(&group.title),
        group.importance.as_str(),
        paragraph(&group.summary)
    )
}
