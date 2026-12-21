use super::failure_guidance;

#[test]
fn failure_guidance_names_every_route() {
    let text = failure_guidance("s1");
    for route in [
        "loom stage dispute-criteria s1 --criterion-index",
        "--field wiring --criterion-index",
        "--field wiring-tests --criterion-index",
        "--field artifacts --criterion-index",
        "([artifact n])",
        "--field reachable --criterion-index",
        "([reachable n])",
        "--criterion-index <n> flag",
        "never blocked",
        "loom stage verdict s1 --wait 540",
        "reports a refused filing with the command to rerun",
    ] {
        assert!(text.contains(route), "missing `{route}` in:\n{text}");
    }
}
