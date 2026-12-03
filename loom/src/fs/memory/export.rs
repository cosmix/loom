//! Export and formatting functions for memory journal content.

use super::query::{entries_of_type, get_recent_entries};
use super::storage::read_journal;
use super::types::{MemoryEntry, MemoryEntryType};
use crate::utils::truncate_for_display;
use std::path::Path;

/// Format memory entries for embedding in a signal
pub fn format_memory_for_signal(
    work_dir: &Path,
    stage_id: &str,
    max_entries: usize,
) -> Option<String> {
    let journal = read_journal(work_dir, stage_id).ok()?;

    if journal.entries.is_empty() {
        return None;
    }

    let recent = get_recent_entries(&journal, max_entries);
    if recent.is_empty() {
        return None;
    }

    let notes = entries_of_type(recent.iter().copied(), MemoryEntryType::Note);
    let decisions = entries_of_type(recent.iter().copied(), MemoryEntryType::Decision);
    let questions = entries_of_type(recent.iter().copied(), MemoryEntryType::Question);
    let changes = entries_of_type(recent.iter().copied(), MemoryEntryType::Change);

    let mut output = String::new();
    let render_entry =
        |entry: &MemoryEntry| entry_line(entry, &truncate_for_display(&entry.content, 150));
    push_section(&mut output, "### Notes\n\n", &notes, render_entry);
    push_section(&mut output, "### Decisions\n\n", &decisions, |entry| {
        let mut line = render_entry(entry);
        if let Some(ctx) = &entry.context {
            line.push_str(&format!(
                "  - *Rationale:* {}\n",
                truncate_for_display(ctx, 100)
            ));
        }
        line
    });
    push_section(
        &mut output,
        "### Open Questions\n\n",
        &questions,
        render_entry,
    );
    push_suggestions_section(&mut output, recent.iter().copied(), 150);
    push_section(&mut output, "### Changes\n\n", &changes, render_entry);

    Some(output)
}

/// Format memory for inclusion in handoff file
pub fn format_memory_for_handoff(work_dir: &Path, stage_id: &str) -> Option<String> {
    let journal = read_journal(work_dir, stage_id).ok()?;
    let entries: Vec<_> = journal
        .entries
        .iter()
        .filter(|entry| entry.entry_type != MemoryEntryType::Receipt)
        .collect();

    if entries.is_empty() {
        return None;
    }

    let mut output = String::new();
    output.push_str("## Stage Memory\n\n");
    output.push_str(&format!(
        "Memory journal from stage {} ({} entries).\n\n",
        stage_id,
        entries.len()
    ));

    // Include all decisions, questions, suggestions and changes (they're important for handoffs)
    let decisions = entries_of_type(entries.iter().copied(), MemoryEntryType::Decision);
    let questions = entries_of_type(entries.iter().copied(), MemoryEntryType::Question);
    let changes = entries_of_type(entries.iter().copied(), MemoryEntryType::Change);

    push_section(&mut output, "### Decisions Made\n\n", &decisions, |entry| {
        let mut line = entry_line(entry, &entry.content);
        if let Some(ctx) = &entry.context {
            line.push_str(&format!("  - *Rationale:* {ctx}\n"));
        }
        line
    });
    push_section(&mut output, "### Open Questions\n\n", &questions, |entry| {
        entry_line(entry, &entry.content)
    });
    push_suggestions_section(&mut output, entries.iter().copied(), 200);
    push_section(&mut output, "### Files Changed\n\n", &changes, |entry| {
        entry_line(entry, &entry.content)
    });

    append_recent_notes(&mut output, &entries);

    Some(output)
}

/// Append the "Recent Notes" section: the last 5 note entries, most recent first.
fn append_recent_notes(output: &mut String, entries: &[&MemoryEntry]) {
    let mut notes = entries_of_type(entries.iter().copied(), MemoryEntryType::Note);
    notes.reverse();
    notes.truncate(5);
    push_section(output, "### Recent Notes\n\n", &notes, |entry| {
        entry_line(entry, &truncate_for_display(&entry.content, 200))
    });
}

fn entry_line(entry: &MemoryEntry, text: &str) -> String {
    format!("- **[{}]** {}\n", entry.timestamp.format("%H:%M"), text)
}

fn push_section(
    output: &mut String,
    heading: &str,
    entries: &[&MemoryEntry],
    render: impl Fn(&MemoryEntry) -> String,
) {
    if entries.is_empty() {
        return;
    }
    output.push_str(heading);
    for entry in entries {
        output.push_str(&render(entry));
    }
    output.push('\n');
}

/// Append a `### Suggestions` section listing every suggestion among
/// `entries` with the id `loom memory resolve` takes, its content truncated
/// to `max_chars`. Appends nothing when there is no suggestion.
fn push_suggestions_section<'a>(
    output: &mut String,
    entries: impl IntoIterator<Item = &'a MemoryEntry>,
    max_chars: usize,
) {
    let suggestions = entries_of_type(entries, MemoryEntryType::Suggestion);
    if suggestions.is_empty() {
        return;
    }
    output.push_str("### Suggestions\n\n");
    for entry in suggestions {
        output.push_str(&format!(
            "- **[{}]** `{}` {}\n",
            entry.timestamp.format("%H:%M"),
            entry.id,
            truncate_for_display(&entry.content, max_chars)
        ));
    }
    output.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::memory::append_entry;

    #[test]
    fn test_truncate_for_display_short() {
        let result = truncate_for_display("hello world", 20);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_truncate_for_display_exact() {
        let result = truncate_for_display("hello", 5);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_truncate_for_display_long() {
        let result = truncate_for_display("hello world", 8);
        assert_eq!(result, "hello w…");
    }

    #[test]
    fn test_truncate_for_display_multiline() {
        let result = truncate_for_display("hello\nworld", 20);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_truncate_for_display_utf8_emoji() {
        // Emoji are multi-byte (4 bytes each)
        // "🎉🎊🎁" = 3 chars but 12 bytes
        let input = "🎉🎊🎁🎈🎂";
        let result = truncate_for_display(input, 4);
        // Should truncate to 3 chars + ellipsis
        assert_eq!(result, "🎉🎊🎁…");
        // Verify no panic on multi-byte boundary
    }

    #[test]
    fn test_truncate_for_display_utf8_cjk() {
        // CJK characters are 3 bytes each
        let input = "你好世界";
        let result = truncate_for_display(input, 3);
        assert_eq!(result, "你好…");
    }

    #[test]
    fn test_truncate_for_display_utf8_mixed() {
        // Mix ASCII and multi-byte
        // "hello🎉world" = 11 chars (5 ASCII + 1 emoji + 5 ASCII)
        let input = "hello🎉world";
        let result = truncate_for_display(input, 8);
        // max=8: take 7 chars + ellipsis = "hello🎉w…"
        assert_eq!(result, "hello🎉w…");
    }

    #[test]
    fn signal_and_handoff_list_suggestions_with_their_ids() {
        let temp = tempfile::tempdir().unwrap();
        let suggestion = MemoryEntry::new(MemoryEntryType::Suggestion, "tidy it".to_string());
        let note = MemoryEntry::new(MemoryEntryType::Note, "plain note".to_string());
        append_entry(temp.path(), "stage-a", &note).unwrap();
        append_entry(temp.path(), "stage-a", &suggestion).unwrap();
        let line = format!("`{}` tidy it", suggestion.id);

        for rendered in [
            format_memory_for_signal(temp.path(), "stage-a", 10).unwrap(),
            format_memory_for_handoff(temp.path(), "stage-a").unwrap(),
        ] {
            let after_heading = rendered.split("### Suggestions\n\n").nth(1).unwrap();
            let section = after_heading.split("### ").next().unwrap();
            assert!(section.contains(&line), "{rendered}");
            assert!(!section.contains("plain note"), "{rendered}");
        }
    }
}
