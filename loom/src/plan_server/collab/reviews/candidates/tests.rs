use super::*;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::tests::support::{get_as, json_body, serve_hosted_with, skip, status};

#[test]
#[serial_test::serial]
fn test_review_picker_lists_up_to_fifty_people() {
    if skip("test_review_picker_lists_up_to_fifty_people") {
        return;
    }
    let server = serve_hosted_with("owner", &[]);
    let store = Records::of(&server.ctx).unwrap();
    for index in 0..55 {
        let name = format!("candidate {index:02}");
        let person = Person {
            id: PersonId(name.clone()),
            display_name: name,
            avatar: None,
            email: None,
            groups: Vec::new(),
        };
        people::upsert_person(&store, &person, chrono::Utc::now()).unwrap();
    }
    let response = get_as(
        &server,
        "owner",
        "/api/reviews/candidates?feature=alpha&q=candidate",
    );
    assert_eq!(status(&response), 200, "{response}");
    let body = json_body(&response);
    let candidates = body["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 50);
    assert_eq!(candidates[49]["person"]["display_name"], "candidate 49");
    server.stop().unwrap();
}
