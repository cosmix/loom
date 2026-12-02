//! Contracts `overlap-follows-a-symlinked-root` and
//! `seatbelt-quote-refuses-control-characters`: the shared confinement
//! pieces both launchers use.
use std::path::Path;

use tempfile::TempDir;

use crate::os_confine::roots::overlaps;
use crate::os_confine::seatbelt::quote;

#[test]
fn overlap_follows_a_symlinked_root() {
    let tmp = TempDir::new().expect("a temporary directory");
    let real = tmp.path().join("real");
    let alias = tmp.path().join("alias");
    let sibling = tmp.path().join("sibling");
    std::fs::create_dir_all(real.join("sub")).expect("real/sub");
    std::fs::create_dir(&sibling).expect("a sibling directory");
    std::os::unix::fs::symlink(&real, &alias).expect("alias -> real");

    assert!(
        overlaps(&real.join("sub"), &alias),
        "real/sub lies inside the root its symlink alias names"
    );
    assert!(
        overlaps(&alias.join("sub/file-not-yet-created"), &real),
        "a path not yet created below the alias lies inside the real root"
    );
    assert!(
        !overlaps(&real, &sibling),
        "a sibling directory does not overlap the root"
    );
}

#[test]
fn seatbelt_quote_refuses_control_characters() {
    assert_eq!(
        quote(Path::new("/tmp/plain")).expect("a plain path"),
        "\"/tmp/plain\""
    );
    assert_eq!(
        quote(Path::new("/tmp/a b\"c\\d")).expect("a path with a space, a quote and a backslash"),
        "\"/tmp/a b\\\"c\\\\d\""
    );
    let newline = quote(Path::new("/tmp/a\nb"));
    assert!(
        newline.is_err(),
        "a newline must not reach the profile: {newline:?}"
    );
    let control = quote(Path::new("/tmp/a\u{1}b"));
    assert!(
        control.is_err(),
        "a control character must not reach the profile: {control:?}"
    );
}
