use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

fn collect_rs(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read directory") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            collect_rs(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

fn is_test_path(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str() == "tests")
        || path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name == "tests.rs" || name.ends_with("_tests.rs") || name.starts_with("tests_")
        })
}

fn production_end(lines: &[&str]) -> usize {
    let module = Regex::new(r"^\s*(pub(\([^)]*\))?\s+)?mod\s+\w+\s*\{\s*$").unwrap();
    lines
        .iter()
        .enumerate()
        .find_map(|(i, line)| {
            (line.trim() == "#[cfg(test)]"
                && lines[i + 1..]
                    .iter()
                    .find(|line| !line.trim().is_empty())
                    .is_some_and(|line| module.is_match(line)))
            .then_some(i)
        })
        .unwrap_or(lines.len())
}

fn scan_rust(needle: &str, allowed: &[(&str, &str)]) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&root, &mut files);
    let mut found = Vec::new();
    for file in files {
        let rel = file.strip_prefix(&root).unwrap();
        if is_test_path(rel) || allowed.iter().any(|(path, _)| rel == Path::new(path)) {
            continue;
        }
        let content = fs::read_to_string(&file).expect("read source");
        let lines: Vec<_> = content.lines().collect();
        let mut compact = String::new();
        let mut line_numbers = Vec::new();
        for (i, line) in lines[..production_end(&lines)].iter().enumerate() {
            for ch in line.chars().filter(|ch| !ch.is_whitespace()) {
                compact.push(ch);
                line_numbers.extend(std::iter::repeat_n(i + 1, ch.len_utf8()));
            }
        }
        for (offset, _) in compact.match_indices(needle) {
            found.push(format!("{}:{}", rel.display(), line_numbers[offset]));
        }
    }
    found.sort();
    found
}

#[test]
fn raw_git_commands_only_in_the_runner() {
    let allowed = [
        ("git/runner.rs", "the runner's spawning core"),
        (
            "git/user_git.rs",
            "the operator's own git with hooks, pinned in place by host_route",
        ),
    ];
    let found = scan_rust(&["Command::new(", "\"git\")"].concat(), &allowed);
    assert!(found.is_empty(), "unsanctioned git commands: {found:#?}");
}

#[test]
fn unrouted_core_only_in_pinning_code() {
    let reason = "builds or verifies the pin itself, so routing would recurse";
    let allowed = [
        ("git/runner.rs", reason),
        ("git/runner/stream.rs", reason),
        ("git/worktree/pinned.rs", reason),
        ("git/worktree/pinned_settings.rs", reason),
        ("git/worktree/config_worktree.rs", reason),
        ("git/worktree/pinned_in_place.rs", reason),
    ];
    let found = scan_rust(&["run_git_", "unrouted"].concat(), &allowed);
    assert!(found.is_empty(), "unsanctioned unrouted calls: {found:#?}");
}

fn shell_pattern() -> Regex {
    Regex::new(&[r"(^|[;&|(]|\$\(|", "`", r")\s*git\s+[-a-z]"].concat()).unwrap()
}

fn strip_quotes(line: &str) -> String {
    let mut output = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if (ch == '\'' || ch == '"') && chars.clone().any(|next| next == ch) {
            for next in chars.by_ref() {
                if next == ch {
                    break;
                }
            }
        } else {
            output.push(ch);
        }
    }
    output
}

#[test]
fn shell_hooks_run_no_git_outside_git_side_hooks() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../loom-hooks");
    let reason = "git-side hook: runs inside the git process that invoked it, the operator's or a sandboxed session's, never loom's host process";
    let allowed = [
        ("git-reference-transaction-hook.sh", reason),
        ("git-pre-commit-hook.sh", reason),
    ];
    let pattern = shell_pattern();
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).expect("read hooks") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "sh")
            || !path.is_file()
            || allowed
                .iter()
                .any(|(name, _)| path.file_name().is_some_and(|file| file == *name))
        {
            continue;
        }
        let content = fs::read_to_string(&path).expect("read hook");
        for (i, line) in content.lines().enumerate() {
            if !line.trim_start().starts_with('#') && pattern.is_match(&strip_quotes(line)) {
                found.push(format!("{}:{}", path.display(), i + 1));
            }
        }
    }
    found.sort();
    assert!(found.is_empty(), "unsanctioned hook calls: {found:#?}");
}

#[test]
fn regex_ignores_a_bare_git_word() {
    let pattern = shell_pattern();
    assert!(!pattern.is_match(&strip_quotes(r#"[[ "$x" == git ]]"#)));
    assert!(pattern.is_match(&strip_quotes("status=$(git status --porcelain)")));
}
