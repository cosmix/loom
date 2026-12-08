//! `loom plan refs`: the documents that depend on a planning document or one of its headings.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use crate::context::untrusted::inline_safe;
use crate::planning::project::Project;
use crate::planning::refs::{dependents, Dependent, RefsError};

#[derive(Serialize)]
struct RefsReport<'a> {
    target: &'a Path,
    anchor: Option<&'a str>,
    refs: &'a [Dependent],
}

/// Print `message` as the command's one stderr line and exit 2, with nothing on stdout.
fn fail(message: &str) -> ! {
    eprintln!("loom plan refs: {message}");
    std::process::exit(2);
}

fn load_project() -> Project {
    let cwd =
        std::env::current_dir().unwrap_or_else(|error| fail(&inline_safe(&error.to_string())));
    let root = crate::git::revision::toplevel(&cwd).unwrap_or_else(|error| {
        fail(&format!(
            "{} is not inside a git repository ({})",
            inline_safe(&cwd.to_string_lossy()),
            inline_safe(&format!("{error:#}"))
        ))
    });
    Project::load(&root).unwrap_or_else(|error| fail(&inline_safe(&format!("{error:#}"))))
}

/// The absolute `path` relative to `root`, when it lies under it. The parent is resolved the way
/// git resolves the root; the file name stays, since a document may itself be a symlink.
fn under_root(path: &Path, root: &Path) -> Option<PathBuf> {
    let parent = std::fs::canonicalize(path.parent()?).ok()?;
    let root = std::fs::canonicalize(root).ok()?;
    Some(parent.strip_prefix(root).ok()?.join(path.file_name()?))
}

/// Split `<path>[#<anchor>]` into a repository-relative path and a non-empty anchor.
fn split_target<'a>(target: &'a str, root: &Path) -> (PathBuf, Option<&'a str>) {
    let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
    let path = Path::new(path);
    let relative = if path.is_absolute() {
        under_root(path, root).unwrap_or_else(|| path.to_path_buf())
    } else {
        path.strip_prefix(".").unwrap_or(path).to_path_buf()
    };
    let relative = relative.components().collect();
    (relative, Some(anchor).filter(|anchor| !anchor.is_empty()))
}

/// The error as one terminal-safe line. A list of copies is neutralized path by path, because
/// the length cut of a whole line would drop copies the user has to see.
fn refusal(error: &RefsError) -> String {
    let listed = |paths: &[PathBuf]| {
        let paths: Vec<_> = paths
            .iter()
            .map(|path| inline_safe(&path.to_string_lossy()))
            .collect();
        paths.join(", ")
    };
    match error {
        RefsError::PlanCopies { slug, paths } => format!(
            "plan {} has more than one copy: {}",
            inline_safe(slug),
            listed(paths)
        ),
        RefsError::SharedId { id, paths } => format!(
            "more than one document has the id {}: {}",
            inline_safe(id),
            listed(paths)
        ),
        _ => inline_safe(&error.to_string()),
    }
}

fn human_lines(target: &str, refs: &[Dependent]) -> Vec<String> {
    let target = inline_safe(target);
    if refs.is_empty() {
        return vec![format!("No documents depend on {target}.")];
    }
    let header = format!("{} references to {target}:", refs.len());
    let rows = refs.iter().map(|dependent| {
        format!(
            "  {}:{}  {}  {}{}",
            inline_safe(&dependent.path.to_string_lossy()),
            dependent.line,
            dependent.kind.as_str(),
            inline_safe(&dependent.text),
            if dependent.locked { " (locked)" } else { "" }
        )
    });
    std::iter::once(header).chain(rows).collect()
}

/// Print what depends on `target` (`<path>[#<anchor>]`) for `loom plan refs`.
pub fn execute(target: &str, json: bool) -> Result<()> {
    let project = load_project();
    let (path, anchor) = split_target(target, &project.root);
    let refs = dependents(&project, &path, anchor).unwrap_or_else(|error| fail(&refusal(&error)));
    if json {
        let report = RefsReport {
            target: &path,
            anchor,
            refs: &refs,
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let mut shown = path.to_string_lossy().into_owned();
        if let Some(anchor) = anchor {
            shown = format!("{shown}#{anchor}");
        }
        for line in human_lines(&shown, &refs) {
            println!("{line}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planning::refs::RefKind;

    fn dependent(path: &str, text: &str, locked: bool) -> Dependent {
        Dependent {
            path: PathBuf::from(path),
            line: 3,
            kind: RefKind::Link,
            text: text.to_string(),
            anchor: None,
            locked,
        }
    }

    #[test]
    fn human_lines_carry_no_control_bytes_and_mark_locked_documents() {
        let refs = [dependent("doc/\u{7}a.md", "\u{1b}[31mred", true)];
        let lines = human_lines("doc/\u{1b}t.md", &refs);
        assert_eq!(lines.len(), 2);
        assert!(
            !lines.iter().any(|line| line.contains(['\u{1b}', '\u{7}'])),
            "{lines:?}"
        );
        assert!(lines[1].ends_with(" (locked)"), "{lines:?}");
        assert!(lines[1].contains(":3  link  "), "{lines:?}");
    }

    #[test]
    fn human_lines_say_when_nothing_depends_on_the_target() {
        assert_eq!(
            human_lines("doc/a.md#x", &[]),
            ["No documents depend on doc/a.md#x."]
        );
    }

    #[test]
    fn refusal_names_every_copy_past_the_line_cut() {
        let long = "x".repeat(90);
        let paths = vec![
            PathBuf::from(format!("doc/plans/{long}/PLAN-a.md")),
            PathBuf::from(format!("doc/plans/{long}/archive/PLAN-a.md")),
            PathBuf::from("doc/plans/PLAN-\u{1b}last.md"),
        ];
        let slug = "a".to_string();
        let line = refusal(&RefsError::PlanCopies { slug, paths });
        assert!(line.contains("archive/PLAN-a.md"), "{line}");
        assert!(line.ends_with("last.md"), "{line}");
        assert!(!line.contains('\u{1b}'), "{line}");
    }

    #[test]
    fn split_target_strips_the_dot_prefix_and_an_empty_anchor() {
        let root = Path::new("/nowhere");
        let expected = PathBuf::from("doc/a.md");
        assert_eq!(split_target("./doc/a.md#", root), (expected.clone(), None));
        assert_eq!(split_target("doc/a.md#x", root), (expected, Some("x")));
    }

    #[test]
    fn split_target_makes_a_path_under_the_root_relative() {
        let temp = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(temp.path().join("doc")).unwrap();
        let target = temp.path().join("doc/a.md");
        let (path, anchor) = split_target(target.to_str().unwrap(), temp.path());
        assert_eq!((path, anchor), (PathBuf::from("doc/a.md"), None));
    }
}
