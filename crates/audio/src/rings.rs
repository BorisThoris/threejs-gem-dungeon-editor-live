//! What a piece of something rings at, worked out from its own grains (`gem_core::bulk`). It bends like a bar that is as thick,
//! as heavy and as stiff in every slice as the piece is there: a plank with a notch in it is lower than a whole one, a short one
//! higher, one with iron on its ends lower again. No thing has a table of overtones here.

use crate::voice::{PARTS, Partial};
use gem_core::bulk::{Bulk, CUTS};
use gem_matter::Stuff;
use std::sync::OnceLock;

/// A piece as the ear has it: made where the world is, played where there is no time to work anything out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Form {
    /// Hz of the lowest that can be heard of it, and all of them against that: ratio, loudness, length.
    pub f: f32, pub parts: [Partial; PARTS],
    /// How many times it swings by itself before it is down to a third.
    pub own: f32,
    /// How big it is for the ear (`touch::size`), and what it weighs, in grains of stone.
    pub size: f32, pub weighs: f32,
    /// What it is of, most of it first, and what share of it each is.
    pub of: [(Stuff, f32); 3],
}

/// Free at both ends: how often a bar swings along its length, for each way it can bend.
const BENDS: [f64; 6] = [4.730_041, 7.853_205, 10.995_608, 14.137_165, 17.278_76, 20.420_352];
/// The piece that every stuff's note is told of: an arm long and two grains thick.
const ARM: (f32, f32) = (0.9, 2. * gem_matter::GRAIN);
/// Below this nothing comes out of a small speaker, and above that little is left of what it is of.
const HEARD: (f32, f32) = (55., 7500.);
/// Tiles a second, in air. What is smaller than the wave it makes hardly moves the air.
const AIR: f32 = 343.;
/// How much more is lost at each swing when all that holds it is soft.
const HELD: f32 = 0.05;
/// How much slower a bar shears than it is stretched.
const SHEARS: f32 = 0.55;

/// How far it swings at `x`, 0 to 1 along it, and how sharply it is bent there.
fn swings(b: f64, x: f64) -> (f64, f64) {
    let s = (b.cosh() - b.cos()) / (b.sinh() - b.sin());
    let (a, c) = ((b * x).cosh() - s * (b * x).sinh(), (b * x).cos() - s * (b * x).sin());
    (a + c, a - c)
}
/// Those at the middle of every slice, squared.
fn slices() -> &'static [[(f32, f32); CUTS]; BENDS.len()] {
    static ALL: OnceLock<[[(f32, f32); CUTS]; BENDS.len()]> = OnceLock::new();
    ALL.get_or_init(|| BENDS.map(|b| std::array::from_fn(|k| { let (y, c) = swings(b, (k as f64 + 0.5) / CUTS as f64); ((y * y) as f32, (c * c) as f32) })))
}
/// The same for a bar that is the same all along: what the arm of any stuff comes to, against its own note.
fn arm() -> f32 { (BENDS[0] * BENDS[0]) as f32 * ARM.1 / 12f32.sqrt() / (ARM.0 * ARM.0) }

pub fn form(b: &Bulk) -> Form {
    let [long, wide, thick] = b.size.map(|s| s.max(0.01));
    let stone = gem_core::tuning::bulk::STONE;
    // How quick a sound is in it: the note of an arm of it, and with that its speed.
    let note = { let (mut sum, mut all) = (0., 0.); for (s, share) in b.of { let (r, w) = (s.ring(), s.heft() * share); sum += w * r.pitch * r.pitch; all += w; } (sum / f32::max(all, 1e-6)).sqrt() };
    let speed = note * ARM.0 * ARM.0 / (1.028 * ARM.1);
    // Every way it can swing: Hz, loudness, and how much sooner it is over than the first.
    let mut all = [(0f32, 0f32); 17];
    let mut n = 0;
    let mut add = |f: f32, loud: f32| if f.is_finite() && f > 0. { all[n] = (f, loud); n += 1; };
    let x = b.at.clamp(0.02, 0.98) as f64;
    for (i, (w, at)) in BENDS.iter().zip(slices()).enumerate() {
        let swing = (swings(*w, x).0.abs() * 0.5) as f32;
        let (mut moved, mut flat, mut edge) = (0., 0., 0.);
        for (c, (y, bent)) in b.cuts.iter().zip(at) { moved += c.weighs * y; flat += c.flat * bent; edge += c.edge * bent; }
        if moved <= 0. { continue; }
        // What is short and thick does not bend, it shears.
        let shear = (i + 1) as f32 * SHEARS * speed / (2. * long);
        let hz = |stiff: f32| { let f = stone * (BENDS[i] * BENDS[i]) as f32 * (stiff / moved).sqrt() / (long * long) / arm(); 1. / (1. / (f * f) + 1. / (shear * shear)).sqrt() };
        add(hz(flat), swing);
        // Nobody strikes it only from above.
        if i < 4 && wide > thick * 1.15 { add(hz(edge), 0.45 * swing); }
    }
    // Twisted, which is loudest off the middle; pressed together; and a block across itself.
    let twist = SHEARS * speed / (2. * long) * (2. * thick / wide).min(0.92);
    for k in 1..=3 { add(twist * k as f32, 0.4 * (std::f32::consts::PI * k as f32 * x as f32).cos().abs()); }
    add(speed / (2. * long), 0.3);
    if long < 3. * wide { add(SHEARS * speed / (2. * wide), 0.45); }
    let all = &mut all[..n];
    // What it moves of the air, and what an ear hears of that.
    for (f, loud) in all.iter_mut() {
        let k = *f * (long * wide).sqrt() * 3. / AIR;
        *loud *= if *f < HEARD.0 || *f > 16000. { 0. } else { 0.12 + 0.88 * k * k / (1. + k * k) };
    }
    // A chip is all over what can be heard: it only clicks.
    if all.iter().all(|m| m.1 <= 0.) { let f = all.iter().map(|m| m.0).fold(f32::MAX, f32::min).clamp(HEARD.0, HEARD.1); for (i, m) in all.iter_mut().enumerate() { *m = (f * (1. + 0.47 * i as f32), 0.8f32.powi(i as i32)); } }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let kept = &mut all[..PARTS.min(n)];
    kept.sort_by(|a, b| a.0.total_cmp(&b.0));
    let top = kept.iter().fold(1e-6, |a, m| f32::max(a, m.1));
    let first = kept.iter().find(|m| m.1 > 0.).map_or(note, |m| m.0);
    let f = first.clamp(HEARD.0, HEARD.1);
    let mut parts = [(0., 0., 1.); PARTS];
    for (p, m) in parts.iter_mut().zip(kept.iter()) { *p = (m.0 / first, m.1 / top, (first / m.0).min(1.)); }
    Form { f, parts, own: 1. / (b.loses + HELD * b.held).max(1e-4), size: crate::touch::size((long * wide.max(long * 0.35)).sqrt()), weighs: b.weighs, of: b.of }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::bulk::Cut;

    const G: f32 = gem_matter::GRAIN;
    fn bar(of: Stuff, long: f32) -> Bulk { Bulk { at: 0.05, ..Bulk::block(of, [long, 5. * G, 2. * G]) } }

    #[test]
    fn a_bar_rings_where_a_bar_does() {
        // Iron, an arm long: its own note, and then the overtones that free bars have.
        let f = form(&Bulk { at: 0.01, ..Bulk::block(Stuff::Iron, [0.9, 2. * G, 2. * G]) });
        assert!((f.f / Stuff::Iron.ring().pitch - 1.).abs() < 0.06, "{}", f.f);
        for r in [2.76, 5.4] { assert!(f.parts.iter().any(|p| p.1 > 0. && (p.0 / r - 1.).abs() < 0.12), "{r}: {:?}", f.parts); }
        assert!(f.own > 300., "{}", f.own);
    }

    #[test]
    fn half_as_long_is_far_higher_and_a_notch_makes_it_lower() {
        for s in [Stuff::Wood, Stuff::Stone, Stuff::Iron, Stuff::Bone] {
            let (whole, half) = (form(&bar(s, 1.)), form(&bar(s, 0.5)));
            assert!(half.f > whole.f * 2.5, "{s:?}: {} and {}", whole.f, half.f);
            let mut notched = bar(s, 1.);
            for c in &mut notched.cuts[4..6] { *c = Cut { weighs: c.weighs * 0.5, flat: c.flat * 0.12, edge: c.edge * 0.12 }; }
            let n = form(&notched);
            assert!(n.f < whole.f * 0.88, "{s:?}: {} whole and {} notched", whole.f, n.f);
        }
    }

    #[test]
    fn where_it_is_met_picks_what_is_heard() {
        // In its very middle a bar cannot swing the way that has its still place there.
        let of = |at: f32| form(&Bulk { at, ..bar(Stuff::Iron, 0.9) });
        let second = |f: Form| f.parts.iter().filter(|p| (p.0 / 2.72 - 1.).abs() < 0.08).map(|p| p.1).fold(0., f32::max);
        assert!(second(of(0.02)) > 5. * second(of(0.5)), "{} {}", second(of(0.02)), second(of(0.5)));
    }

    #[test]
    fn every_figure_has_a_form_of_its_own() {
        let mut said = std::collections::BTreeSet::new();
        for f in gem_matter::Figure::ALL { if let Some(b) = Bulk::whole(*f) {
            let r = form(&b);
            assert!(r.f.is_finite() && r.parts.iter().all(|p| p.0.is_finite() && p.1.is_finite() && p.2 > 0.) && r.parts.iter().any(|p| p.1 > 0.5) && r.own > 1., "{f:?} {r:?}");
            said.insert((r.f * 10.) as u32);
        } }
        assert!(said.len() > 60, "{}", said.len());
    }
}
