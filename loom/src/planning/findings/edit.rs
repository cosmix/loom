//! Targeted, byte-preserving edits to a ledger's Markdown.

use anyhow::{bail, ensure, Result};

use super::body::{scan, META_KEYS};
use super::{
    entry_text, group_text, id_number, next_id, paragraph, parse, reason, split_heading, title,
    Finding, FindingGroup, FindingStatus, Importance,
};
use crate::planning::sections::sections_of;
use crate::utils::text::single_line;

pub(super) const LEDGER_TITLE: &str = "# Findings\n";

pub struct NewEntry<'a> {
    pub text: &'a str,
    pub where_: Option<&'a str>,
    pub importance: Importance,
    pub decided_by: Option<&'a str>,
}

pub fn append_entry(text: &str, entry: NewEntry<'_>) -> Result<String> {
    let body = single_line(entry.text);
    ensure!(!body.is_empty(), "a finding needs text");
    let finding = Finding {
        id: next_id(&parse(text)),
        title: title(&body),
        text: body,
        where_: entry.where_.map(str::to_owned),
        importance: entry.importance,
        decided_by: entry.decided_by.map(str::to_owned),
        ..Finding::default()
    };
    let mut out = text.to_owned();
    append_block(&mut out, &entry_text(&finding));
    Ok(out)
}

pub fn set_status(
    text: &str,
    id: &str,
    status: &FindingStatus,
    decided_by: Option<&str>,
) -> Result<String> {
    ensure!(
        status.is_valid(),
        "the status {:?} has no usable detail",
        status.render()
    );
    edit_finding(text, id, |entry| {
        entry.set_meta("Status:", Some(&status.render()));
        if status.is_open() {
            entry.set_meta("Decided-by:", None);
        } else if let Some(person) = decided_by {
            entry.set_meta("Decided-by:", Some(&single_line(person)));
        }
    })
}

pub fn set_group(text: &str, ids: &[String], group: Option<&str>) -> Result<String> {
    if let Some(group) = group {
        ensure!(
            parse(text).groups.iter().any(|g| g.id == group),
            "unknown group {group}"
        );
    }
    let mut out = text.to_owned();
    for id in ids {
        out = edit_finding(&out, id, |entry| entry.set_meta("Group:", group))?;
    }
    Ok(out)
}

pub fn set_pinned(text: &str, id: &str, pinned: bool) -> Result<String> {
    edit_finding(text, id, |entry| {
        entry.set_meta("Pinned:", pinned.then_some("yes"))
    })
}

pub fn set_sorted(text: &str, id: &str, hash: &str) -> Result<String> {
    edit_finding(text, id, |entry| {
        entry.set_meta("Sorted:", Some(&single_line(hash)))
    })
}

pub fn set_importance(text: &str, id: &str, importance: Importance) -> Result<String> {
    edit_finding(text, id, |entry| {
        entry.set_meta("Importance:", Some(importance.as_str()))
    })
}

pub fn set_note(text: &str, id: &str, note: Option<&str>) -> Result<String> {
    let note = note.and_then(reason);
    edit_finding(text, id, |entry| entry.set_meta("Note:", note.as_deref()))
}

pub fn upsert_group(text: &str, group: FindingGroup) -> Result<String> {
    ensure!(
        id_number(&group.id, "G-").is_some(),
        "invalid group id {}",
        group.id
    );
    if let Some(out) = edit_section(text, &group.id, |entry, old_title| {
        let title = title(&group.title);
        if title != old_title {
            entry.replace_line(0, &format!("## {} {title}", group.id));
        }
        entry.set_meta("Importance:", Some(group.importance.as_str()));
        entry.set_meta("Pinned:", group.pinned.then_some("yes"));
        entry.set_summary(&group.summary);
    }) {
        return Ok(out);
    }
    let mut out = text.to_owned();
    append_block(&mut out, &group_text(&group));
    Ok(out)
}

fn edit_finding(text: &str, id: &str, edit: impl FnOnce(&mut EntryLines)) -> Result<String> {
    if id_number(id, "F-").is_none() {
        bail!("{id} is not a finding of the ledger");
    }
    edit_section(text, id, |entry, _| edit(entry))
        .ok_or_else(|| anyhow::anyhow!("{id} is not a finding of the ledger"))
}

fn edit_section(text: &str, id: &str, edit: impl FnOnce(&mut EntryLines, &str)) -> Option<String> {
    let doc = sections_of(text);
    let heading = doc
        .headings
        .iter()
        .find(|h| h.level == 2 && split_heading(&h.title).is_some_and(|(found, _)| found == id))?;
    let lines: Vec<_> = text.split_inclusive('\n').collect();
    let start = heading.span.start_line;
    let end = heading.span.end_line.min(lines.len());
    let ending = if lines[start].ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut entry = EntryLines {
        lines: lines[start..end]
            .iter()
            .map(|&line| line.to_owned())
            .collect(),
        ending,
    };
    edit(&mut entry, split_heading(&heading.title)?.1);
    Some(format!(
        "{}{}{}",
        lines[..start].concat(),
        entry.lines.concat(),
        lines[end..].concat()
    ))
}

pub(super) fn append_block(out: &mut String, block: &str) {
    if out.is_empty() {
        out.push_str(LEDGER_TITLE);
    }
    let ending = if out
        .split_inclusive('\n')
        .next()
        .is_some_and(|line| line.ends_with("\r\n"))
    {
        "\r\n"
    } else {
        "\n"
    };
    if !out.ends_with('\n') {
        out.push_str(ending);
    }
    if !out.ends_with(&format!("{ending}{ending}")) {
        out.push_str(ending);
    }
    if ending == "\n" {
        out.push_str(block);
    } else {
        out.push_str(&block.replace('\n', ending));
    }
}

struct EntryLines {
    lines: Vec<String>,
    ending: &'static str,
}

impl EntryLines {
    fn body_lines(&self) -> Vec<&str> {
        self.lines[1..]
            .iter()
            .map(|line| line.trim_end_matches(['\r', '\n']))
            .collect()
    }

    fn set_meta(&mut self, key: &str, value: Option<&str>) {
        let views = self.body_lines();
        let body = scan(&views);
        let Some(value) = value else {
            for at in (0..body.text_start).rev() {
                if self.lines[at + 1].starts_with(key) {
                    self.lines.remove(at + 1);
                }
            }
            return;
        };
        let line = format!("{key} {value}");
        if let Some((at, old)) = body.get(key) {
            if old != value {
                self.replace_line(at + 1, &line);
            }
            return;
        }
        let higher = META_KEYS.iter().skip_while(|&&name| name != key).skip(1);
        let before = higher
            .filter_map(|name| body.get(name).map(|(at, _)| at + 1))
            .min();
        if let Some(position) = before.or_else(|| body.last_meta.map(|last| last + 2)) {
            self.insert(position, vec![format!("{line}{}", self.ending)]);
        } else {
            self.insert_first_meta(&line);
        }
    }

    fn insert_first_meta(&mut self, line: &str) {
        let mut position = 1;
        let mut added = Vec::new();
        if self
            .lines
            .get(position)
            .is_some_and(|line| line.trim().is_empty())
        {
            position += 1;
        } else {
            added.push(self.ending.to_owned());
        }
        added.push(format!("{line}{}", self.ending));
        if self
            .lines
            .get(position)
            .is_some_and(|line| !line.trim().is_empty())
        {
            added.push(self.ending.to_owned());
        }
        self.insert(position, added);
    }

    fn set_summary(&mut self, summary: &str) {
        let views = self.body_lines();
        let body_start = scan(&views).text_start;
        if super::text::unescape(&views[body_start..].join("\n")) == summary {
            return;
        }
        let start = body_start + 1;
        let end = self
            .lines
            .iter()
            .rposition(|line| !line.trim().is_empty())
            .map_or(start, |i| (i + 1).max(start));
        let rendered = paragraph(summary);
        if rendered.is_empty() {
            self.lines.drain(start..end);
        } else if start == end {
            let mut added = Vec::new();
            if !self.lines[start - 1].trim().is_empty() {
                added.push(self.ending.to_owned());
            }
            added.push(format!("{rendered}{}", self.ending));
            self.insert(start, added);
        } else {
            let ending = line_ending(&self.lines[end - 1]);
            self.lines
                .splice(start..end, [format!("{rendered}{ending}")]);
        }
    }

    fn replace_line(&mut self, index: usize, line: &str) {
        let ending = line_ending(&self.lines[index]);
        self.lines[index] = format!("{line}{ending}");
    }

    fn insert(&mut self, position: usize, added: Vec<String>) {
        let above = &mut self.lines[position - 1];
        if !above.ends_with('\n') {
            above.push_str(self.ending);
        }
        self.lines.splice(position..position, added);
    }
}

fn line_ending(line: &str) -> &str {
    &line[line.trim_end_matches(['\n', '\r']).len()..]
}
