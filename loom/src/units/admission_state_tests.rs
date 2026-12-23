use super::*;
#[test]
fn bound_is_the_lower_of_ceiling_and_limit() {
    let cases = [
        (Some(4), None, Some(4)),
        (Some(3), Some(5), Some(3)),
        (Some(5), Some(3), Some(3)),
        (None, Some(2), Some(2)),
        (None, None, None),
    ];
    for (ceiling, limit, bound) in cases {
        let state = ProviderAdmission {
            ceiling,
            limit,
            ..Default::default()
        };
        assert_eq!(state.bound(), bound, "ceiling {ceiling:?}, limit {limit:?}");
    }
}
#[test]
fn the_admission_file_round_trips() {
    let d = tempfile::tempdir().unwrap();
    let mut s = AdmissionState::default();
    s.codex.ceiling = Some(3);
    save(d.path(), &s).unwrap();
    assert_eq!(load(d.path()).unwrap(), Some(s));
}
#[test]
fn a_fresh_state_has_no_bound() {
    let s = AdmissionState::default();
    for p in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
        assert_eq!(s.of(p).bound(), None);
    }
}
#[test]
fn ceilings_and_tick_facts_pick_the_providers_field() {
    let ceilings = Ceilings {
        claude: Some(1),
        codex: Some(2),
        agy: Some(3),
    };
    let tick = |count| ProviderTick {
        count,
        ..Default::default()
    };
    let mut facts = TickFacts {
        now: Utc::now(),
        ceilings,
        throttles: Vec::new(),
        claude: tick(1),
        codex: tick(2),
        agy: tick(3),
    };
    let providers = [Implementer::Claude, Implementer::Codex, Implementer::Agy];
    for (index, p) in providers.into_iter().enumerate() {
        assert_eq!(ceilings.of(p), Some(index + 1));
        assert_eq!(facts.of(p).count, index + 1);
        facts.of_mut(p).count += 10;
    }
    let counts = [facts.claude.count, facts.codex.count, facts.agy.count];
    assert_eq!(counts, [11, 12, 13]);
}

#[test]
fn an_admission_file_with_an_unknown_field_is_refused() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("units")).unwrap();
    std::fs::write(d.path().join("units/admission.json"), br#"{"unknown":1}"#).unwrap();
    assert!(load(d.path()).is_err());
}
