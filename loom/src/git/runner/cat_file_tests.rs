use super::cat_file::{next_object, BatchObject, CatFileBatch};
use crate::test_git::TestRepo;
use std::io::Cursor;

#[test]
fn test_one_process_answers_many_reads_including_missing_objects() {
    let repo = TestRepo::new();
    let first = repo.commit_file("doc/a.md", "one\n", "first");
    let second = repo.commit_file("doc/a.md", "two", "second");
    let mut batch = CatFileBatch::start(repo.path(), 1024).unwrap();

    let read = |batch: &mut CatFileBatch, name: &str| batch.read(name).unwrap();
    assert_eq!(
        read(&mut batch, &format!("{first}:doc/a.md")),
        BatchObject::Blob(b"one\n".to_vec())
    );
    assert_eq!(
        read(&mut batch, &format!("{second}:doc/gone.md")),
        BatchObject::Missing
    );
    assert_eq!(
        read(&mut batch, &"0".repeat(first.len())),
        BatchObject::Missing
    );
    assert_eq!(
        read(&mut batch, &format!("{second}:doc/a.md")),
        BatchObject::Blob(b"two".to_vec())
    );
}

#[test]
fn test_oversized_blobs_and_other_types_keep_the_stream_in_step() {
    let repo = TestRepo::new();
    let commit = repo.commit_file("doc/big.md", &"x".repeat(100), "big");
    repo.commit_file("doc/small.md", "s", "small");
    let mut batch = CatFileBatch::start(repo.path(), 99).unwrap();

    assert_eq!(
        batch.read(&format!("{commit}:doc/big.md")).unwrap(),
        BatchObject::TooLarge(100)
    );
    assert_eq!(
        batch.read(&format!("{commit}:doc")).unwrap(),
        BatchObject::NotBlob("tree".to_owned())
    );
    assert_eq!(
        batch.read("HEAD:doc/small.md").unwrap(),
        BatchObject::Blob(b"s".to_vec())
    );
}

#[test]
fn test_a_name_with_a_newline_is_refused_without_breaking_the_reader() {
    let repo = TestRepo::new();
    repo.commit_file("a.md", "a", "a");
    let mut batch = CatFileBatch::start(repo.path(), 10).unwrap();
    assert!(batch.read("HEAD:a.md\nHEAD:a.md").is_err());
    assert_eq!(
        batch.read("HEAD:a.md").unwrap(),
        BatchObject::Blob(b"a".to_vec())
    );
}

#[test]
fn test_truncated_or_malformed_output_is_an_error() {
    let parse = |raw: &[u8]| next_object(&mut Cursor::new(raw.to_vec()), 10);
    assert!(parse(b"").unwrap().is_none());
    assert!(parse(b"abc blob 5\nab").is_err());
    assert!(parse(b"abc blob 2\nabX").is_err());
    assert!(parse(b"abc blob").is_err());
    assert!(parse(b"name ambiguous\n").is_err());
    assert_eq!(
        parse(b"abc blob 2\nab\n").unwrap(),
        Some(BatchObject::Blob(b"ab".to_vec()))
    );
}

fn alive(pid: u32) -> bool {
    let pid = nix::unistd::Pid::from_raw(i32::try_from(pid).unwrap());
    nix::sys::signal::kill(pid, None).is_ok()
}

#[test]
fn test_a_dead_git_breaks_every_later_read() {
    let repo = TestRepo::new();
    repo.commit_file("a.md", "a", "a");
    let mut batch = CatFileBatch::start(repo.path(), 10).unwrap();
    assert!(batch.read("HEAD:a.md").is_ok());
    let pid = nix::unistd::Pid::from_raw(i32::try_from(batch.pid()).unwrap());
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL).unwrap();
    assert!(batch.read("HEAD:a.md").is_err());
    let later = batch.read("HEAD:a.md").unwrap_err();
    assert!(later.to_string().contains("failed earlier"), "{later:#}");
}

#[test]
fn test_dropping_the_reader_retires_git() {
    let repo = TestRepo::new();
    repo.commit_file("a.md", "a", "a");
    let mut batch = CatFileBatch::start(repo.path(), 10).unwrap();
    let pid = batch.pid();
    assert!(alive(pid));
    drop(batch);
    assert!(!alive(pid), "git cat-file {pid} outlived its reader");
}
