//! Follow moves as the presence service sends them, through the server's own registry, access
//! check and hub: a follower that took another follow before the move went out is not pulled
//! along, and one that may not see where the person went has its follow ended instead.

use std::sync::{mpsc, Arc};

use serde_json::json;

use super::deliver::send_follow_moves;
use super::tests::{page, person};
use super::PresenceRegistry;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId, PublicId};
use crate::plan_server::tests::support::{get_as, post_as, project, serve_hosted, skip, status};
use crate::plan_server::wire::live_presence::LivePresenceMessage;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::RunningServer;

const BO: ConnId = ConnId(2);
const CY: ConnId = ConnId(3);

/// A hosted server over features alpha and beta whose superowner is `owner`.
fn serve_alpha_and_beta() -> RunningServer {
    let project = project();
    for feature in ["alpha", "beta"] {
        let dir = project.path().join("doc/product").join(feature);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.md"), format!("# {feature}\n")).unwrap();
    }
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.runtime_dir = Some(project.path().join("runtime"));
    config.superowners = vec!["owner".to_owned()];
    let server = serve_hosted(config);
    server.ctx.services().keep(Arc::new(project));
    server
}

/// Sign `who` in, granting them editor on `feature` first when one is named.
fn sign_in(server: &RunningServer, who: &str, feature: Option<&str>) {
    if let Some(feature) = feature {
        let body = json!({ "feature": feature, "who": who, "role": FeatureRole::Editor });
        let path = "/api/roles/set";
        let response = post_as(server, "owner", path, "application/json", &body.to_string());
        assert_eq!(status(&response), 200, "grant {who}: {response}");
    }
    let signed_in = get_as(server, who, "/api/server");
    assert_eq!(status(&signed_in), 200, "sign in as {who}: {signed_in}");
}

/// The presence messages the tab `conn` of `name` receives from the server's hub.
fn tab(server: &RunningServer, conn: ConnId, name: &str) -> mpsc::Receiver<Arc<String>> {
    server.ctx.hub().register(&ConnCtx {
        id: conn,
        person: Some(Arc::new(Person {
            id: person(name),
            display_name: name.to_owned(),
            email: None,
            avatar: None,
            groups: Vec::new(),
        })),
        sign_out_url: None,
        browser: BrowserId::mint().unwrap(),
        public_id: PublicId::mint(),
    })
}

fn presence_of(inbox: &mpsc::Receiver<Arc<String>>) -> Vec<LivePresenceMessage> {
    inbox
        .try_iter()
        .filter_map(|text| match serde_json::from_str(&text).ok()? {
            PlanMessage::LivePresence(message) => Some(message),
            _ => None,
        })
        .collect()
}

fn registry_of(server: &RunningServer) -> Arc<PresenceRegistry> {
    let live = server.ctx.services().live().unwrap();
    Arc::clone(live.presence.get().unwrap())
}

/// Bo and Cy in alpha, each tab in `followers` following Bo there.
fn bo_followed_by(registry: &PresenceRegistry, followers: &[(ConnId, &str)]) {
    registry.join(BO, &person("bo"), "alpha", page());
    registry.join(CY, &person("cy"), "alpha", page());
    for (conn, name) in followers {
        registry.join(*conn, &person(name), "alpha", page());
        registry.follow(*conn, &person("bo"));
    }
    registry.take_follow_notices();
}

#[test]
fn test_a_follower_that_followed_someone_else_before_delivery_is_not_moved() {
    if skip("test_a_follower_that_followed_someone_else_before_delivery_is_not_moved") {
        return;
    }
    let server = serve_alpha_and_beta();
    sign_in(&server, "owner", None);
    let (stays, switches) = (ConnId(1), ConnId(4));
    let (stays_inbox, switches_inbox) = (
        tab(&server, stays, "owner"),
        tab(&server, switches, "owner"),
    );
    let registry = registry_of(&server);
    bo_followed_by(&registry, &[(stays, "owner"), (switches, "owner")]);

    let moved = registry.here(BO, &person("bo"), "beta", page(), false, true);
    assert_eq!(moved.follows.len(), 2);
    // Between the move and its delivery, one tab follows Cy instead.
    registry.follow(switches, &person("cy"));
    send_follow_moves(&server.ctx, moved.follows);

    let moved_to_beta = LivePresenceMessage::FollowMoved {
        feature: "alpha".into(),
        target: "bo".into(),
        to_feature: "beta".into(),
    };
    assert_eq!(presence_of(&stays_inbox), [moved_to_beta]);
    let switched = presence_of(&switches_inbox);
    assert!(
        !switched
            .iter()
            .any(|m| matches!(m, LivePresenceMessage::FollowMoved { .. })),
        "the tab now following Cy was pulled after Bo: {switched:?}"
    );
    let _ = server.stop();
}

#[test]
fn test_a_follower_that_cannot_see_the_destination_has_its_follow_ended() {
    if skip("test_a_follower_that_cannot_see_the_destination_has_its_follow_ended") {
        return;
    }
    let server = serve_alpha_and_beta();
    sign_in(&server, "ada", Some("alpha"));
    let ada = ConnId(1);
    let inbox = tab(&server, ada, "ada");
    let registry = registry_of(&server);
    bo_followed_by(&registry, &[(ada, "ada")]);

    // Gamma is no feature of the project, so ada may not see it.
    let moved = registry.here(BO, &person("bo"), "gamma", page(), false, true);
    send_follow_moves(&server.ctx, moved.follows);

    let ended = LivePresenceMessage::Follow {
        feature: "alpha".into(),
        target: None,
    };
    assert_eq!(presence_of(&inbox), [ended]);
    let _ = server.stop();
}
