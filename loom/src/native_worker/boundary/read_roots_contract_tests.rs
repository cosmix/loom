#![cfg(target_os = "linux")]
//! Contract `read-roots-are-computed-once`: one Linux boundary launch
//! discovers its read roots once and hands the one list to every step that
//! needs it (the read-root binds, the Codex home and the stage cache).
//! Builds the bubblewrap command only; nothing is launched.
use std::path::PathBuf;

use tempfile::TempDir;

use super::linux::{self, Plan};
use super::tests::{canonical_tempdir, host, no_bwrap};
use super::{BoundarySpec, ProviderLaunch};
use crate::os_confine::roots::discoveries;
use crate::stage_cache::StageCache;

/// A HOME with a `.codex` home, a worktree with `.claude`, a native-looking
/// codex package and a stage cache below HOME.
fn spec_with_stage_cache() -> (Vec<TempDir>, PathBuf, BoundarySpec) {
    let (home_tmp, home) = canonical_tempdir();
    let (w_tmp, w) = canonical_tempdir();
    let (pkg_tmp, pkg) = canonical_tempdir();
    let codex = home.join(".codex");
    std::fs::create_dir_all(codex.join("sessions")).expect("a sessions directory");
    std::fs::write(codex.join("auth.json"), "{}\n").expect("an auth file");
    std::fs::write(codex.join("AGENTS.md"), "# agents\n").expect("an AGENTS.md");
    std::fs::create_dir(w.join(".claude")).expect("a .claude directory");
    std::fs::create_dir_all(pkg.join("bin")).expect("a package bin directory");
    std::fs::write(pkg.join("bin/codex"), b"\x7fELF").expect("a codex binary");
    std::fs::write(pkg.join("loom"), b"\x7fELF").expect("a loom binary");
    let cache = StageCache::resolve(&home.join("repo"), "s1", &home, Some(&home.join("cache")))
        .expect("a stage cache");
    let spec = BoundarySpec {
        worktree: w,
        launch: ProviderLaunch::codex(codex, pkg.join("bin/codex"), false),
        proxy_socket: pkg.join("proxy/proxy.sock"),
        loom_program: pkg.join("loom"),
        stage_cache: Some(cache),
        invocation: "inv-test".to_string(),
    };
    (vec![home_tmp, w_tmp, pkg_tmp], home, spec)
}

#[test]
fn a_linux_boundary_discovers_its_read_roots_once() {
    if no_bwrap("a_linux_boundary_discovers_its_read_roots_once") {
        return;
    }
    let (_dirs, home, spec) = spec_with_stage_cache();
    let host = host(&home);
    let before = discoveries();
    let plan = Plan::real(&spec, &host).expect("a real boundary plan");
    let built = linux::command(&plan, &host, 3);
    let after = discoveries();
    assert!(built.is_ok(), "the boundary command: {:?}", built.err());
    assert_eq!(
        after - before,
        1,
        "one launch must discover its read roots exactly once and pass the list to each step"
    );
}
