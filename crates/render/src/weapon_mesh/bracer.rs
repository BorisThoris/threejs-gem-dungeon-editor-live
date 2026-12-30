//! The plate worn on the first-person forearm, with the pieces missing that its wearer has lost. A suit has a cop and a band on
//! each arm and none below the elbow, so those two are what the plate near the eye is made of, piece by piece: the upper edge of
//! the cop lies at the elbow and the lower edge of the band at the wrist.

use super::{CLOSE, Vertex, array, own::{most, say}, spot::Ring};
use gem_core::ether::Body;
use gem_core::gear::Gear;
use gem_matter::looks::shown;
use gem_matter::{Act, Figure, Part, R, Stuff, V, Zone, plan, pose};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Pieces along the forearm and across the back of it.
const LONG: usize = 4;
const WIDE: usize = 6;
/// From here to there it lies, as in `Spot`, and this much of the way round.
const FROM: f32 = 1.16;
const TO: f32 = 1.80;
const ROUND: f32 = 0.50;
/// How far it stands off the arm, and how thick it is, in tiles.
const CLEAR: f32 = 0.007;
const THICK: f32 = 0.009;
/// How far its two ends are turned up, and how high the ridge down its back is.
const LIP: f32 = 0.007;
const RIDGE: f32 = 0.006;
/// Less of a piece than this does not hold.
const HOLDS: f32 = 0.5;
/// What a mesh has as 1 is this bright on a grain.
const FULL: f32 = 235.;

type Finish = [f32; 4];
type Pieces = [Vec<usize>; LONG * WIDE];

pub(super) struct Bracer { pieces: [Option<Piece>; LONG * WIDE] }
/// `worn`: how much of it is gone.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Piece { finish: Finish, worn: f32, of: Stuff }

/// Which places of a worn figure's iron each piece stands for, on either arm.
fn pieces(f: Figure) -> &'static [Option<Pieces>; 2] {
    static ALL: [OnceLock<[Option<Pieces>; 2]>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let p = plan(f);
        let mut parts: Vec<Part> = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let mut on: [Vec<u16>; 2] = Default::default();
        for id in 0..p.parts as u16 {
            let (sum, n) = p.slots.iter().filter(|s| s.part == id && s.plate()).fold((V::default(), 0.), |e, s| (e.0 + parts[id as usize].put(s.at), e.1 + 1.));
            if n == 0. { continue; }
            // Iron is on the arm if there is an arm in the middle of it.
            let middle = sum * (1. / n);
            let far = |s: &gem_matter::Slot| (parts[s.part as usize].put(s.at) - middle).len();
            let under = p.slots.iter().filter(|s| !s.worn && !matches!(s.zone, Zone::Held | Zone::Loose)).min_by(|a, b| far(a).total_cmp(&far(b)));
            match under.map(|s| s.zone) { Some(Zone::ArmL) => on[0].push(id), Some(Zone::ArmR) => on[1].push(id), _ => {} }
        }
        on.map(|ids| {
            // Its own height on the arm and the way round it, in the frame of the widest part.
            let &first = ids.first()?;
            let R(x, y, z) = parts[first as usize].turn;
            let origin = parts[first as usize].at;
            let mut all: Vec<(usize, f32, f32)> = p.slots.iter().enumerate().filter(|(_, s)| s.plate() && ids.contains(&s.part)).map(|(i, s)| {
                let at = parts[s.part as usize].put(s.at) - origin;
                (i, at.dot(z), at.dot(y).atan2(at.dot(x)))
            }).collect();
            if all.len() < LONG * WIDE { return None; }
            // As many grains in every piece.
            all.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            let mut pieces: Pieces = Default::default();
            let n = all.len();
            for row in 0..LONG {
                let row_of = &mut all[n * row / LONG..n * (row + 1) / LONG];
                row_of.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
                let m = row_of.len();
                for column in 0..WIDE { pieces[row * WIDE + column] = row_of[m * column / WIDE..m * (column + 1) / WIDE].iter().map(|e| e.0).collect(); }
            }
            Some(pieces)
        })
    })
}

impl Bracer {
    /// None where nothing is worn on that arm. `side`: 0 left, 1 right.
    pub(super) fn of(gear: &Gear, side: usize) -> Option<Bracer> {
        let (f, body) = gear.plates.as_ref()?;
        let pieces = pieces(*f)[side].as_ref()?.each_ref().map(|places| piece(*f, body, places));
        pieces.iter().any(Option::is_some).then_some(Bracer { pieces })
    }

    fn has(&self, row: isize, column: isize) -> bool {
        (0..LONG as isize).contains(&row) && (0..WIDE as isize).contains(&column) && self.pieces[row as usize * WIDE + column as usize].is_some()
    }

    /// Closed plates round the forearm, in the frame the rings are in.
    pub(super) fn draw(&self, out: &mut Vec<Vertex>, forearm: &[Ring]) {
        let (Some(low), Some(high)) = (forearm.first(), forearm.last()) else { return; };
        if forearm.len() < 2 { return; }
        let (from, to) = (FROM.max(low.along), TO.min(high.along));
        if to - from < 0.2 { return; }
        let rings: [Ring; LONG + 1] = std::array::from_fn(|i| cut(forearm, from + (to - from) * i as f32 / LONG as f32));
        let turn = |j: usize| (j as f32 / WIDE as f32 - 0.5) * ROUND;
        // A place on the plate, `up` over its underside.
        let place = |i: usize, j: usize, up: f32| {
            let r = &rings[i];
            let lip = if i == 0 || i == LONG { LIP } else { 0. };
            let ridge = if j == WIDE / 2 { RIDGE } else { 0. };
            let (s, c) = (TAU * turn(j)).sin_cos();
            let off = CLEAR + lip + ridge + up;
            // Its long edges are bent in to the arm, or they stand off it like rails.
            let hug = if j == 0 || j == WIDE { 0.92 } else { 1. };
            r.at + r.turn.0 * (c * (r.half.0 * hug + off)) + r.turn.1 * (s * (r.half.1 * hug + off))
        };
        let away = |i: usize, j: usize| {
            let r = &rings[i];
            let (s, c) = (TAU * turn(j)).sin_cos();
            (r.turn.0 * (c / r.half.0.max(0.01)) + r.turn.1 * (s / r.half.1.max(0.01))).norm()
        };
        // How far each corner has been beaten in: as much as is gone about it.
        let beaten = |i: usize, j: usize| {
            let about = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(a, b)| (i as isize - a, j as isize - b));
            let gone = about.iter().filter(|(a, b)| self.has(*a, *b)).map(|(a, b)| self.pieces[*a as usize * WIDE + *b as usize].map_or(0., |p| p.worn)).sum::<f32>();
            -(gone * 0.5).min(1.) * CLEAR
        };
        for row in 0..LONG { for column in 0..WIDE {
            let Some(piece) = self.pieces[row * WIDE + column] else { continue; };
            let first = out.len();
            let corners = [(row, column), (row, column + 1), (row + 1, column + 1), (row + 1, column)];
            let top = corners.map(|(i, j)| place(i, j, THICK + beaten(i, j)));
            let under = corners.map(|(i, j)| place(i, j, beaten(i, j)));
            let normals = corners.map(|(i, j)| away(i, j));
            let end = row == 0 || row + 1 == LONG;
            let on = corners.map(|(i, j)| still(turn(j), rings[i].along));
            let coat = lit(piece.finish, if end { 1.12 } else { 1. } - 0.35 * piece.worn);
            skin(out, top, on, normals, coat);
            skin(out, [3, 2, 1, 0].map(|k| under[k]), [3, 2, 1, 0].map(|k| on[k]), [3, 2, 1, 0].map(|k| normals[k] * -1.), lit(piece.finish, 0.45));
            // An edge wherever nothing goes on beside it, and bright where that broke.
            let (r, c) = (row as isize, column as isize);
            for (a, b, there) in [(0, 1, (r - 1, c)), (1, 2, (r, c + 1)), (2, 3, (r + 1, c)), (3, 0, (r, c - 1))] {
                if self.has(there.0, there.1) { continue; }
                let border = !(0..LONG as isize).contains(&there.0) || !(0..WIDE as isize).contains(&there.1);
                flat(out, [top[b], top[a], under[a], under[b]], [on[b], on[a], on[a], on[b]], lit(piece.finish, if !border { 1.25 } else if there.0 == r { 0.55 } else { 1.1 }));
            }
            say(&mut out[first..], piece.of);
        } }
        // Two straps close it under the arm, for as long as there is a piece at each end to hold them.
        for row in [0, LONG - 1] {
            if !self.has(row as isize, 0) || !self.has(row as isize, WIDE as isize - 1) { continue; }
            self.strap(out, [&rings[row], &rings[row + 1]]);
        }
    }

    fn strap(&self, out: &mut Vec<Vertex>, [low, high]: [&Ring; 2]) {
        const BITS: usize = 6;
        const LEATHER: Finish = [0.23, 0.15, 0.10, 0.20];
        const BRASS: Finish = [0.57, 0.41, 0.23, 0.62];
        let place = |t: f32, round: f32, up: f32| {
            let half = (low.half.0 + (high.half.0 - low.half.0) * t, low.half.1 + (high.half.1 - low.half.1) * t);
            let (x, y) = (low.turn.0.lerp(high.turn.0, t), low.turn.1.lerp(high.turn.1, t));
            let (s, c) = (TAU * round).sin_cos();
            low.at.lerp(high.at, t) + x * (c * (half.0 + up)) + y * (s * (half.1 + up))
        };
        let open = 1. - ROUND;
        let first = out.len();
        for k in 0..BITS {
            let [a, b] = [k, k + 1].map(|k| 0.5 * ROUND - 0.03 + (open + 0.06) * k as f32 / BITS as f32);
            let up = CLEAR + THICK * 0.5;
            let corners = [(0.34, a), (0.34, b), (0.66, b), (0.66, a)];
            flat(out, corners.map(|(t, r)| place(t, r, up)), corners.map(|(t, r)| still(r, low.along + t * (high.along - low.along))), LEATHER);
        }
        let rivets = out.len();
        say(&mut out[first..], Stuff::Cloth);
        // A rivet at each end of it: four sides to a point.
        for round in [-0.5 * ROUND + 0.035, 0.5 * ROUND - 0.035] {
            let up = CLEAR + THICK;
            let foot = [(0.40, -0.012), (0.40, 0.012), (0.60, 0.012), (0.60, -0.012)].map(|(t, r)| place(t, round + r, up));
            let head = place(0.5, round, up + THICK * 0.7);
            for i in 0..4 { flat(out, [foot[i], foot[(i + 1) % 4], head, foot[i]], [still(round, low.along); 4], BRASS); }
        }
        say(&mut out[rivets..], Stuff::Gold);
    }
}

/// What is left of some places of a suit, in the color they are seen in.
fn piece(f: Figure, body: &Body, places: &[usize]) -> Option<Piece> {
    let slots = &plan(f).slots;
    let (mut sum, mut held, mut of) = ([0.; 4], 0., vec![]);
    for &i in places {
        let g = body.skin.get(i)?;
        if !g.held { continue; }
        let (rgb, gloss) = shown(g.stuff, g.rgb, &body.state(i), slots[i].at, i);
        for (to, by) in sum.iter_mut().zip([f32::from(rgb[0]) / FULL, f32::from(rgb[1]) / FULL, f32::from(rgb[2]) / FULL, f32::from(gloss) / 15.]) { *to += by; }
        held += 1.;
        of.push(g.stuff);
    }
    let share = held / places.len().max(1) as f32;
    (share >= HOLDS).then(|| Piece { finish: sum.map(|v| v / held), worn: 1. - share, of: most(&of) })
}

/// The arm at a place between two of its rings.
fn cut(rings: &[Ring], along: f32) -> Ring {
    let next = rings.partition_point(|r| r.along < along).clamp(1, rings.len() - 1);
    let (a, b) = (&rings[next - 1], &rings[next]);
    let t = ((along - a.along) / (b.along - a.along).max(1e-4)).clamp(0., 1.);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Ring { at: a.at.lerp(b.at, t), turn: a.turn.blend(b.turn, t), half: (mix(a.half.0, b.half.0), mix(a.half.1, b.half.1)), along }
}

fn lit([r, g, b, gloss]: Finish, by: f32) -> Finish { [(r * by).min(1.), (g * by).min(1.), (b * by).min(1.), gloss] }

/// Where a place is on the plate itself, so that the marks of the hammer stay where they are while the arm moves.
fn still(round: f32, along: f32) -> V { let (s, c) = (TAU * round).sin_cos(); V(c * 0.08, s * 0.08, along * 0.3) }

fn skin(out: &mut Vec<Vertex>, at: [V; 4], on: [V; 4], normals: [V; 4], color: Finish) {
    for i in [0, 1, 2, 0, 2, 3] {
        out.push(Vertex { at: array(at[i]), normal: array(normals[i]), local: array(on[i]), color, depth: CLOSE });
    }
}
fn flat(out: &mut Vec<Vertex>, at: [V; 4], on: [V; 4], color: Finish) {
    let first = out.len();
    super::face(out, at, color);
    for (v, i) in out[first..].iter_mut().zip([0, 1, 2, 0, 2, 3]) { v.local = array(on[i]); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;

    fn arm() -> Vec<Ring> {
        // From the wrist up, a little bent.
        (0..9).map(|i| { let t = i as f32 / 8.; Ring { at: V(-0.3 * t, 0.02 * t * t, 0.), turn: R(V(0., 1., 0.), V(0., 0., -1.), V(-1., 0., 0.)), half: (0.034 + 0.03 * t, 0.05 + 0.02 * t), along: 1. + t } }).collect()
    }
    fn clad() -> Gear {
        let mut w = World::lab(5);
        w.lab_gear(0., true, false);
        w.player.gear.clone()
    }
    fn drawn(b: &Bracer) -> Vec<Vertex> { let mut out = vec![]; b.draw(&mut out, &arm()); out }

    #[test]
    fn whoever_wears_nothing_has_nothing_drawn() {
        for side in 0..2 { assert!(Bracer::of(&Gear::default(), side).is_none()); }
    }

    #[test]
    fn a_whole_plate_is_closed_and_stands_off_the_arm() {
        for side in 0..2 {
            let mesh = drawn(&Bracer::of(&clad(), side).expect("a suit has iron on both arms"));
            println!("{} vertices", mesh.len());
            assert!((300..=640).contains(&mesh.len()), "{}", mesh.len());
            for v in &mesh {
                let t = -v.at[0] / 0.3;
                let (y, z) = ((v.at[1] - 0.02 * t * t) / (0.034 + 0.03 * t), v.at[2] / (0.05 + 0.02 * t));
                assert!(y.hypot(z) > 0.99, "{:?} is in the arm", v.at);
                assert!((super::super::vector(v.normal).len() - 1.).abs() < 0.01 && v.color[..3].iter().chain([&super::super::own::told(v.color[3]).1]).all(|c| (0. ..=1.).contains(c)));
            }
        }
    }

    #[test]
    fn a_piece_that_is_lost_leaves_a_hole_there_and_nowhere_else() {
        let gear = clad();
        let whole = Bracer::of(&gear, 1).unwrap();
        for lost in 0..LONG * WIDE {
            let mut gear = gear.clone();
            let (f, body) = gear.plates.as_mut().unwrap();
            for &i in &pieces(*f)[1].as_ref().unwrap()[lost] { body.skin[i].held = false; }
            let now = Bracer::of(&gear, 1).unwrap();
            for k in 0..LONG * WIDE {
                if k == lost { assert!(now.pieces[k].is_none()); } else { assert_eq!(now.pieces[k], whole.pieces[k], "{lost} takes {k} along"); }
            }
            assert_eq!(Bracer::of(&gear, 0).unwrap().pieces, Bracer::of(&clad(), 0).unwrap().pieces, "the other arm");
            // The top of every other piece is where it was.
            let tops = |b: &Bracer| drawn(b).chunks(6).map(|q| q.iter().flat_map(|v| v.at).map(f32::to_bits).collect::<Vec<_>>()).collect::<Vec<_>>();
            let (before, after) = (tops(&whole), tops(&now));
            let gone = before.iter().filter(|q| !after.contains(q)).count();
            assert!(gone >= 2 && gone <= 14, "{lost}: {gone} faces changed");
        }
    }
}
