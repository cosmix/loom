use std::cmp::Reverse;

pub use crate::plan_server::wire::live_presence::Colour;

/// Hues are degrees on the OKLCH colour wheel; lightness and chroma come from the web theme tokens.
const HUES: u16 = 360;
/// Claude's reserved hue (orange). People never take a hue within `MIN_HUE_DISTANCE` of it.
pub const CLAUDE: Colour = Colour { hue: 41 };
/// The closest two people on one feature may sit on the wheel. At constant lightness and chroma
/// 30 degrees is the smallest step that still reads as another colour (red against orange), and a
/// shift always finds a clear hue while at most six hues, Claude's included, are taken (360 / 30
/// / 2), so the first six people on a feature always clear each other.
/// Revisit it if the theme tokens change chroma or lightness enough to change that.
pub const MIN_HUE_DISTANCE: u16 = 30;

/// The 32-bit FNV-1a hash over UTF-8 bytes, as the web's `fnv1a32` computes it.
pub fn fnv1a32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

/// A display name as colours see it: case and surrounding whitespace do not matter.
pub fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The hue a display name hashes to.
pub fn hue_of(name: &str) -> u16 {
    (fnv1a32(name_key(name).as_bytes()) % u32::from(HUES)) as u16
}

/// The shorter way round the wheel between two hues, in degrees.
pub fn hue_distance(a: u16, b: u16) -> u16 {
    let delta = a.abs_diff(b) % HUES;
    delta.min(HUES - delta)
}

/// The colour for `name` among the people `present` on the feature.
///
/// It is the hue the name hashes to when that clears everyone present and Claude by
/// `MIN_HUE_DISTANCE`; otherwise the nearest hue that does. When no hue clears, the one farthest
/// from its nearest neighbour. Ties go to the hue nearest the hashed one, then the lower hue.
pub fn assign(present: &[Colour], name: &str) -> Colour {
    let wanted = hue_of(name);
    let gap = |hue: u16| {
        present
            .iter()
            .chain([&CLAUDE])
            .map(|taken| hue_distance(hue, taken.hue))
            .min()
            .unwrap_or(MIN_HUE_DISTANCE)
    };
    let hue = (0..HUES)
        .max_by_key(|hue| {
            (
                gap(*hue).min(MIN_HUE_DISTANCE),
                Reverse(hue_distance(*hue, wanted)),
                Reverse(*hue),
            )
        })
        .unwrap_or(wanted);
    Colour { hue }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_one_name_alone_always_gets_its_hash_hue_unless_it_is_near_claude() {
        for name in ["Ada", "Bo", "Cy", "Dee", "Eli", "Fay", "Gus"] {
            let colour = assign(&[], name);
            assert_eq!(colour, assign(&[], name), "{name} is stable");
            if hue_distance(hue_of(name), CLAUDE.hue) >= MIN_HUE_DISTANCE {
                assert_eq!(colour.hue, hue_of(name), "{name} keeps the hashed hue");
            } else {
                assert!(hue_distance(colour.hue, CLAUDE.hue) >= MIN_HUE_DISTANCE);
            }
        }
    }

    /// Two names whose hashed hues sit closer than the minimum distance, and clear Claude.
    fn close_pair() -> (String, String) {
        let names: Vec<String> = (0..400).map(|n| format!("person-{n}")).collect();
        let clear = |name: &&String| hue_distance(hue_of(name), CLAUDE.hue) >= 2 * MIN_HUE_DISTANCE;
        for first in names.iter().filter(clear) {
            for second in names.iter().filter(clear) {
                let apart = hue_distance(hue_of(first), hue_of(second));
                if first != second && apart > 0 && apart < MIN_HUE_DISTANCE {
                    return (first.clone(), second.clone());
                }
            }
        }
        panic!("no pair of names hashes within {MIN_HUE_DISTANCE} degrees");
    }

    #[test]
    fn test_names_hashing_close_together_get_hues_at_least_the_minimum_apart() {
        let (first, second) = close_pair();
        let held = assign(&[], &first);
        assert_eq!(held.hue, hue_of(&first));
        let shifted = assign(&[held], &second);
        assert_ne!(shifted.hue, hue_of(&second), "the second name was shifted");
        assert!(hue_distance(held.hue, shifted.hue) >= MIN_HUE_DISTANCE);
        assert!(hue_distance(CLAUDE.hue, shifted.hue) >= MIN_HUE_DISTANCE);
        // Arriving the other way round gives the same guarantee, and the same name alone is unchanged.
        let other = assign(&[assign(&[], &second)], &first);
        assert!(hue_distance(other.hue, hue_of(&second)) >= MIN_HUE_DISTANCE);
        assert_eq!(assign(&[], &second).hue, hue_of(&second));
    }

    #[test]
    fn test_the_first_six_arrivals_keep_clear_of_each_other_and_of_claude() {
        for seed in 0..5_000 {
            let mut present: Vec<Colour> = Vec::new();
            for n in 0..6 {
                let colour = assign(&present, &format!("s{seed}-{n}"));
                for taken in present.iter().chain([&CLAUDE]) {
                    let apart = hue_distance(colour.hue, taken.hue);
                    assert!(apart >= MIN_HUE_DISTANCE, "seed {seed} person {n}: {apart}");
                }
                present.push(colour);
            }
        }
    }

    #[test]
    fn test_a_crowd_of_one_name_still_gets_distinct_hues() {
        let mut present: Vec<Colour> = Vec::new();
        for _ in 0..40 {
            let colour = assign(&present, "Same Name");
            assert!(present.iter().all(|taken| taken.hue != colour.hue));
            assert_ne!(colour.hue, CLAUDE.hue);
            present.push(colour);
        }
    }
}
