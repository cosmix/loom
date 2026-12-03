use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use clap::{error::ErrorKind, Parser};

use super::config::{HostedConfig, IdentityMode, IpNet, ProviderKind};
use crate::cli::PlanServeArgs;
use crate::plan_session::web_fetch::FetchPolicy;

#[derive(Debug, Parser)]
struct Serve {
    #[command(flatten)]
    args: PlanServeArgs,
}

#[test]
fn test_parse_hosted_flags_with_explicit_host() {
    let args = Serve::try_parse_from([
        "loom-plan",
        "--hosted",
        "--host",
        "::1",
        "--port",
        "0",
        "--no-open",
        "--public-url",
        "https://planner.example.com",
        "--provider",
        "entra-app-proxy",
        "--trusted-proxy",
        "10.0.0.0/8",
        "--trusted-proxy",
        "192.168.1.1",
        "--sign-out-url",
        "https://login.example.com/out",
    ])
    .expect("hosted flags")
    .args;

    assert!(args.hosted);
    assert!(args.no_open);
    assert_eq!(args.host, Some("::1".parse().expect("IPv6 loopback")));
    assert_eq!(args.port, Some(0));
    assert_eq!(
        args.public_url.as_deref(),
        Some("https://planner.example.com")
    );
    assert_eq!(args.provider.as_deref(), Some("entra-app-proxy"));
    assert_eq!(args.trusted_proxy, ["10.0.0.0/8", "192.168.1.1"]);
    assert_eq!(
        args.sign_out_url.as_deref(),
        Some("https://login.example.com/out")
    );
}

#[test]
fn test_parse_host_when_omitted_or_localhost() {
    for flags in [&["loom-plan"][..], &["loom-plan", "--hosted"][..]] {
        let args = Serve::try_parse_from(flags).expect("no bind flags").args;
        assert_eq!(args.host, None);
        assert_eq!(args.port, None);
    }

    let args = Serve::try_parse_from(["loom-plan", "--host", "localhost"])
        .expect("localhost alias")
        .args;
    assert_eq!(args.host, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
}

#[test]
fn test_reject_hosted_flags_in_solo_mode() {
    for (flag, value) in [
        ("--public-url", "https://planner.example.com"),
        ("--provider", "pomerium"),
        ("--trusted-proxy", "127.0.0.1"),
        ("--sign-out-url", "https://login.example.com/out"),
    ] {
        let error = Serve::try_parse_from(["loom-plan", flag, value]).expect_err(flag);
        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument, "{flag}");
        assert!(error.to_string().contains("--hosted"), "{error}");
    }
}

#[test]
fn test_reject_provider_outside_supported_kinds() {
    let error = Serve::try_parse_from(["loom-plan", "--hosted", "--provider", "unknown"])
        .expect_err("unknown provider");
    assert_eq!(error.kind(), ErrorKind::InvalidValue);
}

#[test]
fn test_match_bare_addresses_as_single_hosts() {
    for (bare, explicit, other) in [
        ("192.168.1.1", "192.168.1.1/32", "192.168.1.2"),
        ("2001:db8::1", "2001:db8::1/128", "2001:db8::2"),
    ] {
        let range = bare.parse::<IpNet>().expect("bare address");
        assert_eq!(range, explicit.parse::<IpNet>().expect("explicit prefix"));
        assert!(range.contains(bare.parse().expect("same host")));
        assert!(!range.contains(other.parse().expect("adjacent host")));
    }
}

#[test]
fn test_match_networks_at_prefix_boundary() {
    for (range, peer, matches) in [
        ("10.0.0.0/8", "10.255.255.255", true),
        ("10.0.0.0/8", "11.0.0.0", false),
        ("10.0.0.0/8", "::ffff:10.1.2.3", true),
        ("10.0.0.0/8", "::ffff:11.0.0.0", false),
        ("10.0.0.0/8", "2001:db8::1", false),
        ("2001:db8::/32", "2001:db8:ffff::1", true),
        ("2001:db8::/32", "2001:db9::1", false),
        ("0.0.0.0/0", "203.0.113.1", true),
        ("0.0.0.0/0", "::1", false),
        ("::/0", "2001:db8::1", true),
        ("::/0", "203.0.113.1", false),
        ("::/0", "::ffff:203.0.113.1", false),
    ] {
        let network = range.parse::<IpNet>().expect("network");
        let address = peer.parse().expect("peer address");
        assert_eq!(network.contains(address), matches, "{range} and {peer}");
    }
}

#[test]
fn test_reject_malformed_networks() {
    for range in [
        "localhost",
        "127.0.0.1:8080",
        "10.0.0.0/",
        "10.0.0.0/+8",
        "10.0.0.0/33",
        "10.0.0.0/8/16",
        "2001:db8::/129",
    ] {
        assert!(range.parse::<IpNet>().is_err(), "{range}");
    }
}

#[test]
fn test_make_hosted_config_with_test_defaults() {
    let repository = PathBuf::from("test-repository");
    let config = HostedConfig::for_tests(repository.clone());

    assert_eq!(config.repository, repository);
    assert_eq!(config.listen, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
    assert!(config.port_fixed);
    assert_eq!(config.public_url, None);
    assert_eq!(config.runtime_dir, None);
    assert_eq!(config.sign_out_url, None);
    assert!(config.superowners.is_empty());
    assert_eq!(config.version_pause, Duration::from_secs(45));
    assert_eq!(
        config.inbox_read_period,
        Duration::from_secs(30 * 24 * 60 * 60)
    );
    assert_eq!(config.claude_turns, 4);
    assert_eq!(config.web_fetch, FetchPolicy::default());
    assert!(config.summaries_auto);
    assert_eq!(
        config.trusted_proxies,
        ["127.0.0.1/32".parse().expect("loopback")]
    );

    let provider = config.provider.expect("headers provider");
    assert_eq!(provider.kind, ProviderKind::Oauth2Proxy);
    assert_eq!(provider.mode, IdentityMode::Headers);
    assert_eq!(provider.id_field, "X-Forwarded-User");
    assert_eq!(
        provider.name_field.as_deref(),
        Some("X-Forwarded-Preferred-Username")
    );
    assert_eq!(provider.email_field.as_deref(), Some("X-Forwarded-Email"));
    assert_eq!(provider.groups_field.as_deref(), Some("X-Forwarded-Groups"));
    assert_eq!(provider.avatar_field, None);
    assert!(provider.assertion_header.is_empty());
    assert_eq!(provider.key_source, None);
}

#[test]
fn test_identify_by_email_except_with_entra() {
    let mut config = HostedConfig::for_tests(PathBuf::from("test-repository"));
    assert!(config.email_identifies());

    config.provider.as_mut().expect("provider").kind = ProviderKind::EntraAppProxy;
    assert!(!config.email_identifies());

    config.provider = None;
    assert!(config.email_identifies());
}
