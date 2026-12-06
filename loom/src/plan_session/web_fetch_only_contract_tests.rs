//! Contract `only-mode-refuses-unlisted-hosts`: under the `only` fetch mode a listed host goes
//! through without a card, and any other host is refused without a card, whatever the session's
//! grant says.

use serde_json::json;

use super::model::{FetchRule, FetchView};
use super::web_fetch::{fetch_view, FetchMode, FetchPolicy, ONLY_LISTED};

fn only() -> FetchPolicy {
    FetchPolicy::validated(FetchMode::Only, &["docs.example.org".to_owned()]).unwrap()
}

fn fetch(url: &str) -> FetchView {
    fetch_view(&json!({"url": url, "prompt": "read it"}))
}

#[test]
fn only_mode_allows_listed_hosts_and_refuses_every_other_host() {
    let policy = only();
    for granted in [false, true] {
        let listed = policy.settle(&fetch("https://docs.example.org/x"), granted);
        let (rule, settled) = listed.expect("a listed host is answered without a card");
        assert_eq!(rule, FetchRule::Listed, "granted={granted}");
        assert_eq!(settled.matched.as_deref(), Some("docs.example.org"));

        let other = policy.settle(&fetch("https://other.example.com/"), granted);
        let (rule, settled) = other.expect("an unlisted host is refused without a card");
        // Allowing rules would let the fetch through; Never would answer "turned off".
        assert!(
            !matches!(
                rule,
                FetchRule::Listed | FetchRule::Always | FetchRule::Session | FetchRule::Never
            ),
            "granted={granted}: {rule:?}"
        );
        assert_eq!(settled.rule, Some(rule));
    }
    assert!(ONLY_LISTED.contains("limited to the listed domains"));
    let message = ONLY_LISTED.replace("{host}", "other.example.com");
    assert!(message.contains("other.example.com"), "{message}");

    let widened = policy.with_host("a.example").unwrap();
    assert_eq!(widened.mode, FetchMode::Only);
    assert!(widened.lists(Some("a.example")));
}
