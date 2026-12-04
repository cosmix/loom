use crate::plan_server::hosted::identity::PersonId;

pub use crate::plan_server::wire::live_presence::Colour;

/// HSB of the light-theme colours with hue in degrees and saturation and brightness in [0, 1].
pub const PALETTE_HSB: [(f32, f32, f32); 24] = [
    (16.61, 0.68, 0.75),
    (339.6, 0.93, 0.49),
    (6.12, 0.86, 0.28),
    (17.87, 0.99, 0.39),
    (30.54, 0.88, 0.53),
    (51.71, 0.27, 0.51),
    (106.49, 0.83, 0.53),
    (129.74, 0.13, 0.43),
    (149.42, 0.48, 0.38),
    (164.77, 0.94, 0.26),
    (207.65, 0.87, 0.63),
    (234.96, 0.79, 0.64),
    (257.58, 0.98, 0.54),
    (235.64, 0.34, 0.69),
    (256.28, 0.72, 0.33),
    (252.41, 0.54, 0.46),
    (249.75, 0.41, 0.51),
    (288.91, 0.52, 0.32),
    (288.88, 0.22, 0.43),
    (304.48, 0.55, 0.22),
    (305.65, 0.35, 0.37),
    (302.64, 0.76, 0.65),
    (305.71, 0.33, 0.56),
    (332.46, 0.28, 0.65),
];

const PERSON_COLOURS: u8 = PALETTE_HSB.len() as u8 - 1;
pub const MIN_COLOUR_DISTANCE: f32 = 0.10;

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

pub fn assign(present: &[(PersonId, Colour)], newcomer: &PersonId) -> Colour {
    if present.len() < usize::from(PERSON_COLOURS) {
        let start = hash_index(newcomer) - 1;
        for offset in 0..PERSON_COLOURS {
            let colour = Colour {
                index: 1 + (start + offset) % PERSON_COLOURS,
            };
            if present
                .iter()
                .all(|(_, used)| distance(*used, colour) >= MIN_COLOUR_DISTANCE)
            {
                return colour;
            }
        }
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

    #[test]
    fn test_assign_wraps_to_first_person_colour() {
        let newcomer = (0..100)
            .map(|n| PersonId(format!("p{n}")))
            .find(|person| hash_index(person) == PERSON_COLOURS)
            .unwrap();
        let present = [(
            PersonId("other".into()),
            Colour {
                index: PERSON_COLOURS,
            },
        )];
        assert_eq!(assign(&present, &newcomer).index, 1);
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
