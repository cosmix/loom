//! Contracts for the bounded no-follow read (`crate::fs::safe_read`), plan
//! stage 8, unit C2.

use crate::fs::safe_read::{read_bounded_no_follow, read_to_string_no_follow, OverLimit};

#[test]
fn bounded_read_refuses_a_symlink() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let target = dir.path().join("target.txt");
    std::fs::write(&target, b"secret").expect("write target");
    let link = dir.path().join("link.txt");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");

    let bytes = read_bounded_no_follow(&target, 1024).expect("regular file reads");
    assert_eq!(bytes, b"secret");
    assert!(
        read_bounded_no_follow(&link, 1024).is_err(),
        "a symlinked final component must be refused"
    );
    assert!(read_to_string_no_follow(&link, 1024).is_err());
    let missing = read_bounded_no_follow(&dir.path().join("absent"), 1024)
        .expect_err("a missing file is an error");
    assert!(crate::fs::safe_read::is_not_found(&missing));
}

#[test]
fn bounded_read_refuses_an_oversized_file() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let path = dir.path().join("big.bin");
    std::fs::write(&path, vec![b'x'; 5_000]).expect("write file");

    let error = read_bounded_no_follow(&path, 4_096).expect_err("over the bound");
    assert!(
        error.downcast_ref::<OverLimit>().is_some(),
        "oversized error must carry OverLimit: {error:#}"
    );
    let bytes = read_bounded_no_follow(&path, 5_000).expect("at the bound");
    assert_eq!(bytes.len(), 5_000);
    let _: u64 = crate::fs::locking::MAX_LOCKED_FILE_BYTES;

    #[cfg(target_os = "linux")]
    {
        // A procfs file reports size 0 yet holds more than 16 bytes: a read
        // that trusts the size and reads to the end would return it all.
        let result = read_bounded_no_follow(std::path::Path::new("/proc/self/status"), 16);
        assert!(
            result.is_err(),
            "a file growing past the bound must be refused"
        );
    }
}
