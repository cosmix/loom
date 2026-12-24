//! Contract: a merge block only the operator can clear says so, and a block
//! that clears itself on the next attempt does not.

use crate::git::MergeBlock;

#[test]
fn operator_blocks_need_the_operator() {
    let overlap = MergeBlock::UncommittedOverlap {
        paths: vec!["README.md".to_string()],
    };
    let refused = MergeBlock::FastForwardRefused {
        detail: "fatal: cannot fast-forward".to_string(),
    };

    assert!(overlap.needs_operator(), "{overlap}");
    assert!(refused.needs_operator(), "{refused}");
    assert!(
        !MergeBlock::TargetMoved.needs_operator(),
        "a moved target is retried without the operator"
    );
}
