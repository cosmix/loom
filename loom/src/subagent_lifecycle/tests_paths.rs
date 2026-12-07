//! Which symlinks a Claude evidence path may pass through.

use super::claude_files::{plain_absolute, reject_symlink_components, resolve_allowed_links};
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// An entry whose own file type `wanted` accepts, inside a root-owned link to a
/// directory directly under `/`: the shape of macOS's `/var`, `/tmp` and `/etc`
/// and of merged-usr Linux's `/bin` and `/lib`.
fn entry_under_system_link(wanted: fn(&fs::FileType) -> bool) -> Option<PathBuf> {
    ["/var", "/tmp", "/etc", "/bin", "/sbin", "/lib"]
        .into_iter()
        .map(Path::new)
        .filter(|path| {
            fs::symlink_metadata(path)
                .is_ok_and(|meta| meta.file_type().is_symlink() && meta.uid() == 0)
                && path.is_dir()
        })
        .find_map(|link| entry_where(link, wanted))
}

fn entry_where(dir: &Path, wanted: fn(&fs::FileType) -> bool) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| fs::symlink_metadata(path).is_ok_and(|meta| wanted(&meta.file_type())))
}

/// The project's loud `SKIP` line (`sandbox_probe::skip_unless`), without its
/// strict-mode panic: a host lacking a root-owned link under `/` is a layout,
/// not a sandbox, so `LOOM_TEST_REQUIRE_SANDBOX_FREE` has no say here.
fn skip(test_name: &str, why: &str) {
    eprintln!("SKIP {test_name}: {why}");
}

/// A policy that trusts exactly the links named `trusted`, standing in for
/// root ownership, which a test running as a user cannot create.
fn trusting_names(
    trusted: &'static [&'static str],
) -> impl Fn(&Path, &fs::Metadata) -> std::io::Result<bool> {
    move |link, _| {
        Ok(link
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| trusted.contains(&name)))
    }
}

/// A canonical temp holder with `real/x/t.jsonl` and `elsewhere/x/t.jsonl`.
fn link_fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let holder = fs::canonicalize(dir.path()).unwrap();
    for tree in ["real", "elsewhere"] {
        fs::create_dir_all(holder.join(tree).join("x")).unwrap();
        fs::write(holder.join(tree).join("x/t.jsonl"), "{}\n").unwrap();
    }
    (dir, holder)
}

#[test]
fn a_trusted_link_whose_target_is_an_untrusted_link_is_refused() {
    let (_dir, holder) = link_fixture();
    // `sys` stands for root's `/opt/dev -> /Users/alice/dev`; `user` for the
    // user's directory that the user replaced with a link elsewhere.
    symlink(holder.join("elsewhere"), holder.join("user")).unwrap();
    symlink(holder.join("user"), holder.join("sys")).unwrap();

    let error = resolve_allowed_links(&holder.join("sys/x/t.jsonl"), &trusting_names(&["sys"]))
        .unwrap_err();

    let message = error.to_string();
    assert!(message.contains("symlinked path"), "{message}");
    assert!(message.ends_with("/user"), "{message}");
}

#[test]
fn a_relative_trusted_chain_resolves_hop_by_hop() {
    let (_dir, holder) = link_fixture();
    fs::create_dir(holder.join("sub")).unwrap();
    symlink("../real", holder.join("sub/inner")).unwrap();
    symlink("sub/inner", holder.join("sys")).unwrap();

    let resolved = resolve_allowed_links(
        &holder.join("sys/x/t.jsonl"),
        &trusting_names(&["sys", "inner"]),
    )
    .unwrap();

    assert_eq!(resolved, holder.join("real/x/t.jsonl"));
}

#[test]
fn a_trusted_link_cycle_is_refused() {
    let (_dir, holder) = link_fixture();
    symlink("b", holder.join("a")).unwrap();
    symlink("a", holder.join("b")).unwrap();

    let error = resolve_allowed_links(&holder.join("a/x/t.jsonl"), &trusting_names(&["a", "b"]))
        .unwrap_err();

    assert!(error.to_string().contains("too many symlinks"), "{error}");
}

#[test]
fn a_file_under_a_system_link_resolves_to_its_canonical_path() {
    let Some(file) = entry_under_system_link(fs::FileType::is_file) else {
        skip(
            "a_file_under_a_system_link_resolves_to_its_canonical_path",
            "no regular file under a root-owned link under /",
        );
        return;
    };

    let resolved = plain_absolute(&file).unwrap();

    assert_eq!(resolved, fs::canonicalize(&file).unwrap());
    assert_ne!(resolved, file, "the link component is resolved");
}

#[test]
fn a_link_as_the_final_component_is_refused_even_under_a_system_link() {
    let Some(leaf) = entry_under_system_link(fs::FileType::is_symlink) else {
        skip(
            "a_link_as_the_final_component_is_refused_even_under_a_system_link",
            "no symlink under a root-owned link under /",
        );
        return;
    };

    let error = reject_symlink_components(&leaf).unwrap_err();

    assert!(error.to_string().contains("symlinked path"), "{error}");
}

#[test]
fn a_link_the_user_could_retarget_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let holder = fs::canonicalize(dir.path()).unwrap();
    let real = holder.join("real");
    fs::create_dir(&real).unwrap();
    fs::write(real.join("t.jsonl"), "{}\n").unwrap();
    std::os::unix::fs::symlink(&real, holder.join("link")).unwrap();
    let through_link = holder.join("link").join("t.jsonl");

    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        let error = plain_absolute(&through_link).unwrap_err();
        assert!(error.to_string().contains("symlinked path"), "{error}");
    }
    // A holder others may write is refused whoever owns the link.
    fs::set_permissions(&holder, fs::Permissions::from_mode(0o775)).unwrap();
    let error = plain_absolute(&through_link).unwrap_err();
    assert!(error.to_string().contains("symlinked path"), "{error}");
}
