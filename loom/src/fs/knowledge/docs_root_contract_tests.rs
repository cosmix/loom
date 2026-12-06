//! Contract test: `KnowledgeDir::new` builds the tree under the resolved docs
//! root, never a hard-coded `doc/`.

use tempfile::TempDir;

use super::dir::KnowledgeDir;

#[test]
fn knowledge_dir_follows_docs_root() -> anyhow::Result<()> {
    let repo = TempDir::new()?;
    std::fs::create_dir_all(repo.path().join("docs"))?;
    std::fs::write(repo.path().join("docs/README.md"), "# Docs\n")?;

    KnowledgeDir::new(repo.path())?.initialize()?;

    assert!(
        repo.path().join("docs/loom/knowledge").is_dir(),
        "the knowledge tree must be built under the adopted docs/"
    );
    assert!(
        !repo.path().join("doc").exists(),
        "no doc/ directory may be created"
    );
    Ok(())
}
