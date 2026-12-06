//! Unit tests for the filesystem half of `loom docs move`.

use super::{write_all, Rewrite};

fn rewrite(
    label: &'static str,
    path: std::path::PathBuf,
    original: &str,
    content: &str,
) -> Rewrite {
    Rewrite {
        label,
        path,
        original: original.to_owned(),
        content: content.to_owned(),
        mode: 0o644,
    }
}

/// The file that fails to write was never written, so the rollback restores only the
/// files before it: a failed restore of the failing file would report an undo failure
/// although every written file was put back.
#[test]
fn a_failed_write_reports_the_failed_file_and_restores_the_written_ones() {
    let dir = tempfile::tempdir().expect("temp dir");
    let first = dir.path().join("first.txt");
    std::fs::write(&first, "old").expect("seed");
    let failing = dir.path().join("missing").join("second.txt");
    let rewrites = [
        rewrite("one", first.clone(), "old", "new"),
        rewrite("two", failing.clone(), "old", "new"),
    ];

    let error = write_all(&rewrites).expect_err("the second write fails");

    let text = format!("{error:#}");
    assert!(
        text.contains("rewriting") && text.contains("second.txt") && text.contains("two step"),
        "{text}"
    );
    assert!(!text.contains("restoring rewritten files failed"), "{text}");
    assert_eq!(std::fs::read_to_string(&first).expect("first"), "old");
    assert!(!failing.exists());
}
