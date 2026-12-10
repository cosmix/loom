//! Contract: a solo launch opens the solo chat store; a hosted launch does not.

use std::{net::SocketAddr, sync::Arc};

use super::{prepare_context, Mode};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::records::Records;
use crate::plan_server::tests::support::project;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};

#[test]
fn a_solo_launch_opens_the_solo_store() {
    let project_dir = project();
    let home = tempfile::tempdir().unwrap();
    let root = project_dir.path().to_path_buf();
    let runtime = runtime_paths_under(home.path(), &root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let solo_dir = runtime.dir.clone();
    let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (ctx, _token) = prepare_context(Mode::Solo, root, runtime, local).unwrap();
    assert!(
        ctx.chat_records().is_some(),
        "a solo launch opens its store"
    );
    assert!(
        Records::of(&ctx).is_none(),
        "a solo planner has no hosted store"
    );
    assert!(
        solo_dir.join("solo/records.sqlite").is_file(),
        "the solo store is <runtime>/solo/records.sqlite"
    );

    let hosted_project = project();
    let hosted_home = tempfile::tempdir().unwrap();
    let root = hosted_project.path().to_path_buf();
    let runtime = runtime_paths_under(hosted_home.path(), &root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let hosted_dir = runtime.dir.clone();
    let config = Arc::new(HostedConfig::for_tests(root.clone()));
    let local = config.listen;
    let (ctx, _token) = prepare_context(Mode::Hosted(config), root, runtime, local).unwrap();
    assert!(ctx.chat_records().is_some(), "a hosted planner keeps chats");
    assert!(
        std::fs::symlink_metadata(hosted_dir.join("solo")).is_err(),
        "a hosted launch creates no solo store"
    );
}
