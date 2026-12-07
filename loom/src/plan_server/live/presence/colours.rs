use std::cmp::Reverse;
use std::sync::LazyLock;

pub use crate::plan_server::wire::live_presence::Colour;

/// Hues are degrees on the OKLCH colour wheel.
const HUES: u16 = 360;
const L_STEPS: u8 = 3;
const C_STEPS: u8 = 2;
/// Claude's reserved colour (orange). People never take a colour within `MIN_DISTANCE` of it.
pub const CLAUDE: Colour = Colour::at_default(41);
/// At the default lightness and chroma, 30 degrees is the smallest hue step that still reads as
/// another colour (red against orange). `MIN_DISTANCE` is that step in colour distance; the hue
/// step itself only anchors it in tests.
#[cfg(test)]
pub const MIN_HUE_DISTANCE: u16 = 30;
/// The distance between two default-step colours `MIN_HUE_DISTANCE` apart:
/// 2 * 0.135 * sin(15 degrees), in millionths. `colours_tests` pins it to `distance`.
pub const MIN_DISTANCE: u32 = 69_881;
/// Nominal OKLab lightness spacing between lightness steps. The web themes space them 0.07 apart
/// (light: 0.38/0.45/0.52) and 0.10 apart (dark: 0.66/0.76/0.86). The narrower spacing governs,
/// less 0.001: at exactly 0.07 a same-hue, same-chroma pair one step apart would clear
/// `MIN_DISTANCE` (0.06988) by a hair, yet sRGB clipping only ever shrinks the real distance, so
/// such a pair has to count as a clash. Only the spacing matters to `distance`; the offset
/// cancels. Revisit if the web tokens change spacing.
const L_SPACING: f64 = 0.069;
const REF_L: [f64; L_STEPS as usize] = [0.0, L_SPACING, 2.0 * L_SPACING];
/// Nominal OKLab chroma per chroma step: the web's 0.08 and 0.14 (light) or 0.13 (dark).
///
/// The reference points are not clipped to the sRGB gamut. At the higher chroma step and at the
/// lightness extremes many hues fall outside it and render closer to grey, so the colours really
/// are nearer each other than `distance` says. `MIN_DISTANCE` is a model threshold, not a
/// measurement; `live-colour-contrast.test.ts` checks legibility on the real, clipped colours.
const REF_C: [f64; C_STEPS as usize] = [0.08, 0.135];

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

/// Whole-degree hue differences the table covers: 0 to 180, the farthest two hues can be apart.
const HUE_DIFFS: usize = 181;
const STEP_PAIRS: usize = (L_STEPS * C_STEPS) as usize * (L_STEPS * C_STEPS) as usize;

/// The position of a colour pair in `TABLE`: the hue difference, then each colour's lightness and
/// chroma step.
fn table_index(a: Colour, b: Colour) -> usize {
    let step =
        |colour: Colour| usize::from(colour.l) * usize::from(C_STEPS) + usize::from(colour.c);
    let steps = usize::from(L_STEPS) * usize::from(C_STEPS);
    usize::from(hue_distance(a.hue, b.hue)) * STEP_PAIRS + step(a) * steps + step(b)
}

/// Euclidean OKLab deltaE between the reference points of two steps, in millionths. With
/// a = C cos h and b = C sin h, dE^2 = dL^2 + C1^2 + C2^2 - 2 C1 C2 cos(dh).
fn oklab_distance(dh: usize, (l1, c1): (usize, usize), (l2, c2): (usize, usize)) -> u32 {
    let (c1, c2) = (REF_C[c1], REF_C[c2]);
    let cos = (dh as f64).to_radians().cos();
    let squared = (REF_L[l1] - REF_L[l2]).powi(2) + c1 * c1 + c2 * c2 - 2.0 * c1 * c2 * cos;
    (squared.max(0.0).sqrt() * 1e6).round() as u32
}

/// `oklab_distance` for every hue difference and pair of steps, in `table_index` order. It is
/// built once, so a search runs no `cos` or `sqrt`. Rounding to millionths already keeps a libm
/// that differs in the last bit from changing an entry, so the table makes that concern moot.
static TABLE: LazyLock<Vec<u32>> = LazyLock::new(|| {
    let steps: Vec<(usize, usize)> = (0..usize::from(L_STEPS))
        .flat_map(|l| (0..usize::from(C_STEPS)).map(move |c| (l, c)))
        .collect();
    let mut table = Vec::with_capacity(HUE_DIFFS * STEP_PAIRS);
    for dh in 0..HUE_DIFFS {
        for first in &steps {
            for second in &steps {
                table.push(oklab_distance(dh, *first, *second));
            }
        }
    }
    table
});

/// The distance between two colours: Euclidean OKLab deltaE between the reference points of their
/// steps, in millionths, by table lookup. The hue enters as the whole-degree `hue_distance`, and
/// the integer result makes comparisons and ties exact.
pub fn distance(a: Colour, b: Colour) -> u32 {
    TABLE[table_index(a, b)]
}

/// The distance from `colour` to the nearest of `present` and Claude, or `None` as soon as one of
/// them is nearer than `floor`.
fn gap_from(colour: Colour, present: &[Colour], floor: u32) -> Option<u32> {
    let mut nearest = u32::MAX;
    for taken in present.iter().chain([&CLAUDE]) {
        nearest = nearest.min(distance(colour, *taken));
        if nearest < floor {
            return None;
        }
    }
    Some(nearest)
}

/// The distance from `colour` to the nearest of `present` and Claude.
fn gap(colour: Colour, present: &[Colour]) -> u32 {
    gap_from(colour, present, 0).unwrap_or(u32::MAX)
}

/// Every colour on the grid of hues, lightness steps and chroma steps.
fn grid() -> impl Iterator<Item = Colour> {
    (0..HUES).flat_map(|hue| {
        (0..L_STEPS).flat_map(move |l| (0..C_STEPS).map(move |c| Colour { hue, l, c }))
    })
}

/// What a candidate is ranked by: its gap, then nearness to the hashed colour, then the order.
type SearchKey = (u32, Reverse<u32>, Reverse<(u16, u8, u8)>);

/// The colour for `name` among the people `present` on the feature.
///
/// It is the default-step colour the name hashes to when that is `MIN_DISTANCE` clear of everyone
/// present and of Claude. Otherwise it is the grid colour farthest from its nearest neighbour,
/// with no cap on that distance. Ties go to the colour nearest the hashed one, then the lower
/// hue, the lower lightness step and the lower chroma step.
pub fn assign(present: &[Colour], name: &str) -> Colour {
    let hashed = Colour::at_default(hue_of(name));
    if gap(hashed, present) >= MIN_DISTANCE {
        return hashed;
    }
    let mut best: Option<(SearchKey, Colour)> = None;
    for colour in grid() {
        // A colour nearer a neighbour than the best so far cannot win: skip it unfinished.
        let floor = best.as_ref().map_or(0, |(key, _)| key.0);
        let Some(nearest) = gap_from(colour, present, floor) else {
            continue;
        };
        let key = (
            nearest,
            Reverse(distance(colour, hashed)),
            Reverse((colour.hue, colour.l, colour.c)),
        );
        if best.as_ref().is_none_or(|(top, _)| key > *top) {
            best = Some((key, colour));
        }
    }
    best.map_or(hashed, |(_, colour)| colour)
}

/// The CSS colour of `colour`, as the web's `hueColour` writes it.
pub fn css(colour: Colour) -> String {
    format!(
        "oklch(var(--live-l-{}) var(--live-c-{}) {})",
        colour.l, colour.c, colour.hue
    )
}

/// `css` at 25% over a transparent background, for selection highlights.
pub fn css_tint(colour: Colour) -> String {
    format!("color-mix(in oklch, {} 25%, transparent)", css(colour))
}

#[cfg(test)]
#[path = "colours_tests.rs"]
mod tests;
