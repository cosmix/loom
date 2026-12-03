//! Contract: a missing or unclosed frontmatter block is a typed error, not a message to match.

use crate::parser::frontmatter::{split_frontmatter_raw, FrontmatterError};

fn typed_error(content: &str) -> FrontmatterError {
    let error = split_frontmatter_raw(content).expect_err("frontmatter must be refused");
    let root: &FrontmatterError = error
        .root_cause()
        .downcast_ref()
        .unwrap_or_else(|| panic!("root cause is not a FrontmatterError: {error:#}"));
    match root {
        FrontmatterError::NoOpening => FrontmatterError::NoOpening,
        FrontmatterError::Unclosed => FrontmatterError::Unclosed,
    }
}

#[test]
fn unclosed_frontmatter_is_a_typed_error() {
    assert!(matches!(
        typed_error("---\nname: x\nbody without a closer\n"),
        FrontmatterError::Unclosed
    ));
    assert!(matches!(typed_error("---"), FrontmatterError::Unclosed));
    assert!(matches!(
        typed_error("name: x\n---\nbody\n"),
        FrontmatterError::NoOpening
    ));
}
