//! Language detection for projects.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

pub(crate) mod evidence;
#[cfg(test)]
mod evidence_tests;
pub(crate) mod registry;
#[cfg(test)]
mod registry_contract_tests;

/// Detected programming language in a project
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DetectedLanguage {
    Rust,
    TypeScript,
    JavaScript,
    Python,
    Go,
    Java,
    CSharp,
    Ruby,
    Php,
    C,
    Cpp,
}

impl fmt::Display for DetectedLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DetectedLanguage::Rust => write!(f, "Rust"),
            DetectedLanguage::TypeScript => write!(f, "TypeScript"),
            DetectedLanguage::JavaScript => write!(f, "JavaScript"),
            DetectedLanguage::Python => write!(f, "Python"),
            DetectedLanguage::Go => write!(f, "Go"),
            DetectedLanguage::Java => write!(f, "Java"),
            DetectedLanguage::CSharp => write!(f, "C#"),
            DetectedLanguage::Ruby => write!(f, "Ruby"),
            DetectedLanguage::Php => write!(f, "PHP"),
            DetectedLanguage::C => write!(f, "C"),
            DetectedLanguage::Cpp => write!(f, "C++"),
        }
    }
}

impl DetectedLanguage {
    fn id(&self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::JavaScript => "javascript",
            Self::Python => "python",
            Self::Go => "go",
            Self::Java => "java",
            Self::CSharp => "csharp",
            Self::Ruby => "ruby",
            Self::Php => "php",
            Self::C => "c",
            Self::Cpp => "cpp",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "rust" => Self::Rust,
            "typescript" => Self::TypeScript,
            "javascript" => Self::JavaScript,
            "python" => Self::Python,
            "go" => Self::Go,
            "java" => Self::Java,
            "csharp" => Self::CSharp,
            "ruby" => Self::Ruby,
            "php" => Self::Php,
            "c" => Self::C,
            "cpp" => Self::Cpp,
            _ => return None,
        })
    }

    /// Return the skill name for this language.
    ///
    /// This is the name used to look up skills in the skill index
    /// (e.g., the directory name under ~/.claude/skills/).
    /// Decoupled from Display to avoid breakage if display names diverge.
    pub fn skill_name(&self) -> &'static str {
        registry::by_id(self.id())
            .and_then(|spec| spec.skill)
            .expect("every detected language has a skill")
    }

    /// Package-registry hosts suggested for the sandbox network allowlist.
    ///
    /// Empty for C and C++, which have no single canonical registry.
    pub fn registry_domains(&self) -> &'static [&'static str] {
        registry::by_id(self.id())
            .expect("every detected language has a registry row")
            .registry_domains
    }
}

/// Detect programming languages used in a project
///
/// Projects detected in this directory use the shared manifest evidence rules.
/// Kotlin, Scala, Swift, Elixir and Dart have no `DetectedLanguage` projection.
///
/// C has no manifest: nothing distinguishes a C build from a C++ build, so C
/// is detected only from file extensions (see [`detect_languages_from_files`]).
///
/// Returns empty Vec if no languages detected.
pub fn detect_project_languages(root: &Path) -> Vec<DetectedLanguage> {
    project_languages(&evidence::detect(root))
}

/// Sandbox network domains suggested for the project at `root`: GitHub plus each
/// detected ecosystem's registries. Empty when no supported project is detected.
///
/// A Kotlin manifest also contributes the registry hosts for Gradle Kotlin DSL builds.
pub fn suggested_network_domains(root: &Path) -> Vec<String> {
    let found = evidence::detect(root);
    let mut registries: Vec<_> = project_languages(&found)
        .iter()
        .map(DetectedLanguage::registry_domains)
        .collect();
    if found.contains(&evidence::LanguageEvidence::Kotlin) {
        registries.push(
            registry::by_id("kotlin")
                .expect("Kotlin has a registry row")
                .registry_domains,
        );
    }
    if registries.is_empty() {
        return Vec::new();
    }
    let mut domains = vec!["github.com".to_string(), "api.github.com".to_string()];
    for domain in registries.into_iter().flatten() {
        if !domains.iter().any(|known| known == domain) {
            domains.push((*domain).to_string());
        }
    }
    domains
}

fn project_languages(found: &BTreeSet<evidence::LanguageEvidence>) -> Vec<DetectedLanguage> {
    use evidence::LanguageEvidence as E;
    [
        (E::Rust, DetectedLanguage::Rust),
        (E::TypeScript, DetectedLanguage::TypeScript),
        (E::JavaScript, DetectedLanguage::JavaScript),
        (E::Python, DetectedLanguage::Python),
        (E::Go, DetectedLanguage::Go),
        (E::Java, DetectedLanguage::Java),
        (E::CSharp, DetectedLanguage::CSharp),
        (E::Ruby, DetectedLanguage::Ruby),
        (E::Php, DetectedLanguage::Php),
        (E::Cpp, DetectedLanguage::Cpp),
    ]
    .into_iter()
    .filter_map(|(evidence, language)| found.contains(&evidence).then_some(language))
    .collect()
}

/// Detect programming languages from a list of file paths or glob patterns.
///
/// Inspects each entry's file extension — handling globs like `src/**/*.rs`,
/// `frontend/**/*.tsx`, or bare `*.py` by matching on the trailing extension.
/// The extension mapping comes from `registry::by_extension`. Kotlin, Scala,
/// Swift, Elixir, and Dart have registry rows and yield no [`DetectedLanguage`].
/// Returns the distinct languages in first-seen order.
///
/// Unlike [`detect_project_languages`] (which inspects manifest files at a single
/// root), this looks at the specific files a stage will edit. That makes it work
/// for monorepos and subdirectory layouts: a stage editing `frontend/**/*.tsx`
/// resolves to TypeScript even when the repo root has a `Cargo.toml`.
pub fn detect_languages_from_files(files: &[String]) -> Vec<DetectedLanguage> {
    let mut languages = Vec::new();
    for file in files {
        if let Some(lang) = language_for_path(file) {
            if !languages.contains(&lang) {
                languages.push(lang);
            }
        }
    }
    languages
}

/// Map a single file path or glob to a language by its extension.
///
/// The mapping comes from `registry::by_extension`. Returns `None` for paths
/// without a recognized extension and for Kotlin, Scala, Swift, Elixir, and
/// Dart, whose registry rows have no [`DetectedLanguage`] variant.
fn language_for_path(path: &str) -> Option<DetectedLanguage> {
    DetectedLanguage::from_id(spec_for_path(path)?.id)
}

pub(crate) fn skill_for_path(path: &str) -> Option<&'static str> {
    spec_for_path(path)?.skill
}

fn spec_for_path(path: &str) -> Option<&'static registry::LanguageSpec> {
    // Isolate the filename component so a dot in a directory name
    // (e.g. `my.dir/Makefile`) is never mistaken for an extension.
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let extension = Path::new(file).extension()?.to_str()?;
    registry::by_extension(extension)
}

#[cfg(test)]
mod tests;
