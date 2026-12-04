use std::path::Path;

use super::{doc_owner, load, write, DocOwner, WriteGrant, READ_ONLY_DOCUMENT, ROLE_TOO_LOW};
use crate::plan_session::kind::SessionDir;

#[test]
fn doc_owner_classifies_features_standalone_plans_and_project_documents() {
    fn owner(path: &str) -> DocOwner<'_> {
        doc_owner(Path::new(path))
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
fn grant_allows_only_its_features_and_standalone_plans() {
    let grant = WriteGrant {
        features: vec!["alpha".into()],
        standalone: true,
    };
    let allows = |path: &str| grant.allows(Path::new(path));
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
        none.allows(Path::new("doc/plans/PLAN-x.md")),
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
