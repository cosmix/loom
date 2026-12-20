//! `loom agy login`: runs `agy login --no-browser` against loom's own login
//! home, apart from the operator's agy login and keyring. This is the only
//! agy process loom starts outside its boundary, and only an operator at a
//! terminal starts it.
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

use crate::agy::home::{login_home, signed_in};
use crate::agy::launch::AGY_ENV;
use crate::native_worker::boundary::private_fs::{owned_dir, walk_or_create};

pub(super) fn run() -> Result<()> {
    refuse_in_session(
        std::env::var("LOOM_STAGE_ID").ok().as_deref(),
        std::env::var("LOOM_SESSION_ID").ok().as_deref(),
    )?;
    let program = crate::agy::find_agy_path()?;
    let login_home = prepare_login_home()?;
    let mut command = Command::new(&program);
    command
        .args(["login", "--no-browser"])
        .env("HOME", &login_home)
        .envs(AGY_ENV)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    let status = crate::process::spawn_retrying_text_busy(&mut command)
        .with_context(|| format!("start {}", program.display()))?
        .wait()
        .context("wait for agy login")?;
    if !signed_in(&login_home) {
        bail!(
            "agy login ({status}) left no token in the loom login home {}",
            login_home.display()
        );
    }
    println!("agy is signed in for loom: {}", login_home.display());
    Ok(())
}

/// Refuses when the session identity variables name a loom session: a
/// model-driven session must never sign agy in.
pub(super) fn refuse_in_session(stage_id: Option<&str>, session_id: Option<&str>) -> Result<()> {
    let named = |value: Option<&str>| value.is_some_and(|value| !value.trim().is_empty());
    if named(stage_id) || named(session_id) {
        bail!(
            "loom agy login is an operator command and cannot run inside a loom session \
             (LOOM_STAGE_ID or LOOM_SESSION_ID is set)"
        );
    }
    Ok(())
}

/// Creates `<loom user dir>/agy/home` (each new directory 0700; a missing
/// loom user directory is created under its existing parent, an existing
/// one is left as it is) and returns its path.
fn prepare_login_home() -> Result<PathBuf> {
    let login_home = login_home()?;
    let agy_root = login_home
        .parent()
        .context("the agy login home has no parent")?;
    let user = agy_root.parent().context("the agy root has no parent")?;
    let user = walk_or_create(user)?;
    let agy = owned_dir(user.as_fd(), "agy", false)?;
    owned_dir(agy.as_fd(), "home", false)?;
    Ok(login_home)
}
