use super::{capture_commit, CommitAuthor, MissingCommitter};
use crate::plan_server::hosted::identity::{Person, PersonId};

#[test]
fn test_commit_author_refuses_invalid_profile_fields() {
    let mut person = Person {
        id: PersonId("ada".into()),
        display_name: "Ada".into(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    };
    for name in ["Ada\nLovelace", "Ada\rLovelace", "<Ada>", "Ada\0Lovelace"] {
        person.display_name = name.into();
        assert!(CommitAuthor::of(&person, "loom.invalid").as_arg().is_err());
    }
    person.display_name = "Ada".into();
    person.email = Some("ada@invalid>\n".into());
    assert!(CommitAuthor::of(&person, "loom.invalid").as_arg().is_err());
}

#[test]
fn test_commit_reply_when_committer_identity_is_missing() {
    let reply = capture_commit(|_| Err(MissingCommitter.into()));
    assert!(!reply.ok);
    assert_eq!(reply.commit, None);
    assert_eq!(
        reply.output,
        "not committed: the planner's git has no committer identity"
    );
}
