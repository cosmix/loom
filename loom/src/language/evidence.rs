//! Single-directory manifest evidence shared by language and project detection.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::fs::safe_read::is_regular_no_follow;

use super::registry;

const MAX_FILE_BYTES: usize = 256 * 1024;
const MAX_LISTED_ENTRIES: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LanguageEvidence {
    Rust,
    TypeScript,
    JavaScript,
    Python,
    Go,
    Java,
    Kotlin,
    Scala,
    CSharp,
    Ruby,
    Php,
    Swift,
    Elixir,
    Cpp,
    Dart,
}

use LanguageEvidence::*;

impl LanguageEvidence {
    const ALL: [Self; 15] = [
        Rust, TypeScript, JavaScript, Python, Go, Java, Kotlin, Scala, CSharp, Ruby, Php, Swift,
        Elixir, Cpp, Dart,
    ];

    fn id(self) -> &'static str {
        match self {
            Rust => "rust",
            TypeScript => "typescript",
            JavaScript => "javascript",
            Python => "python",
            Go => "go",
            Java => "java",
            Kotlin => "kotlin",
            Scala => "scala",
            CSharp => "csharp",
            Ruby => "ruby",
            Php => "php",
            Swift => "swift",
            Elixir => "elixir",
            Cpp => "cpp",
            Dart => "dart",
        }
    }

    fn spec(self) -> &'static registry::LanguageSpec {
        registry::by_id(self.id()).expect("every evidence language has a registry row")
    }

    pub(crate) fn project_kind(self) -> &'static str {
        self.spec()
            .skill
            .expect("every evidence language has a skill")
    }
}

pub(crate) fn detect(dir: &Path) -> BTreeSet<LanguageEvidence> {
    let mut found = BTreeSet::new();
    if !dir
        .symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_dir())
    {
        return found;
    }
    for language in LanguageEvidence::ALL {
        if language
            .spec()
            .manifests
            .iter()
            .any(|&name| name != "package.json" && is_regular_no_follow(&dir.join(name)))
        {
            found.insert(language);
        }
    }
    add_extensions(dir, &mut found);
    add_package(dir, &mut found);
    found
}

fn add_extensions(dir: &Path, found: &mut BTreeSet<LanguageEvidence>) {
    let suffixes: Vec<_> = LanguageEvidence::ALL
        .into_iter()
        .flat_map(|language| {
            language
                .spec()
                .manifest_suffixes
                .iter()
                .filter_map(move |suffix| Some((language, suffix.strip_prefix('.')?)))
        })
        .collect();
    for file in files_where(dir, |_| true) {
        let Some(ext) = file.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        for &(language, suffix) in &suffixes {
            if suffix.eq_ignore_ascii_case(ext) {
                found.insert(language);
            }
        }
    }
}

fn add_package(dir: &Path, found: &mut BTreeSet<LanguageEvidence>) {
    if is_regular_no_follow(&dir.join("package.json")) {
        if read_json(dir, &dir.join("package.json")).is_some_and(|package| {
            has_dependency(
                &package,
                &["dependencies", "devDependencies", "peerDependencies"],
                "typescript",
            )
        }) {
            found.insert(TypeScript);
        }
        if !found.contains(&TypeScript) {
            found.insert(JavaScript);
        }
    }
}

pub(crate) fn read_json(root: &Path, path: &Path) -> Option<Value> {
    serde_json::from_slice(&read_bounded(root, path)?).ok()
}

/// The bytes of `path` beneath `root`, up to `MAX_FILE_BYTES`; `None` for a path outside
/// `root`, a symlink, a non-regular file, an oversized file or a failed read.
///
/// Filters obvious non-files early; the anchored reader enforces the actual symlink and
/// non-regular-file checks even if the path changes after this filter.
pub(crate) fn read_bounded(root: &Path, path: &Path) -> Option<Vec<u8>> {
    let relative = path.strip_prefix(root).ok()?;
    if !is_regular_no_follow(path) {
        return None;
    }
    crate::fs::safe_read::read_bounded(root, relative, MAX_FILE_BYTES).ok()
}

pub(crate) fn has_dependency(manifest: &Value, sections: &[&str], name: &str) -> bool {
    sections.iter().any(|section| {
        manifest
            .get(section)
            .and_then(Value::as_object)
            .is_some_and(|deps| deps.contains_key(name))
    })
}

pub(crate) fn files_where(
    dir: &Path,
    matches: impl Fn(&str) -> bool,
) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .take(MAX_LISTED_ENTRIES)
        .flatten()
        .filter(|entry| is_regular_no_follow(&entry.path()))
        .filter(move |entry| matches(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
}
