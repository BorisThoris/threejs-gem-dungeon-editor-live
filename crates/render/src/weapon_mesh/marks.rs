//! What the world has left on the first-person arm: blood, soot and rime, from the grains of the same limb. A limb that is
//! something else by now looks it. Nothing here has a color of its own: the grains and `gem_matter::looks` say them all.

use super::{Vertex, array, spot::Spot, vector};
use gem_core::ether::Body;
use gem_matter::looks::{State, shown};
use gem_matter::{Act, Figure, Stuff, V, Zone, plan, pose, smooth};
use std::cell::RefCell;
use std::f32::consts::TAU;

/// Squares from the fingertips to the wrist, and from there to the elbow and the shoulder; and how many go round.
const LONG: [usize; 3] = [7, 12, 12];
const ROUND: usize = 14;
const ROWS: usize = LONG[0] + LONG[1] + LONG[2];
const PLACES: usize = ROWS * ROUND;
/// The cells a mark's edge is broken up in: so many for each length of the arm, and so many round it.
const CELLS: (usize, usize) = (34, 56);
/// How far that edge strays, as a share of a square.
const FRAYS: f32 = 0.8;
/// Beyond this the arm is out of the picture, and its faces stay whole.
const SEEN: f32 = 2.2;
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

/// `cells`: what is seen in each cell, with as much of the soot and rime as shows there. `cut`: how each mesh so far comes apart.
pub(super) struct Marks { on: Vec<Option<Mark>>, any: bool, cells: Vec<Option<Mark>>, cut: RefCell<Vec<(usize, Vec<Bit>)>> }
/// A small triangle: the face it is cut from, its corners as shares of that face's, and its color.
struct Bit { face: u32, corners: Option<[[f32; 3]; 3]>, colors: [[f32; 4]; 3] }

impl Marks {
    /// `limb`: one arm of the player as `gem_core::seen::limb_of` has it, in the same near view.
    pub(super) fn of(limb: &Body) -> Marks {
        let slots = &plan(Figure::OwnLimbs).slots;
        let mut on = vec![None; PLACES];
        let marked = |i: usize| { let (s, g) = (&slots[i], &limb.skin[i]); g.held && (g.stuff != s.stuff || g.rgb != s.rgb || limb.state(i) != State::default()) };
        if !(0..slots.len()).any(marked) { return Marks { on, any: false, cells: vec![], cut: RefCell::default() }; }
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
        Marks::seen(on)
    }

    fn seen(on: Vec<Option<Mark>>) -> Marks {
        let mut marks = Marks { on, any: true, cells: vec![], cut: RefCell::default() };
        marks.cells = (0..3 * CELLS.0 * CELLS.1).map(|k| {
            let at = Spot { along: ((k / CELLS.1) as f32 + 0.5) / CELLS.0 as f32, round: ((k % CELLS.1) as f32 + 0.5) / CELLS.1 as f32 };
            let (mut m, much) = marks.lying(at)?;
            // Soot thins out to its edge in steps. Rime is a crust of grains with the cloth between them, and it settles on the
            // upper side, which is between the back of the hand and the thumb.
            let up = 0.5 + 0.5 * (TAU * (at.round + 0.125)).cos();
            let crust = if grit(at, 1., 23) < 0.45 + 0.45 * up { (0.30 + 0.35 * up + 0.25 * grit(at, 2., 31)) * smooth(0.2, 1., much) } else { 0. };
            let lies = &mut m.state.stain;
            lies.char = (f32::from(lies.char) * (0.55 + 0.15 * (3. * smooth(0.3, 1., much)).round())) as u8;
            lies.rime = (f32::from(lies.rime) * crust) as u8;
            Some(m)
        }).collect();
        marks
    }

    /// What lies at a place, and how much of it there is, from none to 1. The edge of a mark is frayed.
    fn lying(&self, s: Spot) -> Option<(Mark, f32)> {
        let part = (s.along.max(0.) as usize).min(2);
        let row = LONG[..part].iter().sum::<usize>() as f32 + (s.along - part as f32).clamp(0., 1.) * LONG[part] as f32 - 0.5;
        let column = s.round.rem_euclid(1.) * ROUND as f32 - 0.5;
        let (mut much, mut most, mut nearest) = (0., 0., None);
        for (a, b) in [(0., 0.), (0., 1.), (1., 0.), (1., 1.)] {
            let (r, c) = (row.floor() + a, column.floor() + b);
            let near = (1. - (row - r).abs()) * (1. - (column - c).abs());
            let k = r.clamp(0., ROWS as f32 - 1.) as usize * ROUND + (c as i32).rem_euclid(ROUND as i32) as usize;
            let Some(mark) = self.on[k] else { continue; };
            much += near;
            if near > most { (most, nearest) = (near, Some(mark)); }
        }
        let edge = 0.5 + (grit(s, 3., 11) * 0.6 + grit(s, 1., 5) * 0.4 - 0.5) * FRAYS;
        nearest.filter(|_| much > edge).map(|m| (m, much))
    }

    /// The color and gloss of a place with what lies on it there.
    pub(super) fn stain(&self, at: Spot, finish: [f32; 4]) -> [f32; 4] {
        if !self.any { return finish; }
        let cell = ((at.along.max(0.) * CELLS.0 as f32) as usize).min(3 * CELLS.0 - 1) * CELLS.1 + (at.round.rem_euclid(1.) * CELLS.1 as f32) as usize % CELLS.1;
        let Some(m) = self.cells[cell] else { return finish; };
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

    /// Puts the marks on the triangles of `mesh` from `first` on. `at` says where each of their vertices lies on the arm at rest,
    /// counted from there. A triangle with a mark about it comes apart into small ones of one color each.
    /// `which` is one number for each mesh that is ever laid, whose places and colors at rest are always the same.
    pub(super) fn lay(&self, which: usize, mesh: &mut Vec<Vertex>, first: usize, at: impl Fn(usize) -> Spot) {
        if !self.any { return; }
        let whole = mesh.split_off(first);
        let mut cut = self.cut.borrow_mut();
        let k = cut.iter().position(|c| c.0 == which).unwrap_or_else(|| { cut.push((which, self.cut(&whole, at))); cut.len() - 1 });
        mesh.reserve(cut[k].1.len() * 3);
        for bit in &cut[k].1 {
            let face = &whole[bit.face as usize * 3..][..3];
            match bit.corners {
                None => mesh.extend((0..3).map(|i| Vertex { color: bit.colors[i], ..face[i] })),
                Some(w) => mesh.extend((0..3).map(|i| Vertex { color: bit.colors[i], ..between(face, w[i]) })),
            }
        }
    }

    fn cut(&self, whole: &[Vertex], at: impl Fn(usize) -> Spot) -> Vec<Bit> {
        let mut bits = vec![];
        for (k, face) in whole.chunks_exact(3).enumerate() {
            let on = [0, 1, 2].map(|i| at(k * 3 + i));
            // The short way round from the first of them.
            let on = on.map(|s| { let by = s.round - on[0].round; Spot { along: s.along, round: on[0].round + by - by.round() } });
            let own = [0, 1, 2].map(|i| face[i].color);
            if !self.any_about(&on) { bits.push(Bit { face: k as u32, corners: None, colors: own }); continue; }
            let mix = |w: [f32; 3]| Spot { along: (0..3).map(|i| on[i].along * w[i]).sum(), round: (0..3).map(|i| on[i].round * w[i]).sum() };
            let cells = |a: Spot, b: Spot| ((a.along - b.along) * CELLS.0 as f32).hypot((a.round - b.round) * CELLS.1 as f32);
            let long = cells(on[0], on[1]).max(cells(on[1], on[2])).max(cells(on[2], on[0]));
            // The hand is made of faces as small as the cells.
            let n = if on.iter().all(|s| s.along > SEEN) || on.iter().all(|s| s.along <= 1.) { 1 } else { (long * 0.65).ceil().clamp(1., 8.) as usize };
            let corner = |a: usize, b: usize| { let (a, b) = (a as f32 / n as f32, b as f32 / n as f32); [1. - a - b, a, b] };
            let from = bits.len();
            for a in 0..n { for b in 0..n - a {
                let mut small = |w: [[f32; 3]; 3]| {
                    let middle = mix(std::array::from_fn(|i| (w[0][i] + w[1][i] + w[2][i]) / 3.));
                    let colors = w.map(|w| self.stain(middle, std::array::from_fn(|c| (0..3).map(|i| own[i][c] * w[i]).sum())));
                    bits.push(Bit { face: k as u32, corners: Some(w), colors });
                };
                small([corner(a, b), corner(a + 1, b), corner(a, b + 1)]);
                if a + b + 1 < n { small([corner(a + 1, b), corner(a + 1, b + 1), corner(a, b + 1)]); }
            } }
            // Where they all came out the same, the whole face does.
            let color = bits[from].colors[0];
            if bits[from..].iter().flat_map(|b| b.colors).all(|c| c.iter().zip(color).all(|(a, b)| (a - b).abs() < 0.004)) {
                bits.truncate(from);
                bits.push(Bit { face: k as u32, corners: None, colors: [color; 3] });
            }
        }
        bits
    }

    /// Whether a mark may lie on a face with these corners.
    fn any_about(&self, on: &[Spot; 3]) -> bool {
        let row = |s: &Spot| (square(*s) / ROUND) as i32;
        let column = |s: &Spot| (s.round * ROUND as f32).floor() as i32;
        let ends = |of: &dyn Fn(&Spot) -> i32| { let v = on.each_ref().map(of); (v[0].min(v[1]).min(v[2]) - 1, v[0].max(v[1]).max(v[2]) + 1) };
        let ((low, high), (left, right)) = (ends(&row), ends(&column));
        (low.max(0)..=high.min(ROWS as i32 - 1)).any(|r| (left..=right).any(|c| self.on[r as usize * ROUND + c.rem_euclid(ROUND as i32) as usize].is_some()))
    }
}

/// A place on a triangle, by its share of each corner. A corner itself comes back as it was, or the faces beside it would part.
fn between(face: &[Vertex], w: [f32; 3]) -> Vertex {
    if let Some(i) = w.iter().position(|w| *w == 1.) { return face[i]; }
    let of = |get: fn(&Vertex) -> [f32; 3]| std::array::from_fn(|k| (0..3).map(|i| get(&face[i])[k] * w[i]).sum::<f32>());
    Vertex {
        at: of(|v| v.at), normal: array(vector(of(|v| v.normal)).norm()), local: of(|v| v.local), ..face[0]
    }
}

/// One number from 0 to 1 for each cell on the arm, `wide` times as large as the least. It is always the same there.
fn grit(s: Spot, wide: f32, salt: u32) -> f32 {
    let round = (CELLS.1 as f32 / wide).round();
    let (a, b) = ((s.along * CELLS.0 as f32 / wide).floor() as i32 as u32, (s.round.rem_euclid(1.) * round) as u32 % round as u32);
    let mut h = (a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b)).wrapping_add(salt.wrapping_mul(0xc2b2_ae35));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.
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
        assert!(light(rime) > light(CLOTH) * 1.1 && rime[2] / rime[0] > CLOTH[2] / CLOTH[0] * 1.15, "{rime:?}");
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

    /// A sleeve of large faces, flat, as a mesh and as the places on it.
    fn sleeve() -> (Vec<Vertex>, Vec<Spot>) {
        let on: Vec<Spot> = (0..8 * 12).flat_map(|k| [(0, 0), (0, 1), (1, 1), (0, 0), (1, 1), (1, 0)]
            .map(|(a, b)| Spot { along: 1. + (k / 12 + a) as f32 / 8., round: (k % 12 + b) as f32 / 12. })).collect();
        (on.iter().map(|s| Vertex { at: [s.along, s.round, 0.], normal: [0., 0., 1.], local: [0.; 3], color: CLOTH, depth: 1. }).collect(), on)
    }

    #[test]
    fn a_mark_ends_in_small_steps_and_leaves_no_gap_in_the_sleeve() {
        let area = |m: &[Vertex]| m.chunks(3).map(|t| (vector(t[1].at) - vector(t[0].at)).cross(vector(t[2].at) - vector(t[0].at)).len() * 0.5).sum::<f32>();
        let same = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        for a in [Ail::Bleed, Ail::Burn, Ail::Chill] {
            let (mut mesh, on) = sleeve();
            let whole = area(&mesh);
            let marks = arm(&[(a, 1.)], Zone::ArmL);
            marks.lay(0, &mut mesh, 0, |i| on[i]);
            let once: Vec<_> = mesh.iter().map(|v| (v.at, v.color)).collect();
            let (mut again, _) = sleeve();
            marks.lay(0, &mut again, 0, |_| panic!("it is known by now"));
            assert!(again.iter().map(|v| (v.at, v.color)).eq(once));
            assert!((area(&mesh) - whole).abs() < whole * 1e-4);
            assert!(mesh.chunks(3).all(|t| same(t[0].color, t[1].color) && same(t[1].color, t[2].color)), "{a:?}");
            assert!(mesh.iter().any(|v| same(v.color, CLOTH)) && mesh.iter().any(|v| !same(v.color, CLOTH)), "{a:?}");
            assert!(mesh.len() < 15_000, "{a:?}: {} vertices", mesh.len());
        }
        let (mut mesh, on) = sleeve();
        arm(&[], Zone::ArmL).lay(0, &mut mesh, 0, |i| on[i]);
        assert_eq!(mesh.len(), on.len());
    }

    #[test]
    fn rime_lets_the_cloth_through_and_lies_thickest_on_the_upper_side() {
        // Rimed all over, so that only the crust itself is asked.
        let one = arm(&[(Ail::Chill, 1.)], Zone::ArmL);
        let mark = one.on.iter().flatten().next().copied();
        let all = Marks::seen(vec![mark; PLACES]);
        let share = |round: f32| spots().filter(|s| (s.round - round).abs() < 0.1).fold((0, 0), |(on, n), s| (on + usize::from(all.stain(s, CLOTH) != CLOTH), n + 1));
        let [(up, n), (down, m)] = [0.875, 0.375].map(share);
        assert!(up * 10 > n * 7 && up < n && down * 10 < m * 7 && down > 0, "{up} of {n} above, {down} of {m} below");
    }
}
