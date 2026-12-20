//! `loom agy login` and `loom agy status`: sign agy in for loom, and show the
//! binary, the login and the lane verdict.
mod login;
mod status;

/// `loom agy login`: sign loom's own agy login home in (operator only).
pub fn run_agy_login() -> anyhow::Result<()> {
    login::run()
}

/// `loom agy status [--live]`.
pub fn run_agy_status(live: bool) -> anyhow::Result<()> {
    status::run(live)
}

#[cfg(test)]
mod tests;
