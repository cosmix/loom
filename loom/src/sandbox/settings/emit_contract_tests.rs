//! Contract `rule-path-with-rule-syntax-is-refused`: a permission rule names
//! an absolute path only when the path holds no rule syntax, so a checkout
//! path cannot close the rule early or widen it.
use std::path::Path;

use crate::sandbox::settings::emit::abs_rule;

#[test]
fn rule_path_with_rule_syntax_is_refused() {
    assert_eq!(
        abs_rule("Edit", Path::new("/a/b"), "/**").expect("a plain absolute path"),
        "Edit(//a/b/**)"
    );
    for path in [
        "/w/a(b", "/w/a)b", "/w/a*b", "/w/a?b", "/w/a\\b", "/w/a!b", "/w/a[b", "/w/a]b", "/w/a{b",
        "/w/a}b",
    ] {
        let rule = abs_rule("Edit", Path::new(path), "/**");
        assert!(
            rule.is_err(),
            "a path holding rule syntax must be refused, got {rule:?} for {path:?}"
        );
    }
}
