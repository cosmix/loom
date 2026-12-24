use super::{configured_effort, load_lane_efforts};
use crate::models::stage::units::Lane;
use crate::user_config::redirect_user_config;

#[test]
fn the_project_value_wins_and_an_invalid_one_falls_through() {
    let dir = tempfile::tempdir().unwrap();
    let user = dir.path().join("user.toml");
    std::fs::write(
        &user,
        "[lanes]\ncodex_astra_effort = \"medium\"\nopus_effort = \"high\"\n",
    )
    .unwrap();
    let _redirect = redirect_user_config(user);
    std::fs::write(
        dir.path().join("config.toml"),
        "[lanes]\ncodex_astra_effort = \"xhigh\"\nopus_effort = \"bogus\"\n",
    )
    .unwrap();
    let efforts = load_lane_efforts(dir.path());
    assert_eq!(efforts.lane(Lane::CodexAstra, false), "xhigh");
    assert_eq!(efforts.lane(Lane::Opus, false), "high");
    assert_eq!(efforts.lane(Lane::CodexTerra, true), "medium");
    assert_eq!(efforts.exception(), "high");
    assert_eq!(configured_effort(None, "lanes.sonnet_effort"), None);
}
