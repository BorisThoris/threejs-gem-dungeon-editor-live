//! What the world has left on the first-person arm: blood, soot and rime, from the grains of the same limb. A limb that is
//! something else by now looks it. Nothing here has a color of its own: the grains and `gem_matter::looks` say them all.

use super::{Vertex, spot::Spot, vector};
use gem_core::ether::Body;
use gem_matter::looks::{State, shown};
use gem_matter::{Act, Figure, Stuff, V, Zone, moves, plan, pose, smooth};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::OnceLock;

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
/// A face is cut no more often than this along an edge.
const MOST: usize = 8;
/// What a mesh has as 1 is this bright on a grain.
const FULL: f32 = 235.;
/// So much of what has run over a place is seen, and the rest is what is under it: `gem_core::gear::bloody` has the same.
const WETS: f32 = 0.8;

/// The grain nearest the middle of a square, if there is anything to see on it. `own`: what it is seen in without that.
#[derive(Clone, Copy, PartialEq)]
struct Mark { stuff: Stuff, lies: Lies, state: State, own: [u8; 3], at: V, i: usize }
#[derive(Clone, Copy, PartialEq)]
enum Lies { Nothing, /// This has run over it.
    Wet([f32; 3]), /// It is all of another stuff, in this color.
    Other([f32; 3]) }

/// What becomes of a color and a gloss under a mark: so much of them still shows, and this is added; and the gloss is at least so much.
#[derive(Clone, Copy, PartialEq)]
struct Coat { shows: [f32; 3], adds: [f32; 3], gloss: (f32, f32) }

/// `cells`: which of the coats lies on each cell, counted from 1. `laid`: what each mesh so far looks like with that on it.
#[derive(Default)]
pub(super) struct Marks { cells: Vec<u16>, coats: Vec<Coat>, laid: RefCell<Vec<(usize, Laid)>>, spare: RefCell<Vec<Vertex>> }
/// For each face, how often it is cut along an edge, and where its coats begin in `coats`.
struct Laid { faces: Vec<(u8, u32)>, coats: Vec<u16> }
/// The same mesh whatever lies on it: how often each face would be cut along an edge, and the cells of its small triangles.
struct Shape { faces: Vec<(u8, u32)>, cells: Vec<u16> }

/// A cell between four squares: how near each is, how much of a mark it takes to reach here, and how thick rime would lie.
struct Cell { about: [(u16, f32); 4], edge: f32, crust: f32 }

impl Marks {
    /// `limb`: one whole arm of the player as `gem_core::seen::limb_of` has it, in the same near view.
    pub(super) fn of(limb: &Body) -> Marks {
        let slots = &plan(Figure::OwnLimbs).slots;
        let marked = |i: usize| { let (s, g) = (&slots[i], &limb.skin[i]); g.held && (g.stuff != s.stuff || g.rgb != s.rgb || limb.state(i) != State::default()) };
        let Some(one) = (0..slots.len()).find(|&i| marked(i)) else { return Marks::default(); };
        let on: Vec<Option<Mark>> = nearest(slots[one].zone).iter().map(|&i| {
            let i = i.filter(|&i| marked(i))?;
            let (s, g) = (&slots[i], &limb.skin[i]);
            let rgb = g.rgb.map(f32::from);
            let lies = if g.stuff != s.stuff { Lies::Other(rgb) }
                else if g.rgb != s.rgb { Lies::Wet(std::array::from_fn(|c| (rgb[c] - f32::from(s.rgb[c]) * (1. - WETS)) / WETS)) }
                else { Lies::Nothing };
            Some(Mark { stuff: g.stuff, lies, state: limb.state(i), own: s.rgb, at: s.at, i })
        }).collect();
        Marks::seen(&on)
    }

    fn seen(on: &[Option<Mark>]) -> Marks {
        let mut coats: Vec<Coat> = vec![];
        let mut from: Vec<Mark> = vec![];
        let mut last = vec![0u16; CELLS.1];
        let cells = cells().iter().enumerate().map(|(k, cell)| {
            let (mut much, mut most, mut nearest) = (0., 0., None);
            for (k, near) in cell.about {
                let Some(mark) = &on[k as usize] else { continue; };
                much += near;
                if near > most { (most, nearest) = (near, Some(mark)); }
            }
            let coat = nearest.filter(|_| much > cell.edge).map_or(0, |m| {
                let mut m = *m;
                // Soot thins out to its edge in steps, and rime is a crust.
                let lies = &mut m.state.stain;
                lies.char = (f32::from(lies.char) * (0.55 + 0.15 * (3. * smooth(0.3, 1., much)).round())) as u8;
                lies.rime = (f32::from(lies.rime) * cell.crust * smooth(0.2, 1., much)) as u8;
                if m.lies == Lies::Nothing && m.state == State::default() { return 0; }
                // Its neighbors before it and under it are mostly the same.
                let before = if k % CELLS.1 == 0 { 0 } else { last[k % CELLS.1 - 1] };
                for near in [before, last[k % CELLS.1]] { if near > 0 && from[near as usize - 1] == m { return near; } }
                let coat = Coat::of(&m);
                from.push(m);
                coats.push(coat);
                coats.len() as u16
            });
            last[k % CELLS.1] = coat;
            coat
        }).collect();
        Marks { cells, coats, ..Marks::default() }
    }

    /// The color and gloss of a place with what lies on it there.
    #[cfg(test)]
    fn stain(&self, at: Spot, finish: [f32; 4]) -> [f32; 4] {
        match self.cells.get(cell(at)) { None | Some(0) => finish, Some(&k) => self.coats[k as usize - 1].on(finish) }
    }

    /// Puts the marks on the triangles of `mesh` from `first` on. `at` says where each of their vertices lies on the arm at rest,
    /// counted from there. A triangle on the edge of a mark comes apart into small ones of one color each.
    /// `which` is one number for each mesh and side that is ever laid, whose places at rest are always the same. With an `eye`,
    /// what is turned away from it is left out.
    pub(super) fn lay(&self, which: usize, mesh: &mut Vec<Vertex>, first: usize, eye: Option<V>, at: impl Fn(usize) -> Spot) {
        if self.coats.is_empty() || mesh.len() == first { return; }
        let faces = (mesh.len() - first) / 3;
        let mut all = self.laid.borrow_mut();
        let k = all.iter().position(|l| l.0 == which).unwrap_or_else(|| { all.push((which, self.laid(&shape(which, faces, at)))); all.len() - 1 });
        let laid = &all[k].1;
        assert_eq!(laid.faces.len(), faces, "mesh {which} was another one before");
        let coat = |v: Vertex, k: u16| if k == 0 { v } else { Vertex { color: self.coats[k as usize - 1].on(v.color), ..v } };
        // Whole faces move up in their own list, and the small ones wait beside it and go behind them.
        let mut cut = self.spare.borrow_mut();
        cut.clear();
        let mut to = first;
        let mut grid = [mesh[first]; (MOST + 1) * (MOST + 2) / 2];
        for (i, &(n, from)) in laid.faces.iter().enumerate() {
            let face = [0, 1, 2].map(|k| mesh[first + i * 3 + k]);
            if eye.is_some_and(|eye| turned_away(&face, eye)) { continue; }
            if n == 1 {
                let k = laid.coats[from as usize];
                mesh[to..to + 3].copy_from_slice(&face.map(|v| coat(v, k)));
                to += 3;
                continue;
            }
            let n = n as usize;
            // The corners stay as they were, or the faces beside them would part.
            grid[0] = face[0];
            for a in 0..=n { for b in 0..=n - a { if a + b > 0 { grid[place(n, a, b)] = if a == n { face[1] } else if b == n { face[2] } else { between(&face, n, a, b) }; } } }
            let coats = &laid.coats[from as usize..];
            small(n, |i, corners| cut.extend(corners.map(|(a, b)| coat(grid[place(n, a, b)], coats[i]))));
        }
        mesh.truncate(to);
        mesh.extend_from_slice(&cut);
    }

    /// Faces that are all under one coat stay whole.
    fn laid(&self, shape: &Shape) -> Laid {
        let mut laid = Laid { faces: Vec::with_capacity(shape.faces.len()), coats: Vec::with_capacity(shape.cells.len()) };
        for &(n, from) in &shape.faces {
            let cells = &shape.cells[from as usize..][..n as usize * n as usize];
            let to = laid.coats.len();
            laid.coats.extend(cells.iter().map(|&c| self.cells[c as usize]));
            let one = laid.coats[to];
            let n = if laid.coats[to + 1..].iter().all(|k| *k == one) { laid.coats.truncate(to + 1); 1 } else { n };
            laid.faces.push((n, to as u32));
        }
        laid
    }
}

impl Coat {
    /// Its own color comes through as much as two tones of it differ under the mark.
    fn of(m: &Mark) -> Coat {
        let own = m.own.map(f32::from);
        let under = |tone: f32| {
            let rgb = own.map(|c| c * tone);
            let rgb = match m.lies { Lies::Nothing => rgb, Lies::Wet(by) => std::array::from_fn(|c| rgb[c] + (by[c] - rgb[c]) * WETS), Lies::Other(by) => by };
            if m.state == State::default() { return (rgb, 0); }
            let (rgb, glaze) = shown(m.stuff, rgb.map(|c| c.clamp(0., 255.) as u8), &m.state, m.at, m.i);
            (rgb.map(f32::from), glaze)
        };
        let ((light, glaze), (dark, _)) = (under(1.), under(0.5));
        let shows: [f32; 3] = std::array::from_fn(|c| ((light[c] - dark[c]) / (own[c] * 0.5).max(1.)).max(0.));
        // Soot is matt, whatever is under it.
        let left = 1. - f32::from(m.state.stain.char) / 255.;
        let (keeps, least) = match m.lies {
            Lies::Nothing => (left, 0.),
            Lies::Wet(_) => (left, shine(Stuff::Blood.row().gloss) * WETS * left),
            Lies::Other(_) => (0., shine(m.stuff.row().gloss) * left),
        };
        Coat { shows, adds: std::array::from_fn(|c| (light[c] - own[c] * shows[c]) / FULL), gloss: (keeps, least.max(shine(glaze))) }
    }

    fn on(&self, [r, g, b, gloss]: [f32; 4]) -> [f32; 4] {
        let (k, a) = (self.shows, self.adds);
        [(r * k[0] + a[0]).max(0.), (g * k[1] + a[1]).max(0.), (b * k[2] + a[2]).max(0.), (gloss * self.gloss.0).max(self.gloss.1)]
    }
}

fn turned_away(face: &[Vertex; 3], eye: V) -> bool {
    let [a, b, c] = [0, 1, 2].map(|i| vector(face[i].at));
    let out = (b - a).cross(c - a);
    // The two arms are wound the other way about, and their normals know which side is out.
    let way = out.dot(vector(face[0].normal) + vector(face[1].normal) + vector(face[2].normal));
    out.dot(eye - a) * way < 0.
}

/// Where a place on a cut face is among all of them: `a` of `n` steps to its second corner and `b` to its third.
fn place(n: usize, a: usize, b: usize) -> usize { a * (n + 1) - a * a.saturating_sub(1) / 2 + b }

/// The small triangles of a face that is cut `n` times along each edge, with the steps to their corners.
fn small(n: usize, mut each: impl FnMut(usize, [(usize, usize); 3])) {
    let mut i = 0;
    for a in 0..n { for b in 0..n - a {
        each(i, [(a, b), (a + 1, b), (a, b + 1)]);
        i += 1;
        if a + b + 1 < n { each(i, [(a + 1, b), (a + 1, b + 1), (a, b + 1)]); i += 1; }
    } }
}

fn between(face: &[Vertex; 3], n: usize, a: usize, b: usize) -> Vertex {
    let (v, w) = (a as f32 / n as f32, b as f32 / n as f32);
    let u = 1. - v - w;
    let of = |x: [f32; 3], y: [f32; 3], z: [f32; 3]| std::array::from_fn(|k| x[k] * u + y[k] * v + z[k] * w);
    let [x, y, z] = face;
    // The shader makes every normal as long as it should be.
    Vertex {
        at: of(x.at, y.at, z.at), normal: of(x.normal, y.normal, z.normal), local: of(x.local, y.local, z.local),
        color: std::array::from_fn(|k| x.color[k] * u + y.color[k] * v + z.color[k] * w), depth: x.depth
    }
}

/// How a mesh of so many faces comes apart. It is asked once for each, for as long as the game runs.
fn shape(which: usize, faces: usize, at: impl Fn(usize) -> Spot) -> Rc<Shape> {
    thread_local! { static SHAPES: RefCell<Vec<(usize, Rc<Shape>)>> = const { RefCell::new(vec![]) }; }
    SHAPES.with_borrow_mut(|all| {
        if let Some((_, s)) = all.iter().find(|s| s.0 == which && s.1.faces.len() == faces) { return s.clone(); }
        let mut shape = Shape { faces: Vec::with_capacity(faces), cells: vec![] };
        for k in 0..faces {
            let on = [0, 1, 2].map(|i| at(k * 3 + i));
            // The short way round from the first of them.
            let on = on.map(|s| { let by = s.round - on[0].round; Spot { along: s.along, round: on[0].round + by - by.round() } });
            let far = |a: Spot, b: Spot| ((a.along - b.along) * CELLS.0 as f32).hypot((a.round - b.round) * CELLS.1 as f32);
            let long = far(on[0], on[1]).max(far(on[1], on[2])).max(far(on[2], on[0]));
            // The hand is made of faces as small as the cells.
            let n = if on.iter().all(|s| s.along > SEEN) || on.iter().all(|s| s.along <= 1.) { 1 } else { (long * 0.65).ceil().clamp(1., MOST as f32) as usize };
            shape.faces.push((n as u8, shape.cells.len() as u32));
            small(n, |_, corners| {
                let share = 1. / (3 * n) as f32;
                let (v, w) = corners.iter().fold((0., 0.), |s, c| (s.0 + c.0 as f32 * share, s.1 + c.1 as f32 * share));
                let mix = |of: fn(&Spot) -> f32| of(&on[0]) * (1. - v - w) + of(&on[1]) * v + of(&on[2]) * w;
                shape.cells.push(cell(Spot { along: mix(|s| s.along), round: mix(|s| s.round) }) as u16);
            });
        }
        let shape = Rc::new(shape);
        all.push((which, shape.clone()));
        shape
    })
}

/// Which cell a place is in.
fn cell(at: Spot) -> usize {
    ((at.along.max(0.) * CELLS.0 as f32) as usize).min(3 * CELLS.0 - 1) * CELLS.1 + (at.round.rem_euclid(1.) * CELLS.1 as f32) as usize % CELLS.1
}

fn cells() -> &'static [Cell] {
    static ALL: OnceLock<Vec<Cell>> = OnceLock::new();
    ALL.get_or_init(|| (0..3 * CELLS.0 * CELLS.1).map(|k| {
        let s = Spot { along: ((k / CELLS.1) as f32 + 0.5) / CELLS.0 as f32, round: ((k % CELLS.1) as f32 + 0.5) / CELLS.1 as f32 };
        let part = (s.along as usize).min(2);
        let row = LONG[..part].iter().sum::<usize>() as f32 + (s.along - part as f32) * LONG[part] as f32 - 0.5;
        let column = s.round * ROUND as f32 - 0.5;
        let about = [(0., 0.), (0., 1.), (1., 0.), (1., 1.)].map(|(a, b)| {
            let (r, c) = (row.floor() + a, column.floor() + b);
            let square = r.clamp(0., ROWS as f32 - 1.) as usize * ROUND + (c as i32).rem_euclid(ROUND as i32) as usize;
            (square as u16, (1. - (row - r).abs()) * (1. - (column - c).abs()))
        });
        // The edge of a mark is frayed. Rime has the cloth between its grains, and it settles on the upper side, which is between
        // the back of the hand and the thumb.
        let edge = 0.5 + (grit(s, 3., 11) * 0.6 + grit(s, 1., 5) * 0.4 - 0.5) * FRAYS;
        let up = 0.5 + 0.5 * (TAU * (s.round + 0.125)).cos();
        let crust = if grit(s, 1., 23) < 0.45 + 0.45 * up { 0.30 + 0.35 * up + 0.25 * grit(s, 2., 31) } else { 0. };
        Cell { about, edge, crust }
    }).collect())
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

/// The middle of a square, and whether that is on the hand, the forearm or the upper arm.
fn middle(k: usize) -> (usize, Spot) {
    let (mut row, mut part) = (k / ROUND, 0);
    while row >= LONG[part] { row -= LONG[part]; part += 1; }
    (part, Spot { along: part as f32 + (row as f32 + 0.5) / LONG[part] as f32, round: ((k % ROUND) as f32 + 0.5) / ROUND as f32 })
}

/// The grain nearest the middle of each square, on the arm of whoever the near view is of.
fn nearest(zone: Zone) -> &'static [Option<usize>] {
    static ALL: [[OnceLock<Vec<Option<usize>>>; 2]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 2] }; Figure::ALL.len()];
    ALL[moves::own_class() as usize][usize::from(zone == Zone::ArmR)].get_or_init(|| {
        let places = places(zone);
        (0..PLACES).map(|k| {
            let (part, middle) = middle(k);
            let off = |s: Spot| {
                let by = s.round - middle.round;
                (((s.along - middle.along) * LONG[part] as f32).powi(2)) + ((by - by.round()) * ROUND as f32).powi(2)
            };
            places[part].iter().min_by(|a, b| off(a.1).total_cmp(&off(b.1))).map(|p| p.0)
        }).collect()
    })
}

/// Where the grains on the outside of an arm lie: on the hand, the forearm and the upper arm.
fn places(zone: Zone) -> [Vec<(usize, Spot)>; 3] {
    let slots = &plan(Figure::OwnLimbs).slots;
    let of: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].zone == zone && !slots[i].core).collect();
    let mut ids: Vec<u16> = of.iter().map(|&i| slots[i].part).collect();
    ids.sort_unstable();
    ids.dedup();
    // The upper sleeve, the lower one and the hand, as `Sleeve::of` has them.
    let [upper, lower, hand] = ids[..] else { return Default::default(); };
    let mut parts = vec![];
    pose(Figure::OwnLimbs, Act::Idle, 0., &mut parts);
    let out = V(0., if zone == Zone::ArmL { -1. } else { 1. }, 0.);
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

    /// The number of the flat sleeve, which no drawn mesh has.
    const FLAT: usize = 1 << 20;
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
            marks.lay(FLAT, &mut mesh, 0, None, |i| on[i]);
            let once: Vec<_> = mesh.iter().map(|v| (v.at, v.color)).collect();
            let (mut again, _) = sleeve();
            marks.lay(FLAT, &mut again, 0, None, |_| panic!("it is known by now"));
            assert!(again.iter().map(|v| (v.at, v.color)).eq(once));
            assert!((area(&mesh) - whole).abs() < whole * 1e-4);
            assert!(mesh.chunks(3).all(|t| same(t[0].color, t[1].color) && same(t[1].color, t[2].color)), "{a:?}");
            assert!(mesh.iter().any(|v| same(v.color, CLOTH)) && mesh.iter().any(|v| !same(v.color, CLOTH)), "{a:?}");
            assert!(mesh.len() < 15_000, "{a:?}: {} vertices", mesh.len());
        }
        let (mut mesh, on) = sleeve();
        arm(&[], Zone::ArmL).lay(FLAT, &mut mesh, 0, None, |i| on[i]);
        assert_eq!(mesh.len(), on.len());
    }

    #[test]
    fn what_is_turned_away_from_the_eye_is_left_out_and_nothing_else() {
        // The sleeve rolled up, with its faces wound one way about and then the other.
        for other in [false, true] {
            let (flat, on) = sleeve();
            let mut rolled: Vec<Vertex> = flat.iter().zip(&on).map(|(v, s)| {
                let (y, z) = (TAU * s.round).sin_cos();
                Vertex { at: [s.along, y * 0.1, z * 0.1], normal: [0., y, z], ..*v }
            }).collect();
            if other { for t in rolled.chunks_mut(3) { t.swap(1, 2); } }
            let on: Vec<Spot> = if other { on.chunks(3).flat_map(|t| [t[0], t[2], t[1]]).collect() } else { on };
            let marks = arm(&[(Ail::Bleed, 1.), (Ail::Chill, 1.)], Zone::ArmL);
            let eye = V(1.5, 0., 2.);
            let (mut all, mut seen) = (rolled.clone(), rolled);
            marks.lay(FLAT + 1 + usize::from(other), &mut all, 0, None, |i| on[i]);
            marks.lay(FLAT + 1 + usize::from(other), &mut seen, 0, Some(eye), |i| on[i]);
            let key = |t: &[Vertex]| t.iter().flat_map(|v| v.at).map(f32::to_bits).collect::<Vec<_>>();
            let left: std::collections::BTreeSet<_> = seen.chunks(3).map(key).collect();
            assert!(!left.is_empty() && seen.len() < all.len());
            for t in all.chunks(3) {
                let middle = (vector(t[0].at) + vector(t[1].at) + vector(t[2].at)) * (1. / 3.);
                let up = V(0., middle.1, middle.2).norm().dot((eye - middle).norm());
                if up.abs() > 0.1 { assert_eq!(left.contains(&key(t)), up > 0., "{middle:?}"); }
            }
        }
    }

    #[test]
    fn rime_lets_the_cloth_through_and_lies_thickest_on_the_upper_side() {
        // Rimed all over, so that only the crust itself is asked.
        let mut state = State::default();
        state.stain.rime = 255;
        let all = Marks::seen(&vec![Some(Mark { stuff: Stuff::Cloth, lies: Lies::Nothing, state, own: [117, 94, 82], at: V(0.03, 0.05, 0.1), i: 7 }); PLACES]);
        let share = |round: f32| spots().filter(|s| (s.round - round).abs() < 0.1).fold((0, 0), |(on, n), s| (on + usize::from(all.stain(s, CLOTH) != CLOTH), n + 1));
        let [(up, n), (down, m)] = [0.875, 0.375].map(share);
        assert!(up * 10 > n * 7 && up < n && down * 10 < m * 7 && down > 0, "{up} of {n} above, {down} of {m} below");
    }
}
