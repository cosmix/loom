use super::*;

fn finding(where_: &str, text: &str) -> Finding {
    Finding {
        where_: Some(where_.into()),
        title: crate::planning::findings::title(text),
        text: text.into(),
        ..Finding::default()
    }
}

#[test]
fn rewordings_of_one_review_item_are_the_same_finding() {
    let a = finding(
        "src/client.ts:114",
        "The export action returns an empty wire target while the document names a download path.",
    );
    let b = finding(
        "src/client.ts:103",
        "The export action still has an empty wire target although the document names a download path.",
    );
    assert!(same_finding(&a, &b));
}

#[test]
fn dedupe_requires_the_same_path_and_nearby_lines() {
    let claim = "The reason renders twice on every open card; draw it once.";
    let a = finding("web/src/a.ts:12", claim);
    for place in ["web/src/b.ts:12", "web/src/a.ts:43"] {
        assert!(!same_finding(&a, &finding(place, claim)), "{place}");
    }
    for place in ["web/src/a.ts:42", "web/src/a.ts", "web/src/a.ts:12-16"] {
        assert!(same_finding(&a, &finding(place, claim)), "{place}");
    }
}

#[test]
fn different_claims_about_one_file_stay_apart() {
    let a = finding(
        "src/a.rs:10",
        "Missing test for the retry path in the scheduler",
    );
    let b = finding(
        "src/a.rs:12",
        "Missing test for the timeout path in the scheduler",
    );
    assert!(!same_finding(&a, &b));
}

#[test]
fn fallback_locations_must_match() {
    let text = "The settle route reads the plan file twice and builds the line from the older read";
    let a = finding("demo › server", text);
    assert!(!same_finding(&a, &finding("demo › web", text)));
    assert!(same_finding(&a, &finding("demo › server", text)));
    assert!(!same_finding(
        &Finding {
            where_: None,
            ..a.clone()
        },
        &a
    ));
}
