use crate::plan_server::hosted::identity::PersonId;

pub use crate::plan_server::wire::live_presence::Colour;

/// HSB of the light-theme colours with hue in degrees and saturation and brightness in [0, 1].
pub const PALETTE_HSB: [(f32, f32, f32); 24] = [
    (16.61, 0.68, 0.75),
    (33.29, 0.94, 0.72),
    (33.26, 0.70, 0.62),
    (47.98, 0.95, 0.49),
    (62.31, 0.69, 0.47),
    (77.04, 0.93, 0.55),
    (101.06, 0.96, 0.40),
    (128.08, 0.48, 0.57),
    (166.24, 0.93, 0.48),
    (169.57, 0.74, 0.58),
    (183.17, 0.91, 0.60),
    (194.24, 0.77, 0.67),
    (199.80, 0.93, 0.78),
    (204.89, 0.89, 0.50),
    (212.00, 0.92, 0.96),
    (238.35, 0.36, 0.73),
    (270.48, 0.84, 0.65),
    (273.08, 0.60, 0.76),
    (302.33, 0.48, 0.42),
    (327.72, 0.49, 0.70),
    (329.18, 0.56, 0.52),
    (359.08, 0.43, 0.71),
    (14.53, 0.93, 0.87),
    (23.55, 0.84, 0.47),
];

const PERSON_COLOURS: u8 = PALETTE_HSB.len() as u8 - 1;
/// The closest any two person colours of the palette sit; `assign` never hands out a pair nearer.
/// A property of the table that tests hold it to; `assign` maximises the gap instead of reading it.
#[cfg(test)]
pub const MIN_COLOUR_DISTANCE: f32 = 0.13;

pub fn hash_index(person: &PersonId) -> u8 {
    // Match the web palette's 32-bit FNV-1a hash over UTF-8 bytes.
    let hash = person
        .0
        .as_bytes()
        .iter()
        .fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
    1 + (hash % u32::from(PERSON_COLOURS)) as u8
}

pub fn distance(a: Colour, b: Colour) -> f32 {
    let (a_hue, a_saturation, a_brightness) = PALETTE_HSB[usize::from(a.index)];
    let (b_hue, b_saturation, b_brightness) = PALETTE_HSB[usize::from(b.index)];
    let hue_delta = (a_hue - b_hue).abs();
    let hue = hue_delta.min(360.0 - hue_delta) / 180.0;
    let saturation = a_saturation - b_saturation;
    let brightness = a_brightness - b_brightness;
    (hue * hue + 0.5 * saturation * saturation + brightness * brightness).sqrt()
}

/// The distance from each unused person colour to the nearest colour in `present`, by index.
fn free_gaps(present: &[(PersonId, Colour)]) -> Vec<(u8, f32)> {
    (1..=PERSON_COLOURS)
        .filter(|index| present.iter().all(|(_, used)| used.index != *index))
        .map(|index| {
            let colour = Colour { index };
            let gap = present
                .iter()
                .map(|(_, used)| distance(*used, colour))
                .fold(f32::INFINITY, f32::min);
            (index, gap)
        })
        .collect()
}

/// Nobody present: the hashed colour. Otherwise the unused colour farthest from everyone present,
/// ties going to the first in order from the newcomer's hash. Past 23 people: the least used.
pub fn assign(present: &[(PersonId, Colour)], newcomer: &PersonId) -> Colour {
    if present.is_empty() {
        return Colour {
            index: hash_index(newcomer),
        };
    }
    let start = hash_index(newcomer) - 1;
    let rank = |index: u8| (index - 1 + PERSON_COLOURS - start) % PERSON_COLOURS;
    let farthest = free_gaps(present)
        .into_iter()
        .min_by(|(a, gap_a), (b, gap_b)| gap_b.total_cmp(gap_a).then(rank(*a).cmp(&rank(*b))));
    if let Some((index, _)) = farthest {
        return Colour { index };
    }

    let mut counts = [0; PALETTE_HSB.len()];
    for (_, colour) in present {
        counts[usize::from(colour.index)] += 1;
    }
    let index = (1..=PERSON_COLOURS)
        .min_by_key(|index| (counts[usize::from(*index)], *index))
        .unwrap_or(1);
    Colour { index }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_person_colours_meet_minimum_distance() {
        for first in 1..=PERSON_COLOURS {
            for second in first + 1..=PERSON_COLOURS {
                let distance = distance(Colour { index: first }, Colour { index: second });
                assert!(
                    distance >= MIN_COLOUR_DISTANCE,
                    "{first} and {second}: {distance}"
                );
            }
        }
    }

    #[test]
    fn test_hash_index_uses_utf8() {
        assert_eq!(hash_index(&PersonId("p-é".into())), 15);
    }

    fn person(n: usize) -> PersonId {
        PersonId(format!("p{n}"))
    }

    #[test]
    fn test_assign_with_nobody_present_is_the_hashed_colour() {
        let newcomer = person(7);
        assert_eq!(assign(&[], &newcomer).index, hash_index(&newcomer));
    }

    #[test]
    fn test_assign_takes_the_free_colour_farthest_from_everyone_present() {
        let present = [
            (person(0), Colour { index: 5 }),
            (person(1), Colour { index: 17 }),
        ];
        let given = assign(&present, &person(2));
        let gap = |index| {
            present
                .iter()
                .map(|(_, used)| distance(*used, Colour { index }))
                .fold(f32::INFINITY, f32::min)
        };
        let best = (1..=PERSON_COLOURS)
            .filter(|index| ![5, 17].contains(index))
            .map(gap)
            .fold(0.0, f32::max);
        assert_eq!(gap(given.index), best);
    }

    /// Smallest pairwise distance among `colours`.
    fn closest_pair(colours: &[u8]) -> f32 {
        let mut closest = f32::INFINITY;
        for (at, a) in colours.iter().enumerate() {
            for b in &colours[at + 1..] {
                closest = closest.min(distance(Colour { index: *a }, Colour { index: *b }));
            }
        }
        closest
    }

    /// The closest pair over every sequence of `people` assignments that starts from any colour
    /// and follows every way `assign` can break a tie.
    fn worst_closest_pair(people: usize) -> f32 {
        fn walk(chosen: &mut Vec<u8>, people: usize, worst: &mut f32) {
            if chosen.len() == people {
                *worst = worst.min(closest_pair(chosen));
                return;
            }
            let present: Vec<(PersonId, Colour)> = chosen
                .iter()
                .enumerate()
                .map(|(n, index)| (person(n), Colour { index: *index }))
                .collect();
            let gaps = free_gaps(&present);
            let top = gaps.iter().map(|(_, gap)| *gap).fold(0.0, f32::max);
            for (index, _) in gaps.into_iter().filter(|(_, gap)| *gap >= top - 1e-6) {
                chosen.push(index);
                walk(chosen, people, worst);
                chosen.pop();
            }
        }
        let mut worst = f32::INFINITY;
        for first in 1..=PERSON_COLOURS {
            walk(&mut vec![first], people, &mut worst);
        }
        worst
    }

    #[test]
    fn test_any_eight_people_assigned_in_sequence_are_at_least_a_quarter_apart() {
        let worst = worst_closest_pair(8);
        assert!(
            worst >= 0.25,
            "closest pair over every 8-person sequence: {worst}"
        );
    }

    #[test]
    fn test_assign_keeps_eight_random_arrivals_a_quarter_apart() {
        for seed in 0..10_000 {
            let mut present: Vec<(PersonId, Colour)> = Vec::new();
            for n in 0..8 {
                let newcomer = PersonId(format!("s{seed}-{n}"));
                let colour = assign(&present, &newcomer);
                present.push((newcomer, colour));
            }
            let indices: Vec<u8> = present.iter().map(|(_, colour)| colour.index).collect();
            let closest = closest_pair(&indices);
            assert!(closest >= 0.25, "seed {seed} gave {indices:?}: {closest}");
        }
    }

    #[test]
    fn test_assign_uses_least_used_colour_with_lowest_index_on_ties() {
        let mut present = Vec::new();
        for n in 0..PERSON_COLOURS {
            let person = PersonId(format!("p{n}"));
            let colour = assign(&present, &person);
            assert_ne!(colour.index, 0);
            assert!(present.iter().all(|(_, used)| *used != colour));
            present.push((person, colour));
        }

        let newcomer = PersonId("newcomer".into());
        assert_eq!(assign(&present, &newcomer).index, 1);
        present.push((newcomer, Colour { index: 1 }));
        assert_eq!(assign(&present, &PersonId("next".into())).index, 2);
    }
}
