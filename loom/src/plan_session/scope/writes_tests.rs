use std::path::Path;

use super::{doc_owner, load, write, DocOwner, WriteGrant, READ_ONLY_DOCUMENT, ROLE_TOO_LOW};
use crate::fs::docs_root::DocsRoot;
use crate::plan_session::kind::SessionDir;

#[test]
fn doc_owner_classifies_features_standalone_plans_and_project_documents() {
    fn owner(path: &str) -> DocOwner<'_> {
        doc_owner(Path::new(path), &DocsRoot::default())
    }
    assert_eq!(
        owner("doc/product/alpha/index.md"),
        DocOwner::Feature("alpha")
    );
    assert_eq!(
        owner("doc/plans/alpha/PLAN-x.md"),
        DocOwner::Feature("alpha")
    );
    assert_eq!(owner("doc/plans/PLAN-x.md"), DocOwner::Standalone);
    assert_eq!(owner("doc/plans/briefs/x/brief.md"), DocOwner::Standalone);
    assert_eq!(owner("doc/architecture.md"), DocOwner::ProjectWide);
    assert_eq!(owner("doc/product/index.md"), DocOwner::ProjectWide);
}

#[test]
fn doc_owner_and_grant_follow_a_docs_root() {
    let docs = DocsRoot::parse("docs").unwrap();
    assert_eq!(
        doc_owner(Path::new("docs/product/alpha/index.md"), &docs),
        DocOwner::Feature("alpha")
    );
    assert_eq!(
        doc_owner(Path::new("docs/plans/PLAN-x.md"), &docs),
        DocOwner::Standalone
    );
    assert_eq!(
        doc_owner(Path::new("doc/plans/PLAN-x.md"), &docs),
        DocOwner::ProjectWide
    );
    let grant = WriteGrant {
        features: vec!["alpha".into()],
        standalone: false,
    };
    assert_eq!(
        grant.allows(Path::new("docs/product/alpha/section_01.md"), &docs),
        Ok(())
    );
    assert_eq!(
        grant.allows(Path::new("doc/product/alpha/section_01.md"), &docs),
        Err(READ_ONLY_DOCUMENT.into())
    );
}

#[test]
fn grant_allows_only_its_features_and_standalone_plans() {
    let grant = WriteGrant {
        features: vec!["alpha".into()],
        standalone: true,
    };
    let allows = |path: &str| grant.allows(Path::new(path), &DocsRoot::default());
    assert_eq!(allows("doc/product/alpha/section_01.md"), Ok(()));
    assert_eq!(allows("doc/plans/PLAN-x.md"), Ok(()));
    assert_eq!(
        allows("doc/product/beta/section_01.md"),
        Err(ROLE_TOO_LOW.into())
    );
    assert_eq!(
        allows("doc/architecture.md"),
        Err(READ_ONLY_DOCUMENT.into())
    );
    let none = WriteGrant::default();
    assert_eq!(
        none.allows(Path::new("doc/plans/PLAN-x.md"), &DocsRoot::default()),
        Err(ROLE_TOO_LOW.into())
    );
}

#[test]
fn load_reads_back_the_written_grant_and_none_without_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = SessionDir::new(tmp.path().canonicalize().unwrap());
    assert_eq!(load(&dir).unwrap(), None);
    let grant = WriteGrant {
        features: vec!["alpha".into()],
        standalone: false,
    };
    write(&dir, &grant).unwrap();
    assert_eq!(load(&dir).unwrap(), Some(grant));
}
