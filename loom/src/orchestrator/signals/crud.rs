use anyhow::{bail, Context, Result};
use std::fs;
use std::os::fd::AsRawFd;
use std::path::Path;

use crate::fs::locking::MAX_LOCKED_FILE_BYTES;
use crate::fs::safe_fs::{safe_locked_write_in_workdir, safe_open_dirfd};
use crate::fs::safe_read::read_to_string_no_follow;

use super::format::format_dependency_table;
use super::parse::parse_signal_content;
use super::types::{DependencyStatus, SignalContent, SignalUpdates};

pub(super) fn read_signal_text(path: &Path) -> Result<String> {
    read_to_string_no_follow(path, MAX_LOCKED_FILE_BYTES).context("Failed to read signal file")
}

pub(super) fn write_signal_text(signals_dir: &Path, session_id: &str, content: &str) -> Result<()> {
    let dirfd = safe_open_dirfd(signals_dir).with_context(|| {
        format!(
            "Failed to open signals directory: {}",
            signals_dir.display()
        )
    })?;
    let filename = format!("{session_id}.md");
    safe_locked_write_in_workdir(dirfd.as_raw_fd(), Path::new(&filename), content.as_bytes())
        .with_context(|| {
            format!(
                "Failed to write signal file: {}",
                signals_dir.join(&filename).display()
            )
        })
}

pub fn update_signal(session_id: &str, updates: SignalUpdates, work_dir: &Path) -> Result<()> {
    let signal_path = work_dir.join("signals").join(format!("{session_id}.md"));

    if !signal_path.exists() {
        bail!("Signal file does not exist: {}", signal_path.display());
    }

    let mut content = read_signal_text(&signal_path)?;

    if let Some(tasks) = updates.add_tasks {
        insert_tasks(&mut content, &tasks);
    }
    if let Some(deps) = updates.update_dependencies {
        replace_dependency_table(&mut content, &deps);
    }
    if let Some(files) = updates.add_context_files {
        insert_context_files(&mut content, &files);
    }

    write_signal_text(&work_dir.join("signals"), session_id, &content)?;

    Ok(())
}

fn insert_tasks(content: &mut String, tasks: &[String]) {
    if !tasks.is_empty() {
        let task_section = tasks
            .iter()
            .enumerate()
            .map(|(i, task)| format!("{}. {}", i + 1, task))
            .collect::<Vec<_>>()
            .join("\n");

        if let Some(pos) = content.find("## Immediate Tasks") {
            // Find the next section, or append at the end if this is the last section
            if let Some(next_section) = content[pos..].find("\n\n## ") {
                let insert_pos = pos + next_section;
                content.insert_str(insert_pos, &format!("\n{task_section}"));
            } else {
                // No next section - append at the end of the file
                content.push_str(&format!("\n{task_section}\n"));
            }
        }
    }
}

fn replace_dependency_table(content: &mut String, deps: &[DependencyStatus]) {
    if !deps.is_empty() {
        let dep_table = format_dependency_table(deps);
        if let Some(start) = content.find("## Dependencies Status") {
            if let Some(table_start) = content[start..].find("| Dependency") {
                let abs_table_start = start + table_start;
                if let Some(next_section) = content[abs_table_start..].find("\n\n## ") {
                    let end_pos = abs_table_start + next_section;
                    content.replace_range(abs_table_start..end_pos, &dep_table);
                }
            }
        }
    }
}

fn insert_context_files(content: &mut String, files: &[String]) {
    if !files.is_empty() {
        let file_list = files
            .iter()
            .map(|f| format!("- {f}"))
            .collect::<Vec<_>>()
            .join("\n");

        if let Some(pos) = content.find("## Context Restoration") {
            if let Some(next_section) = content[pos..].find("\n\n## ") {
                let insert_pos = pos + next_section;
                content.insert_str(insert_pos, &format!("\n{file_list}"));
            }
        }
    }
}

pub fn remove_signal(session_id: &str, work_dir: &Path) -> Result<()> {
    let signal_path = work_dir.join("signals").join(format!("{session_id}.md"));

    if signal_path.exists() {
        fs::remove_file(&signal_path)
            .with_context(|| format!("Failed to remove signal file: {}", signal_path.display()))?;
    }

    Ok(())
}

pub fn read_signal(session_id: &str, work_dir: &Path) -> Result<Option<SignalContent>> {
    let signal_path = work_dir.join("signals").join(format!("{session_id}.md"));

    if !signal_path.exists() {
        return Ok(None);
    }

    let content = read_signal_text(&signal_path)?;

    let parsed = parse_signal_content(session_id, &content)?;
    Ok(Some(parsed))
}

pub fn list_signals(work_dir: &Path) -> Result<Vec<String>> {
    let signals_dir = work_dir.join("signals");

    if !signals_dir.exists() {
        return Ok(Vec::new());
    }

    let mut signals = Vec::new();

    for entry in fs::read_dir(signals_dir).context("Failed to read signals directory")? {
        let entry = entry.context("Failed to read directory entry")?;
        let path = entry.path();

        if path.extension().and_then(|s| s.to_str()) == Some("md") {
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                signals.push(name.to_string());
            }
        }
    }

    signals.sort();
    Ok(signals)
}
