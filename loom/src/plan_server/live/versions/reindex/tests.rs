use super::*;

fn commit(id: &str, path: &str, made_at: u64) -> (VersionId, VersionMeta) {
    let meta = VersionMeta {
        path: path.into(),
        kind: VersionKind::Edit {
            cause: EditCause::Pause,
        },
        author: Author::Repository,
        made_at,
    };
    (VersionId(id.into()), meta)
}

#[test]
fn test_last_per_path_breaks_a_made_at_tie_toward_the_newer_commit() {
    let newest_first = [
        commit("newer", "a.md", 7),
        commit("other", "b.md", 3),
        commit("older", "a.md", 7),
    ];
    assert_eq!(last_per_path(&newest_first), [true, true, false]);
}

#[test]
fn test_last_per_path_keeps_the_greatest_made_at_when_the_chain_goes_back() {
    let newest_first = [
        commit("third", "a.md", 5),
        commit("second", "a.md", 9),
        commit("first", "a.md", 6),
    ];
    assert_eq!(last_per_path(&newest_first), [false, true, false]);
}
