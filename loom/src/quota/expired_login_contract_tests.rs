//! Contract: an expired login is reported as `LoginExpired` and its token is
//! never sent; a login that has not expired is still tried.

use super::claude::{fetch_account, LoginExpired};
use super::credentials::Account;
use std::net::SocketAddr;
use std::time::Duration;

const NOW: i64 = 1_700_000_000;
const TOKEN: &str = "invented-token-for-this-test";

/// A client that can only reach a closed loopback port, so any attempt to send
/// a request ends in a transport error on every host.
fn unreachable_client() -> reqwest::blocking::Client {
    let closed = SocketAddr::from(([127, 0, 0, 1], 1));
    reqwest::blocking::Client::builder()
        .https_only(true)
        .no_proxy()
        .resolve("api.anthropic.com", closed)
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap()
}

fn fetch_error(expires_at: i64) -> anyhow::Error {
    let account = Account {
        token: TOKEN.to_string(),
        plan: None,
        expires_at: Some(expires_at),
    };
    fetch_account(&unreachable_client(), &account, NOW).expect_err("no usage endpoint is reachable")
}

#[test]
fn expired_token_is_not_sent() {
    let expired = fetch_error(NOW - 1);
    assert!(
        expired.downcast_ref::<LoginExpired>().is_some(),
        "an expired login must not reach the request: {expired:#}"
    );
    assert!(!format!("{expired:#} {expired:?}").contains(TOKEN));

    let current = fetch_error(NOW + 60);
    assert!(
        current.downcast_ref::<LoginExpired>().is_none(),
        "a login that has not expired must be tried"
    );
    assert!(!format!("{current:#} {current:?}").contains(TOKEN));
}
