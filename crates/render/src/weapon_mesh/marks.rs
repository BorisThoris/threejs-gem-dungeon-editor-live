//! What the world has left on the first-person arm: blood, soot and rime, from the grains of the same limb. A limb that is
//! something else by now looks it. Nothing here has a color of its own: the grains and `gem_matter::looks` say them all.

use super::{Vertex, spot::Spot};
use gem_core::ether::Body;
use gem_matter::looks::{State, shown};
use gem_matter::{Act, Figure, Stuff, V, Zone, plan, pose};
use std::f32::consts::TAU;

/// Squares from the fingertips to the wrist, and from there to the elbow and the shoulder; and how many go round.
const LONG: [usize; 3] = [7, 12, 12];
const ROUND: usize = 14;
const PLACES: usize = (LONG[0] + LONG[1] + LONG[2]) * ROUND;
/// What a mesh has as 1 is this bright on a grain.
const FULL: f32 = 235.;
/// So much of what has run over a place is seen, and the rest is what is under it: `gem_core::gear::bloody` has the same.
const WETS: f32 = 0.8;

/// The grain nearest the middle of a square, if there is anything to see on it.
#[derive(Clone, Copy)]
struct Mark { stuff: Stuff, lies: Lies, state: State, at: V, i: usize }
#[derive(Clone, Copy)]
enum Lies { Nothing, /// This has run over it.
    Wet([f32; 3]), /// It is all of another stuff, in this color.
    Other([f32; 3]) }

pub(super) struct Marks { on: Vec<Option<Mark>>, any: bool }

impl Marks {
    /// `limb`: one arm of the player as `gem_core::seen::limb_of` has it, in the same near view.
    pub(super) fn of(limb: &Body) -> Marks {
        let slots = &plan(Figure::OwnLimbs).slots;
        let mut on = vec![None; PLACES];
        let marked = |i: usize| { let (s, g) = (&slots[i], &limb.skin[i]); g.held && (g.stuff != s.stuff || g.rgb != s.rgb || limb.state(i) != State::default()) };
        if !(0..slots.len()).any(marked) { return Marks { on, any: false }; }
        let places = places(limb);
        for (k, to) in on.iter_mut().enumerate() {
            let (part, middle) = middle(k);
            let off = |s: Spot| {
                let by = s.round - middle.round;
                (((s.along - middle.along) * LONG[part] as f32).powi(2)) + ((by - by.round()) * ROUND as f32).powi(2)
            };
            let Some(&(i, _)) = places[part].iter().min_by(|a, b| off(a.1).total_cmp(&off(b.1))) else { continue; };
            let (s, g) = (&slots[i], &limb.skin[i]);
            let rgb = g.rgb.map(f32::from);
            let lies = if g.stuff != s.stuff { Lies::Other(rgb) }
                else if g.rgb != s.rgb { Lies::Wet(std::array::from_fn(|c| (rgb[c] - f32::from(s.rgb[c]) * (1. - WETS)) / WETS)) }
                else { Lies::Nothing };
            *to = marked(i).then(|| Mark { stuff: g.stuff, lies, state: limb.state(i), at: s.at, i });
        }
        Marks { on, any: true }
    }

    /// The color and gloss of a vertex with what lies on it there.
    pub(super) fn stain(&self, at: Spot, finish: [f32; 4]) -> [f32; 4] {
        let Some(m) = self.any.then(|| self.on[square(at)]).flatten() else { return finish; };
        let [r, g, b, mut gloss] = finish;
        let mut rgb = [r, g, b].map(|c| c * FULL);
        match m.lies {
            Lies::Nothing => {}
            Lies::Wet(by) => {
                rgb = std::array::from_fn(|c| rgb[c] + (by[c] - rgb[c]) * WETS);
                gloss = gloss.max(shine(Stuff::Blood.row().gloss) * WETS);
            }
            Lies::Other(by) => (rgb, gloss) = (by, shine(m.stuff.row().gloss)),
        }
        if m.state != State::default() {
            let (seen, glaze) = shown(m.stuff, rgb.map(|c| c.clamp(0., 255.) as u8), &m.state, m.at, m.i);
            rgb = seen.map(f32::from);
            // Soot is matt, whatever is under it.
            gloss = (gloss * (1. - f32::from(m.state.stain.char) / 255.)).max(shine(glaze));
        }
        let [r, g, b] = rgb.map(|c| c / FULL);
        [r, g, b, gloss]
    }

    /// Puts the marks on a mesh face by face, so that they lie in steps as they do on the grains. `n` vertices share a face, and
    /// `at` says where each of them lies.
    pub(super) fn lay(&self, mesh: &mut [Vertex], n: usize, at: impl Fn(usize) -> Spot) {
        if !self.any { return; }
        for (k, face) in mesh.chunks_mut(n).enumerate() {
            let first = at(k * n);
            let (along, round) = (0..face.len()).map(|i| at(k * n + i)).fold((0., 0.), |sum, s| {
                // The short way round from the first of them.
                let by = s.round - first.round;
                (sum.0 + s.along, sum.1 + by - by.round())
            });
            let share = 1. / face.len() as f32;
            let middle = Spot { along: along * share, round: first.round + round * share };
            for v in face { v.color = self.stain(middle, v.color); }
        }
    }
}

fn shine(gloss: u8) -> f32 { f32::from(gloss) / 15. }

/// Which square a place is in.
fn square(s: Spot) -> usize {
    let part = (s.along.max(0.) as usize).min(2);
    let row = ((s.along - part as f32).clamp(0., 0.9999) * LONG[part] as f32) as usize;
    let before: usize = LONG[..part].iter().sum();
    (before + row) * ROUND + (s.round.rem_euclid(1.) * ROUND as f32) as usize % ROUND
}
/// The middle of a square, and whether that is on the hand, the forearm or the upper arm.
fn middle(k: usize) -> (usize, Spot) {
    let (mut row, mut part) = (k / ROUND, 0);
    while row >= LONG[part] { row -= LONG[part]; part += 1; }
    (part, Spot { along: part as f32 + (row as f32 + 0.5) / LONG[part] as f32, round: ((k % ROUND) as f32 + 0.5) / ROUND as f32 })
}

/// Where the grains on the outside of an arm lie: on the hand, the forearm and the upper arm.
fn places(limb: &Body) -> [Vec<(usize, Spot)>; 3] {
    let slots = &plan(Figure::OwnLimbs).slots;
    let of: Vec<usize> = (0..slots.len()).filter(|&i| matches!(slots[i].zone, Zone::ArmL | Zone::ArmR) && !slots[i].core && limb.skin[i].held).collect();
    let mut ids: Vec<u16> = of.iter().map(|&i| slots[i].part).collect();
    ids.sort_unstable();
    ids.dedup();
    // The upper sleeve, the lower one and the hand, as `Sleeve::of` has them.
    let [upper, lower, hand] = ids[..] else { return Default::default(); };
    let mut parts = vec![];
    pose(Figure::OwnLimbs, Act::Idle, 0., &mut parts);
    let out = V(0., if slots[of[0]].zone == Zone::ArmL { -1. } else { 1. }, 0.);
    let on = |id: u16| of.iter().copied().filter(move |&i| slots[i].part == id);
    // The arm of the blueprint is folded double and the forearm lies within the upper arm but for the elbow, so the grains round
    // both are in one place. Half a turn further on, or the marks would be the same on either side of the elbow.
    let folded = on(lower).count() * 3 < on(upper).count();
    [(hand, 0., 0.), (if folded { upper } else { lower }, 1., 0.), (upper, 2., 0.5)].map(|(id, from, turned)| {
        let turn = parts[id as usize].turn;
        // The hand goes on the way its forearm came.
        let mut down = turn.back(parts[if id == hand { lower } else { id } as usize].turn.2.norm()).norm();
        let back = turn.back(out);
        let back = (back - down * back.dot(down)).norm();
        if folded && from == 1. { down = down * -1.; }
        let side = back.cross(down);
        let (low, high) = on(id).map(|i| slots[i].at.dot(down)).fold((f32::INFINITY, f32::NEG_INFINITY), |e, z| (e.0.min(z), e.1.max(z)));
        on(id).map(|i| {
            let at = slots[i].at;
            let round = at.dot(side).atan2(at.dot(back)) / TAU + turned;
            (i, Spot { along: from + ((high - at.dot(down)) / (high - low).max(0.001)).min(0.9999), round: round.rem_euclid(1.) })
        }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{World, seen, wounds::Ail};
    use gem_matter::moves;

    const CLOTH: [f32; 4] = [0.5, 0.4, 0.35, 0.14];

    fn arm(wounds: &[(Ail, f32)], zone: Zone) -> Marks {
        let mut w = World::lab(5);
        for (a, much) in wounds { w.lab_wound(*a, *much); }
        let _view = moves::near_view(seen::figure(w.delver));
        Marks::of(&seen::limb_of(w.delver, &w.player, 0, zone))
    }
    fn spots() -> impl Iterator<Item = Spot> {
        (0..90).flat_map(|i| (0..40).map(move |j| Spot { along: (i as f32 + 0.5) / 30., round: (j as f32 + 0.5) / 40. }))
    }
    fn light(c: [f32; 4]) -> f32 { c[0] + c[1] + c[2] }

    #[test]
    fn what_lies_on_the_arm_grows_with_the_wound_and_never_covers_it_at_first() {
        for zone in [Zone::ArmL, Zone::ArmR] { for a in [Ail::Bleed, Ail::Burn, Ail::Chill] {
            let mut was = vec![false; 90 * 40];
            let mut shares = vec![];
            for eighths in 0..=8 {
                let marks = arm(&[(a, eighths as f32 / 8.)], zone);
                let now: Vec<bool> = spots().map(|s| marks.stain(s, CLOTH) != CLOTH).collect();
                assert!(was.iter().zip(&now).all(|(was, now)| *now || !was), "{zone:?} {a:?}: a mark goes at {eighths} eighths");
                shares.push(now.iter().filter(|n| **n).count() as f32 / now.len() as f32);
                was = now;
            }
            println!("{zone:?} {a:?} {shares:.2?}");
            assert_eq!(shares[0], 0.);
            assert!(shares[1] < 0.2 && shares[3] > 0., "{zone:?} {a:?}: {shares:?}");
            assert!(shares[8] > 0.2 && shares[8] < 0.9, "{zone:?} {a:?}: {shares:?}");
        } }
    }

    #[test]
    fn soot_is_black_and_matt_rime_is_pale_and_blood_is_dark_and_shines() {
        let on = |a| {
            let marks = arm(&[(a, 1.)], Zone::ArmR);
            let all: Vec<[f32; 4]> = spots().map(|s| marks.stain(s, CLOTH)).filter(|c| *c != CLOTH).collect();
            let n = all.len() as f32;
            all.iter().fold([0.; 4], |sum, c| std::array::from_fn(|k| sum[k] + c[k] / n))
        };
        let [soot, rime, blood] = [Ail::Burn, Ail::Chill, Ail::Bleed].map(on);
        assert!(light(soot) < light(CLOTH) * 0.6 && soot[3] < CLOTH[3] * 0.5, "{soot:?}");
        assert!(light(rime) > light(CLOTH) * 1.1 && rime[2] > rime[0], "{rime:?}");
        assert!(light(blood) < light(CLOTH) * 0.8 && blood[0] > blood[1] * 2. && blood[3] > CLOTH[3], "{blood:?}");
    }

    #[test]
    fn an_arm_of_iron_looks_it() {
        let mut w = World::lab(5);
        w.lab_limb(gem_core::limbs::Place::Hands, Stuff::Iron, 1.);
        let _view = moves::near_view(seen::figure(w.delver));
        let of = |zone| Marks::of(&seen::limb_of(w.delver, &w.player, 0, zone));
        let (left, right) = (of(Zone::ArmL), of(Zone::ArmR));
        assert!(spots().filter(|s| left.stain(*s, CLOTH)[3] == shine(Stuff::Iron.row().gloss)).count() > 90 * 40 * 9 / 10);
        assert!(spots().all(|s| right.stain(s, CLOTH) == CLOTH));
    }

    /// Every face has one color, so a mark ends at an edge.
    #[test]
    fn marks_lie_in_steps() {
        let marks = arm(&[(Ail::Burn, 1.)], Zone::ArmL);
        let mut mesh = vec![Vertex { at: [0.; 3], normal: [0., 0., 1.], local: [0.; 3], color: CLOTH, depth: 1. }; 3000];
        marks.lay(&mut mesh, 6, |v| Spot { along: (v / 6) as f32 / 170. + (v % 2) as f32 * 0.02, round: 0.97 + (v % 3) as f32 * 0.03 });
        assert!(mesh.chunks(6).all(|f| f.iter().all(|v| v.color == f[0].color)));
        assert!(mesh.iter().any(|v| v.color != CLOTH) && mesh.iter().any(|v| v.color == CLOTH));
    }
}
