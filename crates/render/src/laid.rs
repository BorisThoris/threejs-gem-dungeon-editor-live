//! The walls as the card has them: a page of grains for each way of building and each depth (`gem_matter::lay`), one texel to a
//! grain. Made from the grains and from nothing else.

use gem_matter::lay::{Deep, LOOKS, Laid, Page, ROUND, Side, leaf, page, rough};

/// Where a grain of a wall is on its page: the topmost row is the first.
#[cfg(test)]
fn texel(along: f32, high: f32) -> (usize, usize) {
    let cell = |k: f32| (k * ROUND as f32 / 8.).floor() as i32;
    (cell(along).rem_euclid(ROUND) as usize, (ROUND - 1 - cell(high - gem_matter::lay::LOWEST).rem_euclid(ROUND)) as usize)
}
fn colour(g: &Laid) -> [u8; 4] { [g.rgb[0], g.rgb[1], g.rgb[2], 255] }
/// How many grains about one it is held against, and how much one grain of height counts there.
const ABOUT: usize = 4;
const COUNTS: f32 = 0.35;
/// Puts into the fourth number of each grain how far it stands out over those about it, 128 if it does not: what comes down on a wall
/// lies in what is hollow and hardly on what sticks out. `high` in grains.
fn heights(mut page: Vec<[u8; 4]>, high: &[f32]) -> Vec<[u8; 4]> {
    let n = page.len().isqrt();
    // The mean of a square is that of its rows' means.
    let mean = |of: &[f32], step: usize, line: usize| -> Vec<f32> {
        let mut out = vec![0.; of.len()];
        for l in 0..n {
            let at = |k: usize| of[l * line + k % n * step];
            let mut sum: f32 = (0..=2 * ABOUT).map(|k| at(n + k - ABOUT)).sum();
            for k in 0..n { out[l * line + k * step] = sum / (2 * ABOUT + 1) as f32; sum += at(k + 1 + ABOUT) - at(n + k - ABOUT); }
        }
        out
    };
    let about = mean(&mean(high, 1, n), n, 1);
    for ((p, h), a) in page.iter_mut().zip(high).zip(about) { p[3] = (128. + (h - a) * COUNTS * 128.).round().clamp(0., 255.) as u8; }
    page
}
/// How it leans, to the right and up; how the edge of a hole strays there; and what light it gives off.
fn shape(g: &Laid, u: i32, v: i32) -> [u8; 4] {
    let lean = |k: f32| ((k * 8.).round() * 16. + 128.).clamp(0., 255.) as u8;
    [lean(g.normal[0]), lean(g.normal[1]), ((rough(u, v) + 0.5) * 255.).round().clamp(0., 255.) as u8, (g.glow * 15.).round() as u8 * 17]
}
/// Layer `look + LOOKS * deep`. Faces and the breaks in them share the same coordinates.
pub fn layers(colours: bool) -> Vec<Vec<[u8; 4]>> {
    Deep::ALL.into_iter().flat_map(|deep| (0..LOOKS).map(move |look| texels(page(look, deep), colours))).collect()
}
pub(crate) fn texels(p: &Page, colours: bool) -> Vec<[u8; 4]> {
    let at = |i: i32| (i % ROUND, ROUND - 1 - i / ROUND);
    let all = (0..ROUND * ROUND).map(|i| { let (u, v) = at(i); let g = p.at(u, v); if colours { colour(g) } else { shape(g, u, v) } }).collect();
    if !colours { return all; }
    heights(all, &(0..ROUND * ROUND).map(|i| { let (u, v) = at(i); p.at(u, v).out / gem_matter::GRAIN }).collect::<Vec<_>>())
}
/// Paving of each look, then ceilings; and among what is not colours, what grows.
pub fn flats(colours: bool) -> Vec<Vec<[u8; 4]>> {
    [Side::Floor, Side::Ceiling].into_iter().flat_map(|side| (0..LOOKS).map(move |look| texels(leaf(side, look, Deep::Face), colours)))
        .chain((!colours).then(growth)).collect()
}
/// What grows on any of them, behind all those: how light a leaf is there and how high it lies, how round a cap, and whether a thread or a cap is there at all.
fn growth() -> Vec<[u8; 4]> { gem_matter::mat::page().iter().map(|g| [g.leaf, g.high, g.cap, if g.cap > 0 || g.thread { 255 } else { 0 }]).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::lay;

    /// The numbers the shader has of its own.
    #[test]
    fn the_shader_lays_walls_by_the_same_numbers() {
        let s = include_str!("shaders/level.wgsl");
        for (what, how) in [("LOWEST: f32", format!("= {:.1};", lay::LOWEST)), ("fn band_of", format!("grains >= {}.0), 2, grains >= {}.0), 3, grains >= {}.0)", Deep::FROM[1], Deep::FROM[2], Deep::FROM[3]))] {
            assert!(s.lines().any(|l| l.contains(what) && l.contains(&how)), "{what} {how}");
        }
        assert!(s.contains(&format!("* c.b * GRAINS), {}.0)", lay::BLOCK)), "how deep a hole may be");
        assert!(s.contains("let wall_uv = on_wall(at, out_, LOWEST);"));
        assert!(s.contains(&format!("const LOOKS: i32 = {LOOKS};")));
        assert!(s.contains("const MAT: i32 = 2 * LOOKS;"));
    }
    #[test]
    fn the_card_has_the_grain_that_lies_there() {
        let all = layers(true);
        for (a, k) in (0..400).map(|k| (k as f32 * 0.137 - 20., k)) { let look = k as usize % LOOKS; for d in [0, 3, 9, 30] {
            let high = (k * 7 % 90) as f32 * 0.0431 - 0.9;
            let (x, y) = texel(a, high);
            assert_eq!(all[look + LOOKS * Deep::at(d) as usize][y * ROUND as usize + x][..3], lay::wall(look, a, high, d).rgb, "{a} {high} {d}");
        } }
    }
    /// Texels of a flat run east and south from the corner of the world, as the shader looks them up.
    #[test]
    fn the_card_has_the_paving_that_lies_there() {
        let all = flats(true);
        let cell = |k: f32| (k * ROUND as f32 / 8.).floor() as i32;
        for k in 0..600 {
            let (x, y, look) = (k as f32 * 0.173 + 0.01, (k * 31 % 97) as f32 * 0.391 + 0.01, k as usize % LOOKS);
            for (s, side) in [Side::Floor, Side::Ceiling].into_iter().enumerate() {
                let i = cell(y).rem_euclid(ROUND) * ROUND + cell(x).rem_euclid(ROUND);
                assert_eq!(all[s * LOOKS + look][i as usize][..3], lay::flat(side, look, x, y, 0).rgb, "{side:?} {look} {x} {y}");
            }
        }
    }
}
