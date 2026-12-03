//! Default scaffold content for knowledge files.
//!
//! A tier-1 file gets the curated template it has always had; a tier-2 topic
//! gets a minimal `# Title` + `> blurb` header so [`super::index::scan_topics`]
//! can describe it in the generated index.

use super::index;
use super::types::{KnowledgeFile, KnowledgeTarget};

/// Default scaffold for a target that does not exist yet.
pub fn default_scaffold(target: &KnowledgeTarget) -> String {
    match target {
        KnowledgeTarget::Tier1(file_type) => default_content(*file_type),
        KnowledgeTarget::Topic { category, slug } => {
            let title = index::title_case(slug);
            format!("# {title}\n\n> {}\n", scaffold_blurb(category.dir_name()))
        }
    }
}

/// The generic placeholder sentence stamped into a freshly scaffolded topic
/// file. Shared with `crate::fs::knowledge::catalog`'s `GenericBlurb`
/// detector, which flags a topic that still has this exact sentence — the two
/// must never drift out of sync.
pub fn scaffold_blurb(category: &str) -> String {
    format!("Topic notes for the {category} knowledge area.")
}

const ARCHITECTURE_TEMPLATE: &str = r#"# Architecture

> High-level component relationships, data flow, and module dependencies.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.

(Add architecture diagrams and component relationships as you discover them)
"#;

const ENTRY_POINTS_TEMPLATE: &str = r#"# Entry Points

> Key files agents should read first to understand the codebase.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.

(Add entry points as you discover them)
"#;

const PATTERNS_TEMPLATE: &str = r#"# Architectural Patterns

> Discovered patterns in the codebase that help agents understand how things work.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.

(Add patterns as you discover them)
"#;

const CONVENTIONS_TEMPLATE: &str = r#"# Coding Conventions

> Discovered coding conventions in the codebase.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.

(Add conventions as you discover them)
"#;

const MISTAKES_TEMPLATE: &str = r#"# Mistakes & Lessons Learned

> Record mistakes made during development and how to avoid them.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.
>
> Format: Describe what went wrong, why, and how to avoid it next time.

(Add mistakes and lessons as you encounter them)
"#;

const STACK_TEMPLATE: &str = r#"# Stack & Dependencies

> Project technology stack, frameworks, and key dependencies.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.

(Add stack information as you discover it)
"#;

const CONCERNS_TEMPLATE: &str = r#"# Concerns & Technical Debt

> Technical debt, warnings, issues, and improvements needed.
> Agents edit this file through `loom knowledge update`, `replace-section` and `delete-section`.

(Add concerns as you discover them)
"#;

/// Get default content for a knowledge file type
pub fn default_content(file_type: KnowledgeFile) -> String {
    match file_type {
        KnowledgeFile::Architecture => ARCHITECTURE_TEMPLATE.to_string(),
        KnowledgeFile::EntryPoints => ENTRY_POINTS_TEMPLATE.to_string(),
        KnowledgeFile::Patterns => PATTERNS_TEMPLATE.to_string(),
        KnowledgeFile::Conventions => CONVENTIONS_TEMPLATE.to_string(),
        KnowledgeFile::Mistakes => MISTAKES_TEMPLATE.to_string(),
        KnowledgeFile::Stack => STACK_TEMPLATE.to_string(),
        KnowledgeFile::Concerns => CONCERNS_TEMPLATE.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier1_scaffold_matches_default_content() {
        let target = KnowledgeTarget::Tier1(KnowledgeFile::Patterns);
        assert_eq!(
            default_scaffold(&target),
            default_content(KnowledgeFile::Patterns)
        );
    }

    #[test]
    fn test_topic_scaffold_has_title_and_blurb() {
        let target = KnowledgeTarget::Topic {
            category: KnowledgeFile::Architecture,
            slug: "merge-flow".to_string(),
        };
        let scaffold = default_scaffold(&target);
        assert!(scaffold.starts_with("# Merge Flow\n"));
        assert!(scaffold.contains("> Topic notes for the architecture knowledge area."));
    }
}
