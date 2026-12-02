use std::fs;
use std::path::Path;

use crate::hooks::guard::stage_file::{find, frontmatter_field, StageFile};

fn stages(dir: &Path) -> std::path::PathBuf {
    let stages = dir.join("stages");
    fs::create_dir_all(&stages).expect("stages dir");
    stages
}

#[test]
fn exact_and_prefixed_names_are_found() {
    let dir = tempfile::tempdir().expect("temp dir");
    let stages = stages(dir.path());
    fs::write(stages.join("alpha.md"), "x").expect("write");
    fs::write(stages.join("03-beta.md"), "x").expect("write");
    fs::write(stages.join("x3-gamma.md"), "x").expect("write");
    assert_eq!(
        find(dir.path(), "alpha"),
        StageFile::Found(stages.join("alpha.md"))
    );
    assert_eq!(
        find(dir.path(), "beta"),
        StageFile::Found(stages.join("03-beta.md"))
    );
    assert_eq!(find(dir.path(), "gamma"), StageFile::Missing);
    assert_eq!(find(dir.path(), "delta"), StageFile::Missing);
}

#[test]
fn ambiguity_symlinks_and_bad_ids_are_unsafe() {
    let dir = tempfile::tempdir().expect("temp dir");
    let stages = stages(dir.path());
    fs::write(stages.join("1-two.md"), "x").expect("write");
    fs::write(stages.join("2-two.md"), "x").expect("write");
    fs::write(stages.join("real.md"), "x").expect("write");
    std::os::unix::fs::symlink(stages.join("real.md"), stages.join("4-link.md")).expect("symlink");
    assert_eq!(find(dir.path(), "two"), StageFile::Unsafe);
    assert_eq!(find(dir.path(), "link"), StageFile::Unsafe);
    assert_eq!(find(dir.path(), "../x"), StageFile::Unsafe);
    assert_eq!(find(dir.path(), "*"), StageFile::Unsafe);
    assert_eq!(find(dir.path(), ""), StageFile::Unsafe);
}

#[test]
fn a_missing_or_symlinked_stages_dir_is_missing() {
    let dir = tempfile::tempdir().expect("temp dir");
    assert_eq!(find(dir.path(), "a"), StageFile::Missing);
    let other = tempfile::tempdir().expect("temp dir");
    fs::write(stages(other.path()).join("a.md"), "x").expect("write");
    std::os::unix::fs::symlink(other.path().join("stages"), dir.path().join("stages"))
        .expect("symlink");
    assert_eq!(find(dir.path(), "a"), StageFile::Missing);
}

#[test]
fn frontmatter_field_reads_exactly_one_value() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("s.md");
    fs::write(
        &file,
        "---\nid: s\nstatus:  executing \n---\nstatus: body\n",
    )
    .expect("write");
    assert_eq!(
        frontmatter_field(&file, "status").as_deref(),
        Some("executing")
    );
    assert_eq!(frontmatter_field(&file, "missing"), None);
    assert_eq!(frontmatter_field(&file, "Bad"), None);
}

#[test]
fn duplicated_unclosed_or_headless_frontmatter_reads_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let cases = [
        ("dup.md", "---\nstatus: a\nstatus: b\n---\n"),
        ("open.md", "---\nstatus: a\n"),
        ("headless.md", "status: a\n---\n"),
    ];
    for (name, text) in cases {
        let file = dir.path().join(name);
        fs::write(&file, text).expect("write");
        assert_eq!(frontmatter_field(&file, "status"), None, "{name}");
    }
    let link = dir.path().join("link.md");
    fs::write(dir.path().join("ok.md"), "---\nstatus: a\n---\n").expect("write");
    std::os::unix::fs::symlink(dir.path().join("ok.md"), &link).expect("symlink");
    assert_eq!(frontmatter_field(&link, "status"), None);
}
