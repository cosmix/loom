use super::*;

/// The best `gap` any grid colour reaches against `present` and Claude.
fn best_gap(present: &[Colour]) -> u32 {
    grid().map(|colour| gap(colour, present)).max().unwrap()
}

/// Names `s{seed}-{n}` for `n` in `0..count` arriving one after another on a feature.
fn arrivals(seed: u32, count: u32) -> Vec<Colour> {
    let mut present: Vec<Colour> = Vec::new();
    for n in 0..count {
        let colour = assign(&present, &format!("s{seed}-{n}"));
        present.push(colour);
    }
    present
}

#[test]
fn test_fnv1a32_matches_the_web_hash_over_utf8() {
    assert_eq!(fnv1a32(b""), 0x811c_9dc5);
    assert_eq!(fnv1a32(b"a"), 0xe40c_292c);
    assert_eq!(fnv1a32("p-Δ".as_bytes()), 0x7ae8_c584);
}

#[test]
fn test_hue_of_ignores_case_and_surrounding_whitespace() {
    assert_eq!(hue_of("Ada Lovelace"), hue_of("  ada lovelace\n"));
    assert!(hue_of("Ada") < 360 && hue_of("Бо") < 360);
    assert_ne!(hue_of("Ada"), hue_of("Bo"));
}

#[test]
fn test_hue_distance_wraps_the_wheel() {
    assert_eq!(hue_distance(350, 10), 20);
    assert_eq!(hue_distance(10, 350), 20);
    assert_eq!(hue_distance(0, 180), 180);
    assert_eq!(hue_distance(90, 90), 0);
}

#[test]
fn test_min_distance_is_the_default_step_colours_a_minimum_hue_distance_apart() {
    let at = |hue| Colour::at_default(hue);
    assert_eq!(distance(at(0), at(MIN_HUE_DISTANCE)), MIN_DISTANCE);
    assert_eq!(distance(at(350), at(20)), MIN_DISTANCE);
    assert!(distance(at(0), at(MIN_HUE_DISTANCE - 1)) < MIN_DISTANCE);
}

#[test]
fn test_distance_is_symmetric_zero_only_for_equal_colours_and_grows_with_each_axis() {
    let base = Colour::at_default(100);
    assert_eq!(distance(base, base), 0);
    for other in grid().filter(|other| *other != base) {
        assert_eq!(distance(base, other), distance(other, base));
        assert!(distance(base, other) > 0, "{other:?}");
    }
    let lighter = Colour { l: 2, ..base };
    let chromatic = Colour { c: 0, ..base };
    assert!(distance(base, lighter) > 0 && distance(base, chromatic) > 0);
    assert!(distance(base, Colour { l: 0, ..base }) > 0);
}

#[test]
fn test_one_name_alone_keeps_its_hashed_default_colour_unless_it_is_near_claude() {
    for name in ["Ada", "Bo", "Cy", "Dee", "Eli", "Fay", "Gus"] {
        let colour = assign(&[], name);
        assert_eq!(colour, assign(&[], name), "{name} is stable");
        let hashed = Colour::at_default(hue_of(name));
        if distance(hashed, CLAUDE) >= MIN_DISTANCE {
            assert_eq!(colour, hashed, "{name} keeps the hashed colour");
        } else {
            assert!(distance(colour, CLAUDE) >= MIN_DISTANCE);
        }
    }
}

#[test]
fn test_names_hashing_near_claude_are_moved_clear_of_it() {
    let near: Vec<String> = (0..2_000)
        .map(|n| format!("near-{n}"))
        .filter(|name| distance(Colour::at_default(hue_of(name)), CLAUDE) < MIN_DISTANCE)
        .collect();
    assert!(near.len() > 20, "the sample has names near Claude");
    for name in &near {
        let colour = assign(&[], name);
        assert_ne!(colour, Colour::at_default(hue_of(name)), "{name} moved");
        assert!(distance(colour, CLAUDE) >= MIN_DISTANCE, "{name}");
        assert_eq!(
            gap(colour, &[]),
            best_gap(&[]),
            "{name} went to the farthest point"
        );
    }
}

#[test]
fn test_a_name_close_to_a_present_colour_is_shifted_clear_of_it_and_of_claude() {
    let held = assign(&[], "Held Person");
    assert_eq!(held, Colour::at_default(hue_of("Held Person")));
    let twin = assign(&[held], "Held Person");
    assert_ne!(twin, held);
    assert!(distance(twin, held) >= MIN_DISTANCE);
    assert!(distance(twin, CLAUDE) >= MIN_DISTANCE);
}

#[test]
fn test_assignment_is_deterministic_and_matches_the_golden_case() {
    let present = [
        Colour::at_default(hue_of("golden")),
        Colour::at_default(200),
        Colour {
            hue: 300,
            l: 0,
            c: 0,
        },
    ];
    let first = assign(&present, "golden");
    assert_eq!(first, assign(&present, "golden"));
    // "golden" hashes to hue 44, next to Claude (41) and to the person already holding it.
    assert_eq!(
        first,
        Colour {
            hue: 122,
            l: 0,
            c: 1
        }
    );
}

#[test]
fn test_the_pick_is_the_farthest_grid_point_with_ties_in_the_documented_order() {
    let mut checked_shifted = 0;
    for seed in 0..20 {
        let present = arrivals(seed, 20);
        for n in 0..10 {
            let name = format!("late-{seed}-{n}");
            let hashed = Colour::at_default(hue_of(&name));
            let picked = assign(&present, &name);
            if gap(hashed, &present) >= MIN_DISTANCE {
                assert_eq!(picked, hashed);
                continue;
            }
            checked_shifted += 1;
            let best = best_gap(&present);
            assert_eq!(gap(picked, &present), best, "{name} is the farthest point");
            let expected = grid()
                .filter(|colour| gap(*colour, &present) == best)
                .min_by_key(|colour| (distance(*colour, hashed), colour.hue, colour.l, colour.c))
                .unwrap();
            assert_eq!(picked, expected, "{name} wins its ties in order");
        }
    }
    assert!(checked_shifted > 20, "the crowded sample needed shifts");
}

#[test]
fn test_the_first_twelve_arrivals_keep_clear_of_each_other_and_of_claude() {
    for seed in 0..1_000 {
        let present = arrivals(seed, 12);
        for (n, colour) in present.iter().enumerate() {
            let taken = present[..n].iter().chain([&CLAUDE]);
            for other in taken {
                let apart = distance(*colour, *other);
                assert!(apart >= MIN_DISTANCE, "seed {seed} person {n}: {apart}");
            }
        }
    }
}

#[test]
fn test_a_crowd_of_one_name_still_gets_distinct_colours() {
    let mut present: Vec<Colour> = Vec::new();
    for _ in 0..40 {
        let colour = assign(&present, "Same Name");
        assert!(!present.contains(&colour));
        assert_ne!(colour, CLAUDE);
        present.push(colour);
    }
}

#[test]
fn test_css_matches_the_web_colour_strings() {
    let colour = Colour {
        hue: 128,
        l: 2,
        c: 0,
    };
    assert_eq!(css(colour), "oklch(var(--live-l-2) var(--live-c-0) 128)");
    assert_eq!(
        css_tint(Colour::at_default(207)),
        "color-mix(in oklch, oklch(var(--live-l-1) var(--live-c-1) 207) 25%, transparent)"
    );
}

#[test]
fn test_default_steps_are_omitted_from_the_wire_form() {
    let at_default = serde_json::to_value(Colour::at_default(207)).unwrap();
    assert_eq!(at_default, serde_json::json!({ "hue": 207 }));
    let other = serde_json::to_value(Colour {
        hue: 128,
        l: 2,
        c: 0,
    })
    .unwrap();
    assert_eq!(other, serde_json::json!({ "hue": 128, "l": 2, "c": 0 }));
    let back: Colour = serde_json::from_value(serde_json::json!({ "hue": 207 })).unwrap();
    assert_eq!(back, Colour::at_default(207));
}

#[test]
fn test_the_wire_form_rejects_out_of_range_steps_hues_and_unknown_fields() {
    let parse = |json: serde_json::Value| serde_json::from_value::<Colour>(json);
    assert!(parse(serde_json::json!({ "hue": 359, "l": 2, "c": 1 })).is_ok());
    assert!(parse(serde_json::json!({ "hue": 0, "l": 0, "c": 0 })).is_ok());
    for bad in [
        serde_json::json!({ "hue": 10, "l": 3 }),
        serde_json::json!({ "hue": 10, "c": 2 }),
        serde_json::json!({ "hue": 360 }),
        serde_json::json!({ "hue": 10, "l": 255, "c": 255 }),
        serde_json::json!({ "hue": 10, "l": -1 }),
        serde_json::json!({ "hue": 10, "extra": 1 }),
        serde_json::json!({ "l": 1 }),
    ] {
        assert!(parse(bad.clone()).is_err(), "{bad} is rejected");
    }
}

#[test]
fn test_a_same_hue_pair_one_lightness_step_apart_is_a_clash() {
    for hue in [0, 41, 200] {
        for c in 0..C_STEPS {
            for l in 0..L_STEPS - 1 {
                let (a, b) = (Colour { hue, l, c }, Colour { hue, l: l + 1, c });
                assert!(distance(a, b) < MIN_DISTANCE, "{a:?} against {b:?}");
            }
        }
    }
}

#[test]
fn test_assigning_to_a_crowd_of_two_hundred_is_fast() {
    let present = arrivals(7, 200);
    let started = std::time::Instant::now();
    let colour = assign(&present, "the newcomer");
    let took = started.elapsed();
    assert_eq!(colour, assign(&present, "the newcomer"));
    // Debug builds run it in about a millisecond, and a loaded CI runner has taken 80 ms. The
    // bound is set to catch a change in the algorithm's growth, which costs seconds.
    assert!(took < std::time::Duration::from_secs(1), "took {took:?}");
}

#[derive(serde::Deserialize)]
struct FixtureCase {
    name: String,
    present: Vec<Colour>,
    colour: Colour,
}

#[derive(serde::Deserialize)]
struct Fixture {
    cases: Vec<FixtureCase>,
}

/// The web client previews a name's colour with its own `assignColour`; both read this file, so
/// neither can drift from the other (`web/src/plan/live/colour-assign.test.ts`).
#[test]
fn test_assign_matches_the_fixture_the_web_client_is_tested_against() {
    let fixture: Fixture = serde_json::from_str(include_str!(
        "../../../../../web/src/plan/api/fixtures/presence-colours.json"
    ))
    .unwrap();
    assert!(fixture.cases.len() > 40);
    for case in fixture.cases {
        assert_eq!(
            assign(&case.present, &case.name),
            case.colour,
            "name {:?} among {:?}",
            case.name,
            case.present
        );
    }
}
