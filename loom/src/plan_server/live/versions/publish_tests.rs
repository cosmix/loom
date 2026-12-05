use super::*;

#[test]
fn test_word_hunks_on_one_line_count_once() {
    for (old, new, counts) in [
        ("a one b two\n", "a red b blue\n", (1, 1)),
        ("a\nb\n", "a\nextra\nb\n", (1, 0)),
        ("a\nb\n", "ab\n", (1, 2)),
        ("one", "one\n", (1, 1)),
        ("abc\n", "", (0, 1)),
    ] {
        assert_eq!(line_counts(old, new, &hunks(old, new)), counts);
    }
}

#[test]
fn test_pause_and_elapsed_time_each_close_a_burst() {
    let id = VersionId("next".into());
    let group = VersionId("first".into());
    let checkpoint = VersionKind::Edit {
        cause: EditCause::Interval,
    };
    let pause = VersionKind::Edit {
        cause: EditCause::Pause,
    };
    let group_at = |previous, time| {
        burst_group(
            Some((&group, 20, previous)),
            &id,
            &checkpoint,
            time,
            Duration::from_millis(10),
        )
    };
    assert_eq!(group_at(&checkpoint, 30), group);
    assert_eq!(group_at(&checkpoint, 31), id);
    assert_eq!(group_at(&pause, 21), id);
}
