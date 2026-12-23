use super::*;
const PROVIDERS: [Implementer; 3] = [Implementer::Claude, Implementer::Codex, Implementer::Agy];

fn of(waits: &Waits, provider: Implementer) -> &ProviderWaits {
    match provider {
        Implementer::Claude => &waits.claude,
        Implementer::Codex => &waits.codex,
        Implementer::Agy => &waits.agy,
    }
}

#[test]
fn notes_add_up_per_provider_and_reason() {
    let dir = tempfile::tempdir().unwrap();
    for (secs, provider) in [10, 20, 30].into_iter().zip(PROVIDERS) {
        let wait = |reason, secs| note_worker_wait(dir.path(), "p", provider, reason, secs);
        wait(WaitReason::WorkingLimit, secs + 1).unwrap();
        wait(WaitReason::WorkingLimit, secs + 2).unwrap();
        wait(WaitReason::Ceiling, secs + 3).unwrap();
    }
    let waits = load(dir.path(), "p").unwrap();
    for (secs, provider) in [10, 20, 30].into_iter().zip(PROVIDERS) {
        let expected = ProviderWaits {
            behind_limit: WaitTotal {
                secs: 2 * secs + 3,
                count: 2,
            },
            behind_ceiling: WaitTotal {
                secs: secs + 3,
                count: 1,
            },
            ..Default::default()
        };
        assert_eq!(of(&waits, provider), &expected, "{provider:?}");
    }
    assert_eq!(waits.stages, WaitTotal::default());
}

#[test]
fn shifts_count_per_provider_and_reason() {
    let dir = tempfile::tempdir().unwrap();
    let reasons = [
        (ShiftReason::LeadingSignal, 1),
        (ShiftReason::NoRoom, 2),
        (ShiftReason::LaneUnavailable, 3),
    ];
    for provider in PROVIDERS {
        for (reason, times) in reasons {
            for _ in 0..times {
                note_shift(dir.path(), "p", provider, reason).unwrap();
            }
        }
    }
    let waits = load(dir.path(), "p").unwrap();
    let expected = ProviderWaits {
        shifted_leading: 1,
        shifted_no_room: 2,
        shifted_unavailable: 3,
        ..Default::default()
    };
    for provider in PROVIDERS {
        assert_eq!(of(&waits, provider), &expected, "{provider:?}");
    }
}
#[test]
fn a_record_of_another_plan_is_replaced_on_the_first_write() {
    let d = tempfile::tempdir().unwrap();
    note_stage_wait(d.path(), "old", 5).unwrap();
    note_stage_wait(d.path(), "new", 2).unwrap();
    assert_eq!(
        load(d.path(), "new").unwrap().stages,
        WaitTotal { secs: 2, count: 1 }
    );
}
#[test]
fn an_absent_record_loads_as_zeros() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        load(d.path(), "p").unwrap(),
        Waits {
            plan_id: "p".into(),
            ..Default::default()
        }
    );
}
#[test]
fn a_record_with_an_unknown_field_is_refused() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("units")).unwrap();
    std::fs::write(d.path().join("units/waits.json"), br#"{"unknown":1}"#).unwrap();
    assert!(note_stage_wait(d.path(), "p", 2).is_err());
    assert_eq!(
        std::fs::read(d.path().join("units/waits.json")).unwrap(),
        br#"{"unknown":1}"#
    );
}
#[cfg(unix)]
#[test]
fn a_symlinked_waits_file_is_refused() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("units")).unwrap();
    std::os::unix::fs::symlink("missing", d.path().join("units/waits.json")).unwrap();
    assert!(note_stage_wait(d.path(), "p", 2).is_err());
}
