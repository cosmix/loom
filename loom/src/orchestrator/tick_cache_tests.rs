use super::{read, record, Phase};

#[test]
fn recording_uses_the_requested_directory() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();

    record(first.path(), Phase::Sync);
    record(second.path(), Phase::Spawning);
    assert_eq!(
        read(first.path()).unwrap().unwrap().phase,
        Some(Phase::Sync)
    );
    assert_eq!(
        read(second.path()).unwrap().unwrap().phase,
        Some(Phase::Spawning)
    );

    record(first.path(), Phase::Idle);
    assert_eq!(
        read(first.path()).unwrap().unwrap().phase,
        Some(Phase::Idle)
    );
    assert_eq!(
        read(second.path()).unwrap().unwrap().phase,
        Some(Phase::Spawning)
    );
}
