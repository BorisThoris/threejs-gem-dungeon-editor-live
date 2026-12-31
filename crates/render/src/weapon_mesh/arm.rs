//! The first-person forearm, elbow and upper arm in a cloth sleeve, grown onto the rim of the drawn hand.
//! Its form is a bone's oval with a few muscles on it, and the sleeve hangs, gathers and creases over that by where it is slack.
//! Whoever draws the hand says where the shoulder and the elbow are. What lies on the arm is the business of `marks` and `bracer`.

use super::{Vertex, array, glove, spot::{Ring, Spot}, vector};
use gem_matter::{R, V, smooth};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// How wide the forearm is at its widest, against the radius of the delver's own sleeve.
const GIRTH: f32 = 1.08;
/// How far behind the glove the wrist bends towards the elbow, and how much of the arm the round of the elbow takes, in tiles.
const WRIST: f32 = 0.05;
const ELBOW: f32 = 0.24;
/// How far up the arm the shape of the glove's rim still tells, in lengths of the forearm.
const RIM: f32 = 0.16;
/// Where the cloth of the upper sleeve begins.
const UPPER: f32 = 2.12;
/// The grain of the cloth is that of the glove, which has so much of it to a tile.
const GRAIN: f32 = 5.;

/// Half as thick from the back to the palm, and half as wide from the thumb to the little finger, before there is muscle on it.
/// All widths are in the forearm's widest radius.
struct Oval { thick: f32, wide: f32 }
/// Two bones side by side at the wrist, flat.
const FLAT: Oval = Oval { thick: 0.52, wide: 0.70 };
/// Below the elbow they are as deep as they are wide.
const FORE: Oval = Oval { thick: 0.91, wide: 0.85 };
/// Above it there is one bone, with flesh all round.
const UPPER_ARM: Oval = Oval { thick: 0.93, wide: 1.05 };

/// What stands out on the arm: where its middle is, along and round as in `Spot`, how far it reaches up and down, and how high it is.
struct Muscle { along: f32, round: f32, long: f32, high: f32 }
const MUSCLES: [Muscle; 5] = [
    // The belly of the muscles that close the hand, on the palm's side.
    Muscle { along: 1.71, round: 0.62, long: 0.22, high: 0.25 },
    // The one that turns the forearm, on the thumb's side.
    Muscle { along: 1.76, round: 0.88, long: 0.21, high: 0.27 },
    // The bone of the elbow.
    Muscle { along: 2.04, round: 0.33, long: 0.14, high: 0.20 },
    // The one behind the upper arm, that stretches it.
    Muscle { along: 2.62, round: 0.44, long: 0.51, high: 0.60 },
    // And the one before it, that bends it.
    Muscle { along: 2.46, round: 0.81, long: 0.36, high: 0.42 },
];
/// How far round the arm any of them reaches, in turns.
const ROUND: f32 = 0.13;
/// Which way the point of the elbow looks when the arm hangs, in turns.
const POINT: f32 = 0.28;

/// Where the sleeve ends, where a band ties it, and how thick its rolled hem is.
const HEM: f32 = 1.065;
const BAND: f32 = 1.14;
const ROLL: f32 = 0.06;
/// How far the cloth lies off the skin where it is tied, and how much further where it is free, under the arm, over the band and in the elbow.
const TIED: f32 = 0.07;
const FREE: f32 = 0.06;
const HANGS: f32 = 0.055;
const PUFFS: f32 = 0.075;
const BUNCHES: f32 = 0.035;
/// Folds: how many there are round the arm and to a length of it, and how high they stand.
struct Folds { round: f32, along: f32, high: f32 }
const GATHERS: Folds = Folds { round: 7., along: 3., high: 0.055 };
const DRAPES: Folds = Folds { round: 3., along: 2.3, high: 0.036 };
const CREASES: Folds = Folds { round: 0., along: 11., high: 0.07 };

fn bell(x: f32) -> f32 { (-x * x).exp() }

/// How far the skin is from the middle of the arm.
fn skin(along: f32, round: f32) -> f32 {
    // Further up the chest begins, and nobody looks into the sleeve there.
    let along = along.min(2.66);
    let (belly, over) = (smooth(1.05, 1.6, along), smooth(1.6, 2.4, along));
    let of = |a: f32, b: f32, c: f32| a + (b - a) * belly + (c - b) * over;
    let (s, c) = (round * TAU).sin_cos();
    let bone = 1. / (c / of(FLAT.thick, FORE.thick, UPPER_ARM.thick)).hypot(s / of(FLAT.wide, FORE.wide, UPPER_ARM.wide));
    bone + MUSCLES.iter().map(|m| {
        let apart = (round - m.round + 0.5).rem_euclid(1.) - 0.5;
        m.high * bell((along - m.along) / m.long) * bell(apart / ROUND)
    }).sum::<f32>()
}

/// How far the sleeve lies off the skin above its band.
fn cloth(along: f32, round: f32) -> f32 {
    // A fold has a round back and a narrow valley.
    let fold = |f: &Folds| f.high * (1. - 2. * ((round * f.round + along * f.along) * TAU * 0.5).cos().abs().powf(1.7));
    let under = 0.5 - 0.5 * (round * TAU).cos();
    let inside = 0.5 - 0.5 * ((round - POINT) * TAU).cos();
    let (free, tied, bent) = (smooth(BAND, BAND + 0.07, along), bell((along - BAND - 0.05) / 0.08), bell((along - 2.) / 0.17));
    TIED + free * (FREE + HANGS * under) + tied * (PUFFS + fold(&GATHERS))
        + bent * (BUNCHES + fold(&CREASES) * (0.3 + 0.7 * inside)) + smooth(BAND + 0.05, BAND + 0.2, along) * (1. - bent) * fold(&DRAPES)
}

/// One ring of the arm at rest: places in its own plane from the back of the hand towards the little finger.
struct Cut { along: f32, at: Vec<(f32, f32)> }

struct Form {
    skin: Vec<Cut>,
    sleeve: Vec<Cut>,
    /// The tone of the cloth at each of its places.
    tone: Vec<f32>,
    /// Between which two corners of the glove's rim each column of the cloth lies, and how near to the second: how far off they are pulls it along.
    pulled: Vec<(usize, usize, f32)>,
    /// Where the elbow's point is, in turns.
    point: f32,
}

fn form() -> &'static Form {
    static ARM: OnceLock<Form> = OnceLock::new();
    ARM.get_or_init(|| {
        let cut = |along: f32, rounds: &[f32], off: &dyn Fn(f32) -> f32| Cut { along, at: rounds.iter().map(|&round| {
            let (s, c) = (round * TAU).sin_cos();
            let far = skin(along, round) + off(round);
            (c * far, s * far)
        }).collect() };
        // The skin has the corners of the glove, and the rings lie closest where the two meet.
        let rounds: Vec<f32> = edge(1).iter().map(|e| e.1).collect();
        let bare = (0..6).map(|k| cut(1. + 0.125 * (k as f32 / 5.).powf(1.5), &rounds, &|_| 0.)).collect();

        const COLUMNS: usize = 28;
        let pulled = (0..COLUMNS).map(|j| {
            let round = j as f32 / COLUMNS as f32;
            let after = rounds.iter().position(|&r| r > round).unwrap_or(0);
            let before = (after + rounds.len() - 1) % rounds.len();
            let (a, b) = (rounds[before], rounds[after]);
            (before, after, (round - a).rem_euclid(1.) / (b - a).rem_euclid(1.).max(1e-4))
        }).collect();
        let rounds: Vec<f32> = (0..COLUMNS).map(|j| j as f32 / COLUMNS as f32).collect();
        // The sleeve begins inside its own hem, comes round it and is tied down.
        let mut sleeve = vec![cut(HEM + 0.04, &rounds, &|_| 0.01)];
        for k in -2..=2 {
            let (s, c) = (k as f32 * TAU / 8.).sin_cos();
            sleeve.push(cut(HEM + 0.012 * (1. - c), &rounds, &|_| 0.02 + ROLL * (1. + s)));
        }
        for (before, off) in [(0.03, 0.02 + ROLL * 2.), (0.008, 0.02 + ROLL * 2.), (-0.003, TIED)] { sleeve.push(cut(BAND - before, &rounds, &|_| off)); }
        let free = (0..39).map(|k| BAND + 0.02 + 0.03 * k as f32);
        let last = BAND + 0.02 + 0.03 * 38.;
        for along in free.chain((1..=4).map(|k| last + (3. - last) * (k as f32 / 4.).powf(1.5))) { sleeve.push(cut(along, &rounds, &|round| cloth(along, round))); }

        // Less light comes into a hollow: whatever lies lower than the cloth about it is darker.
        let far = |row: usize, j: usize| { let (x, y) = sleeve[row].at[j % COLUMNS]; x.hypot(y) };
        let tone = (0..sleeve.len() * COLUMNS).map(|i| {
            let (row, j) = (i / COLUMNS, i % COLUMNS);
            let about = far(row, j + 2) + far(row, j + COLUMNS - 2) + far(row.saturating_sub(1), j) + far((row + 1).min(sleeve.len() - 1), j);
            (0.86 + (far(row, j) - about * 0.25) * 2.).clamp(0.70, 0.96)
        }).collect();
        Form { skin: bare, sleeve, tone, pulled, point: POINT }
    })
}

/// The open edge of the glove at the wrist, from the back of the hand towards the little finger: where each corner
/// is in the list of vertices the hand is drawn from, and where it lies in turns.
fn edge(side: usize) -> &'static [(usize, f32)] {
    static EDGE: [OnceLock<Vec<(usize, f32)>>; 2] = [const { OnceLock::new() }; 2];
    EDGE[side].get_or_init(|| {
        // The grain lies on the open hand, so it says where a corner is at rest.
        let at: Vec<V> = glove::vertices(glove::Shape::Fist, side, true, 0.).iter().map(|v| vector(v.local)).collect();
        let ids: Vec<usize> = glove::corners(side).map(usize::from).collect();
        // The hand hangs together from the fingers on, and what closes it behind the wrist is another piece.
        let mut hand = vec![false; ids.iter().max().map_or(0, |i| i + 1)];
        let tip = (0..at.len()).max_by(|&a, &b| at[a].0.total_cmp(&at[b].0)).expect("a hand");
        hand[ids[tip]] = true;
        loop {
            let mut grown = false;
            for piece in ids.chunks_exact(3) {
                if piece.iter().any(|&i| hand[i]) { for &i in piece { grown |= !std::mem::replace(&mut hand[i], true); } }
            }
            if !grown { break; }
        }
        // An edge that only one triangle has is open.
        let mut places = BTreeMap::new();
        let mut edges = BTreeMap::new();
        for piece in (0..at.len()).step_by(3).filter(|&i| hand[ids[i]]) {
            let [a, b, c] = [0, 1, 2].map(|k| *places.entry(array(at[piece + k]).map(f32::to_bits)).or_insert(piece + k));
            for (a, b) in [(a, b), (b, c), (c, a)] { *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1; }
        }
        let ends: BTreeSet<usize> = edges.iter().filter(|e| *e.1 == 1).flat_map(|(&(a, b), _)| [a, b]).collect();
        let middle = ends.iter().fold(V::default(), |m, &i| m + at[i]) * (1. / ends.len() as f32);
        let mut all: Vec<(usize, f32)> = ends.iter().map(|&i| {
            let off = at[i] - middle;
            (i, ((-off.2).atan2(off.1) / TAU).rem_euclid(1.))
        }).collect();
        all.sort_by(|a, b| a.1.total_cmp(&b.1));
        all
    })
}

/// The two triangles of a piece between two rings, so that both arms show their outside.
fn facing([a, b, c, d]: [usize; 4], right: bool) -> [usize; 6] { if right { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] } }

/// Turns `v` about `axis`.
fn about(v: V, axis: V, by: f32) -> V {
    let (s, c) = by.sin_cos();
    v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1. - c))
}

/// Where two straight pieces of the arm meet, rounded off.
#[derive(Clone, Copy)]
struct Corner { axis: V, inward: V, turn: f32, radius: f32, cut: f32 }

impl Corner {
    fn new(from: V, to: V, cut: f32) -> Corner {
        let cross = from.cross(to);
        let turn = cross.len().atan2(from.dot(to));
        if turn < 0.001 { return Corner { axis: V(0., 0., 1.), inward: V::default(), turn: 0., radius: 1e6, cut }; }
        Corner { axis: cross.norm(), inward: (to - from * to.dot(from)).norm(), turn, radius: cut / (turn * 0.5).tan(), cut }
    }
    fn long(&self) -> f32 { if self.turn == 0. { self.cut * 2. } else { self.radius * self.turn } }
    /// How far on from where it begins, and how far it has turned there.
    fn at(&self, from: V, s: f32) -> (V, f32) {
        if self.turn == 0. { return (from * s, 0.); }
        let by = s / self.radius;
        ((from * by.sin() + self.inward * (1. - by.cos())) * self.radius, by)
    }
}

/// One arm as it is posed for a picture, in the space the weapon's own pose is in.
pub(super) struct Arm {
    /// 1 on the right, -1 on the left, which is the same arm in a mirror.
    side: f32,
    from: V,
    /// The back of the hand and the little finger's side at the wrist, and the ways up from it: the wrist, the forearm, the upper arm.
    back: V,
    little: V,
    ways: [V; 3],
    wrist: Corner,
    elbow: Corner,
    straight: [f32; 2],
    twist: f32,
    girth: f32,
    /// How far the glove's rim lies off the form's own wrist.
    off: Vec<V>,
}

impl Arm {
    /// `rim`: where the hand has been drawn, vertex by vertex, in the order of `rim`. `turn` is the wrist's, with its first axis to the fingers.
    pub(super) fn new(rim: &[V], turn: R, [shoulder, elbow]: [V; 2], side: usize, radius: f32) -> Arm {
        let side = if side == 0 { -1. } else { 1. };
        let from = rim.iter().fold(V::default(), |a, &p| a + p) * (1. / rim.len() as f32);
        let up = turn.0.norm() * -1.;
        let back = turn.1 * side;
        let back = (back - up * back.dot(up)).norm();
        let little = up.cross(back) * side;
        let bend = from + up * WRIST;
        let (lower, upper) = (elbow - bend, shoulder - elbow);
        let round = ELBOW.min(lower.len() * 0.45).min(upper.len() * 0.48);
        let ways = [up, lower.norm(), upper.norm()];
        let wrist = Corner::new(ways[0], ways[1], WRIST);
        let corner = Corner::new(ways[1], ways[2], round);
        let straight = [(lower.len() - WRIST - round).max(0.), (upper.len() - round).max(0.)];
        // The elbow's point looks out of the bend, and the forearm shares that turn with the wrist. A straight arm has no such way.
        let form = form();
        let [b, l] = [back, little].map(|v| about(v, wrist.axis, wrist.turn));
        let out = corner.inward * -1.;
        let apart = out.dot(l).atan2(out.dot(b)) - form.point * TAU;
        // As a sine it goes round without a leap, and no forearm turns further than that.
        let twist = apart.sin() * 0.9 * smooth(0.12, 0.7, corner.turn);
        let mut arm = Arm { side, from, back, little, ways, wrist, elbow: corner, straight, twist, girth: radius * GIRTH, off: vec![] };
        let first = &form.skin[0];
        arm.off = rim.iter().zip(&first.at).map(|(&p, &at)| p - arm.place(first.along, at)).collect();
        arm
    }

    /// The middle of the arm there and the way up it, with the back of the hand and the little finger's side as they have turned.
    fn axis(&self, along: f32) -> (V, R) {
        let half = self.elbow.long() * 0.5;
        let lower = self.wrist.long() + self.straight[0] + half;
        let (rounded, bare) = (self.wrist.long(), self.wrist.long() + self.straight[0]);
        let s = if along < 2. { (along - 1.) * lower } else { lower + (along - 2.) * (half + self.straight[1]) };
        let (mut at, mut bent) = self.wrist.at(self.ways[0], s.min(rounded));
        let mut over = 0.;
        if s > rounded {
            bent = self.wrist.turn;
            at = at + self.ways[1] * (s - rounded).min(self.straight[0]);
        }
        if s > bare {
            let (on, by) = self.elbow.at(self.ways[1], (s - bare).min(half * 2.));
            at = at + on + self.ways[2] * (s - bare - half * 2.).max(0.);
            over = by;
        }
        let twist = self.twist * smooth(1., 1.9, along);
        let up = |v: V| about(about(v, self.wrist.axis, bent), self.elbow.axis, over);
        let (s, c) = twist.sin_cos();
        let (b, l) = (up(self.back), up(self.little));
        (self.from + at, R(b * c + l * s, l * c - b * s, up(self.ways[0])))
    }

    fn place(&self, along: f32, at: (f32, f32)) -> V { self.press(along, self.axis(along), at) }

    /// Inside a sharp elbow the flesh gives way, or one ring would come through the next.
    fn press(&self, along: f32, (middle, turn): (V, R), (x, y): (f32, f32)) -> V {
        let mut off = (turn.0 * x + turn.1 * y) * self.girth;
        if self.elbow.turn > 0. {
            let half = self.elbow.long() * 0.5;
            let from = (along - 2.).abs() * if along < 2. { self.wrist.long() + self.straight[0] + half } else { half + self.straight[1] } - half;
            let room = self.elbow.radius * 0.8 + from.max(0.) * 2.;
            let way = self.elbow.axis.cross(turn.2);
            let inward = off.dot(way);
            if inward > room * 0.5 {
                let kept = room * (0.5 + 0.5 * (1. - (-(inward - room * 0.5) / (room * 0.5)).exp()));
                off = off + way * (kept - inward);
            }
        }
        middle + off
    }


    fn rows(&self, cuts: &[Cut], skin: bool) -> Vec<V> {
        let pulls: Vec<V> = if skin { self.off.clone() }
            else { form().pulled.iter().map(|&(before, after, share)| self.off[before].lerp(self.off[after], share)).collect() };
        cuts.iter().flat_map(|cut| {
            let axis = self.axis(cut.along);
            let share = 1. - smooth(1., 1. + RIM, cut.along);
            cut.at.iter().zip(&pulls).map(move |(&at, &pull)| self.press(cut.along, axis, at) + pull * share)
        }).collect()
    }

    /// The places of the arm up to the shoulder, behind those of the hand, as `net` counts them. `put` brings a vertex to the world.
    /// `rim` has the hand's own vertices, which the skin begins with, so nothing can come between.
    fn lay(&self, places: &mut Vec<Vertex>, rim: &[Vertex], dyes: [[f32; 4]; 2], put: impl Fn(Vertex) -> Vertex) {
        let form = form();
        let wide = rim.len();
        places.extend(self.sheet(&form.skin, true).into_iter().enumerate().skip(wide).map(|(i, v)| {
            // The light goes over from the glove's own face to the arm's.
            let share = smooth(0., 1., (i / wide) as f32 / (form.skin.len() - 1) as f32);
            let mut v = put(v);
            v.normal = array(vector(rim[i % wide].normal).lerp(vector(v.normal), share).norm());
            v.color = rim[i % wide].color;
            v
        }));
        let cloth: Vec<Vertex> = self.sheet(&form.sleeve, false).into_iter().map(put).collect();
        let columns = form.sleeve[0].at.len();
        // The ring where one cloth meets the other is there in both colors.
        let turns = turns() * columns;
        for (rows, [r, g, b, gloss]) in [(0..turns + columns, dyes[1]), (turns..cloth.len(), dyes[0])] {
            places.extend(rows.map(|i| { let tone = form.tone[i]; Vertex { color: [tone * r, tone * g, tone * b, gloss], ..cloth[i] } }));
        }
    }

    /// A sheet of rings with the way each place of it looks.
    fn sheet(&self, cuts: &[Cut], skin: bool) -> Vec<Vertex> {
        let at = self.rows(cuts, skin);
        let wide = cuts[0].at.len();
        let across = self.girth * GRAIN;
        (0..at.len()).map(|i| {
            let (row, j) = (i / wide, i % wide);
            let [before, after] = [(j + wide - 1) % wide, (j + 1) % wide].map(|j| at[row * wide + j]);
            let [below, above] = [row.saturating_sub(1), (row + 1).min(cuts.len() - 1)].map(|row| at[row * wide + j]);
            let normal = (after - before).cross(above - below).norm() * self.side;
            let (x, y) = cuts[row].at[j];
            Vertex { at: array(at[i]), normal: array(normal), local: [x * across, y * across, cuts[row].along * GRAIN], color: [1.; 4], depth: super::CLOSE }
        }).collect()
    }

    /// The forearm over its sleeve, in the pose's own space, from the band at the wrist to the elbow, for what is worn there.
    pub(super) fn rings(&self) -> Vec<Ring> {
        form().sleeve.iter().skip(4).filter(|c| c.along < 2.).map(|cut| {
            let (at, turn) = self.axis(cut.along);
            let half = |of: fn(&(f32, f32)) -> f32| cut.at.iter().map(|p| of(p).abs()).fold(0., f32::max) * self.girth;
            // The little finger's side is the other way round in a mirror, and a frame is not.
            Ring { at, turn: R(turn.0, turn.2.cross(turn.0), turn.2), half: (half(|p| p.0), half(|p| p.1)), along: cut.along }
        }).collect()
    }
}

/// The first ring of the sleeve above which the cloth is that of the upper arm.
fn turns() -> usize { form().sleeve.windows(2).position(|c| (c[0].along + c[1].along) * 0.5 > UPPER).expect("a sleeve goes up to the shoulder") }

/// How a hand and its arm are made of places. `hand`: for each place of the hand the first corner of the glove that lies there. `rim`: which of
/// them the arm grows from. `order`: which place every corner of every face has, those of the hand first.
pub(super) struct Net { pub hand: Vec<u32>, rim: Vec<u32>, pub order: Vec<u32> }
pub(super) fn net(side: usize) -> &'static Net {
    static NETS: [OnceLock<Net>; 2] = [const { OnceLock::new() }; 2];
    NETS[side].get_or_init(|| {
        let (first, form) = (glove::first_corners(side), form());
        let (mut hand, mut of, mut order) = (vec![], vec![u32::MAX; first.len()], vec![]);
        for (i, &k) in first.iter().enumerate() {
            if k as usize == i { of[i] = hand.len() as u32; hand.push(k); }
            order.push(of[k as usize]);
        }
        let ring: Vec<u32> = rim(side).iter().map(|&i| of[first[i] as usize]).collect();
        let (skin, wide, columns) = (hand.len(), ring.len(), form.sleeve[0].at.len());
        let cloth = skin + (form.skin.len() - 1) * wide;
        let mut weave = |rows: usize, wide: usize, place: &dyn Fn(usize, usize, usize) -> usize| for row in 0..rows - 1 { for j in 0..wide {
            let k = (j + 1) % wide;
            order.extend(facing([place(row, row, j), place(row, row, k), place(row, row + 1, k), place(row, row + 1, j)], side == 1).map(|i| i as u32));
        } };
        weave(form.skin.len(), wide, &|_, row, j| if row == 0 { ring[j] as usize } else { skin + (row - 1) * wide + j });
        let turns = turns();
        weave(form.sleeve.len(), columns, &|face, row, j| cloth + (row + usize::from(face >= turns)) * columns + j);
        Net { hand, rim: ring, order }
    })
}

/// Grows an arm onto the hand whose places are in `places`. `eye` brings the pose's own space to the world.
pub(super) fn lay(places: &mut Vec<Vertex>, side: usize, joints: [V; 2], turn: R, radius: f32, dyes: [[f32; 4]; 2], (eye, fit): (V, R)) -> Arm {
    let rim: Vec<Vertex> = net(side).rim.iter().map(|&i| places[i as usize]).collect();
    // The view may be stretched, so the way back is no plain turn.
    let R(a, b, c) = fit;
    let whole = 1. / a.dot(b.cross(c));
    let back = |p: V| V(p.dot(b.cross(c)), p.dot(c.cross(a)), p.dot(a.cross(b))) * whole;
    let at: Vec<V> = rim.iter().map(|v| back(vector(v.at) - eye)).collect();
    let arm = Arm::new(&at, turn, joints, side, radius);
    let put = super::grip::Put::new(eye, fit);
    arm.lay(places, &rim, dyes, |v| put.on(v, [1.; 4]));
    arm
}

/// Where every corner that `net` has after those of the hand lies on the arm at rest, six to a piece. On the left it goes round the other way, as `Ring` does.
pub(super) fn spots(side: usize) -> &'static [Spot] {
    static SPOTS: [OnceLock<Vec<Spot>>; 2] = [const { OnceLock::new() }; 2];
    SPOTS[side].get_or_init(|| [&form().skin, &form().sleeve].into_iter().flat_map(|cuts| {
        let wide = cuts[0].at.len();
        (0..(cuts.len() - 1) * wide).flat_map(move |i| {
            let (row, j) = (i / wide, i % wide);
            let k = (j + 1) % wide;
            facing([row * wide + j, row * wide + k, (row + 1) * wide + k, (row + 1) * wide + j], side == 1).map(|i| {
                let (x, y) = cuts[i / wide].at[i % wide];
                let round = if side == 0 { -y } else { y }.atan2(x) / TAU;
                Spot { along: cuts[i / wide].along, round: round.rem_euclid(1.) }
            })
        })
    }).collect())
}

/// Where the hand's rim is in the list of vertices it is drawn from.
pub(super) fn rim(side: usize) -> &'static [usize] {
    static RIM: [OnceLock<Vec<usize>>; 2] = [const { OnceLock::new() }; 2];
    RIM[side].get_or_init(|| edge(side).iter().map(|e| e.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::grip::{away, Hold, Sleeve, hold};
    use gem_core::ether::Body;
    use gem_matter::{Act, Figure, hands, moves, pose};

    const HELD: [(Figure, Hold); 6] = [(Figure::ArmSword, Hold::Sword), (Figure::ArmMaul, Hold::Maul), (Figure::ArmGreatsword, Hold::Greatsword),
        (Figure::ArmAxe, Hold::Axe), (Figure::ArmSpear, Hold::Spear), (Figure::ArmPick, Hold::Pick)];
    const DELVERS: [Figure; 5] = [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim];
    /// The sharpest elbow that the sleeve is tried with.
    const SHARP: f32 = 2.2;
    const STROKES: [Act; 6] = [Act::Attack, Act::Charge, Act::Open, Act::Stir, Act::Carry, Act::Dive];

    /// The hand and the arm as a moment of a stroke draws them, without a camera, and how many vertices of that are the hand's.
    fn drawn(f: Figure, hold: Hold, side: usize, act: Act, t: f32) -> Option<(Vec<V>, usize)> {
        let (palm, cuff) = hands::limb_anchors(f)[side]?;
        let (mut posed, mut parts, mut scratch, mut mesh) = (vec![], vec![], vec![], super::super::flesh::Flesh::default());
        pose(f, act, t, &mut posed);
        moves::arm_in_view(side, posed[palm], hold.wrist(side, away(f, side, posed[palm])), posed[cuff], &mut parts);
        let sleeve = Sleeve::of(&Body::whole(Figure::OwnLimbs), side).unwrap();
        assert!(sleeve.draw(&mut mesh, &mut scratch, hold, side, posed[palm], posed[cuff], &parts,
            &|v| v, V::default(), V::default(), None, (0., 1., (0., 0.))));
        Some((mesh.faces().iter().map(|v| vector(v.at)).collect(), glove::corners(side).count()))
    }

    /// An arm on a resting glove, whose elbow is bent by so much towards `to`.
    fn bent(side: usize, by: f32, to: f32) -> Arm {
        let sign = if side == 0 { -1. } else { 1. };
        let hand = glove::vertices(glove::Shape::Sword, side, false, 0.034);
        let rim: Vec<V> = rim(side).iter().map(|&i| vector(hand[i].at)).collect();
        let elbow = V(-0.62, 0.08 * sign, -0.12);
        let on = (elbow - V(-0.15, 0.06 * sign, 0.)).norm();
        let across = about(on.cross(V(0., 0., 1.)).norm(), on, to * sign) * sign;
        Arm::new(&rim, R::ID, [elbow + about(on, across, by * sign) * 0.33, elbow], side, 0.09)
    }

    #[test]
    fn the_arm_grows_out_of_the_hand_without_a_gap() {
        for (f, hold) in HELD {
            for act in STROKES {
                for (side, i) in (0..2).flat_map(|side| (0..=12).map(move |i| (side, i))) {
                    let Some((mesh, hand)) = drawn(f, hold, side, act, i as f32 / 12.) else { continue };
                    let around = rim(side).len();
                    assert_eq!(mesh.len() - hand, spots(side).len());
                    for (j, at) in rim(side).iter().enumerate() {
                        // Two pieces of skin meet the glove in each of its corners.
                        let met = mesh[hand..hand + around * 6].iter().filter(|p| **p == mesh[*at]).count();
                        assert!(met >= 3, "{f:?} {act:?} {i} side {side}: corner {j} of the glove has {met} of the arm's");
                    }
                }
            }
        }
    }

    #[test]
    fn the_edge_of_the_glove_is_one_ring_round_the_wrist() {
        for side in 0..2 {
            let hand = glove::vertices(glove::Shape::Sword, side, false, 0.034);
            let ring = rim(side);
            for (i, &a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                let joined = hand.chunks_exact(3).any(|t| [a, b].iter().all(|&i| t.iter().any(|v| v.at == hand[i].at)));
                assert!(joined, "side {side}: corners {i} and the next of {} are not neighbours", ring.len());
            }
        }
    }

    #[test]
    fn no_place_on_the_arm_leaps_during_a_stroke() {
        for who in DELVERS {
            let _view = moves::near_view(who);
            for ((f, hold), side) in HELD[..2].iter().copied().flat_map(|h| [(h, 0), (h, 1)]) {
                for act in STROKES {
                    let mut last: Option<Vec<V>> = None;
                    for i in 0..=240 {
                        let Some((mesh, hand)) = drawn(f, hold, side, act, i as f32 / 240.) else { break };
                        if let Some(last) = &last {
                            let far = |from: usize, to: usize| mesh[from..to].iter().zip(&last[from..to]).map(|(a, b)| (*a - *b).len()).fold(0., f32::max);
                            let (hand, arm) = (far(0, hand), far(hand, mesh.len()));
                            assert!(arm < hand * 3. + 0.012, "{who:?} {f:?} {act:?} {i} side {side}: the arm goes {arm:.3} while the hand goes {hand:.3}");
                        }
                        last = Some(mesh);
                    }
                }
            }
        }
    }

    #[test]
    fn no_stroke_bends_the_elbow_further_than_the_sleeve_is_asked_to_go() {
        let mut most = 0f32;
        let (mut posed, mut parts) = (vec![], vec![]);
        for who in DELVERS {
            let _view = moves::near_view(who);
            for ((f, _), side) in HELD.into_iter().flat_map(|h| [(h, 0), (h, 1)]) {
                let Some((palm, cuff)) = hands::limb_anchors(f)[side] else { continue };
                let sleeve = Sleeve::of(&Body::whole(Figure::OwnLimbs), side).unwrap();
                for (act, i) in STROKES.into_iter().chain([Act::Idle, Act::Walk, Act::Cast]).flat_map(|act| (0..=120).map(move |i| (act, i))) {
                    pose(f, act, i as f32 / 120., &mut posed);
                    moves::arm_in_view(side, posed[palm], hold(f).unwrap().wrist(side, away(f, side, posed[palm])), posed[cuff], &mut parts);
                    let [shoulder, elbow, wrist] = sleeve.places(&parts);
                    let (lower, upper) = (elbow - wrist, shoulder - elbow);
                    most = most.max(lower.cross(upper).len().atan2(lower.dot(upper)));
                }
            }
        }
        println!("bent by {most:.2} at most");
        assert!(most < SHARP, "a stroke bends the elbow by {most:.2}");
    }

    #[test]
    fn a_sharp_elbow_never_turns_the_sleeve_inside_out() {
        let form = form();
        let wide = form.sleeve[0].at.len();
        for (side, by, to) in (0..2).flat_map(|s| [0., 0.4, 1., 1.6, 2., SHARP].into_iter().flat_map(move |by| [0., 1.5, 3., 4.5].map(|to| (s, by, to)))) {
            let arm = bent(side, by, to);
            let at = arm.rows(&form.sleeve, false);
            // The first rings are the hem, which is folded in.
            for row in 4..form.sleeve.len() - 1 {
                let along = (form.sleeve[row].along + form.sleeve[row + 1].along) * 0.5;
                let middle = arm.axis(along).0;
                for j in 0..wide {
                    let k = (j + 1) % wide;
                    let [a, b, c, d] = [row * wide + j, row * wide + k, (row + 1) * wide + k, (row + 1) * wide + j].map(|i| at[i]);
                    for [a, b, c] in [[a, b, c], [a, c, d]] {
                        let out = (b - a).cross(c - a).norm() * arm.side;
                        let from = ((a + b + c) * (1. / 3.) - middle).norm();
                        assert!(out.dot(from) > 0., "side {side}, bent {by} to {to}: ring {row} at {along:.2}, column {j} looks in: {:.2}", out.dot(from));
                    }
                }
            }
        }
    }

    #[test]
    fn the_left_arm_is_the_right_one_in_a_mirror() {
        for (by, to) in [(0., 0.), (0.7, 1.), (1.9, 4.)] {
            let [left, right] = [bent(0, by, to), bent(1, by, to)].map(|arm| arm.rows(&form().sleeve, false));
            for (i, (l, r)) in left.iter().zip(&right).enumerate() {
                assert!((*l - V(r.0, -r.1, r.2)).len() < 0.0005, "bent {by}: place {i} is at {l:?} and {r:?}");
            }
        }
    }

    #[test]
    fn the_forearm_narrows_to_a_wrist_that_is_smaller_than_the_hand() {
        for side in 0..2 {
            let rings = bent(side, 0.6, 1.).rings();
            let girth = |r: &Ring| r.half.0 + r.half.1;
            let widest = rings.iter().map(girth).fold(0., f32::max);
            assert!(girth(&rings[0]) < widest * 0.75, "{:.3} at the wrist and {widest:.3} at the widest", girth(&rings[0]));
            for ring in &rings {
                let R(a, b, c) = ring.turn;
                assert!((a.cross(b) - c).len() < 0.001 && (1. ..2.).contains(&ring.along));
            }
        }
    }
}
