use super::{Host, Refusal};

#[test]
fn a_guard_setting_handed_to_an_http_client_is_refused() {
    let host = Host::new();
    for command in [
        "curl -d '{\"name\":\"guard.sensitive_files_extra\"}' http://localhost:7000/api/config",
        "curl -d @- localhost:7000/api/config <<'EOF'\n{\"name\":\"guard.sensitive_files_allow\"}\nEOF",
        "http POST localhost:7000/api/config name=guard.sensitive_files_allow",
        "bash -c \"curl -d guard.sensitive_files_extra localhost:7000/api/config\"",
        "eval 'wget --post-data=guard.sensitive_files_extra localhost:7000/api/config'",
    ] {
        assert_eq!(host.bash(command), Some(Refusal::Dashboard), "{command}");
    }
}

#[test]
fn reads_searches_and_a_projects_own_api_are_allowed() {
    Host::new().allows(&[
        "curl http://localhost:7000/api/config",
        "curl -s localhost:7000/api/config | jq '.entries[] | select(.name == \"guard.sensitive_files_extra\")'",
        "curl -X POST -d '{\"name\":\"theme\"}' http://localhost:3000/api/config",
        "curl 'https://example.com/search?q=sensitive_files_extra'",
        "rg sensitive_files_extra src && curl https://example.com",
        "git commit -m 'send sensitive_files_extra with curl'",
        "cargo test sensitive_files_extra",
    ]);
}
