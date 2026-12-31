//! The first-person hand in its leather glove, grown from rules when it is first drawn. Coordinates are in the grip frame: the haft
//! lies along the third axis, the fingers point along the first and the back of the right hand looks along the second.
//! The skin is one cage of ovals round the bones, rounded off once. A pose is a few angles of the joints, and fingers that close
//! on something find theirs by lying down on it. What moves the whole hand is the business of `grip`, and the arm that of `arm`.

use super::{Vertex, array, held::Held, spot::Spot};
use gem_matter::{V, lerp, smooth};
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// How the hand is closed. The open hand is common to all of them, but for the one that lets go of a string.
#[derive(Clone, Copy)]
pub(super) enum Shape { Maul = 1, Greatsword, Sword, Axe, Knife, Spear, Bill, Pick, Staff, Flail, Shield, Lantern, Torch,
    Bow, Nock, NockRelease, CrossbowTrigger, CrossbowBrace, CrossbowHook, CrossbowPinch, Fist, Trigger, GunSupport, Horn, Rod }
/// How many there are, with the open hand.
pub(super) const SHAPES: usize = Shape::Rod as usize + 1;

impl Shape {
    pub(super) fn along(self) -> f32 {
        match self { Self::Knife | Self::Torch => 0.84, Self::Flail => 0.92, Self::Lantern | Self::Rod => 0.89, _ => 1. }
    }
}

const FINGERS: usize = 4;
const THUMB: usize = 4;
/// Corners round a finger, and the first of them on its back.
const SIDES: usize = 8;

/// A finger: where its knuckle is on the open hand, how far it leans to the thumb's side at rest, how long its three bones are, and
/// how thick it is against the middle one.
struct Finger { knuckle: V, fan: f32, bones: [f32; 3], thick: f32 }
const HAND: [Finger; FINGERS] = [
    Finger { knuckle: V(0.028, 0.110, 0.054), fan: 0.07, bones: [0.070, 0.044, 0.036], thick: 0.97 },
    Finger { knuckle: V(0.034, 0.111, 0.0155), fan: -0.02, bones: [0.077, 0.049, 0.038], thick: 1. },
    Finger { knuckle: V(0.024, 0.107, -0.021), fan: -0.10, bones: [0.071, 0.045, 0.037], thick: 0.94 },
    Finger { knuckle: V(0.004, 0.098, -0.054), fan: -0.18, bones: [0.055, 0.034, 0.032], thick: 0.82 },
];

/// An oval round a bone: which bone and how far down it, half as wide, and how far it stands out on the back and on the palm's side.
struct Oval { bone: usize, down: f32, wide: f32, back: f32, palm: f32 }
const fn oval(bone: usize, down: f32, wide: f32, back: f32, palm: f32) -> Oval { Oval { bone, down, wide, back, palm } }
/// A finger from its root to the tip. It is thick at the joints on its back, and has its pads between them.
const FINGER: [Oval; 8] = [
    oval(0, 0.56, 0.0182, 0.0155, 0.0165),
    oval(0, 0.86, 0.0190, 0.0168, 0.0140),
    oval(1, 0.18, 0.0190, 0.0166, 0.0136),
    oval(1, 0.52, 0.0168, 0.0130, 0.0152),
    oval(1, 0.86, 0.0172, 0.0142, 0.0126),
    oval(2, 0.22, 0.0168, 0.0134, 0.0126),
    oval(2, 0.62, 0.0152, 0.0105, 0.0135),
    oval(2, 0.92, 0.0098, 0.0060, 0.0088),
];

/// The thumb: the joint in its mound, which way it points at rest and which way its nail looks, and its bones.
const ROOT: V = V(-0.092, 0.080, 0.046);
const POINTS: V = V(0.64, -0.55, 0.54);
const NAIL: V = V(-0.60, 0.10, 0.80);
const THUMB_BONES: [f32; 3] = [0.076, 0.048, 0.042];
/// The web from the thumb to the forefinger reaches further along the thumb than the leather on its other side: how far its first
/// rings lean for that, against their width.
const LEANS: [f32; 2] = [0.40, 0.12];
const THUMB_OVALS: [Oval; 6] = [
    oval(0, 0.94, 0.0232, 0.0208, 0.0220),
    oval(1, 0.40, 0.0190, 0.0165, 0.0180),
    oval(1, 0.84, 0.0195, 0.0168, 0.0155),
    oval(2, 0.22, 0.0195, 0.0152, 0.0155),
    oval(2, 0.62, 0.0182, 0.0118, 0.0160),
    oval(2, 0.93, 0.0120, 0.0062, 0.0100),
];

/// The palm cut across: where, half as thick, how high the middle of it lies, and its edges on the side of the little finger and of the thumb.
struct Cut { x: f32, thick: f32, y: f32, little: f32, thumb: f32 }
const PALM: [Cut; 6] = [
    Cut { x: -0.146, thick: 0.034, y: 0.085, little: -0.045, thumb: 0.060 },
    Cut { x: -0.118, thick: 0.034, y: 0.089, little: -0.053, thumb: 0.071 },
    Cut { x: -0.086, thick: 0.032, y: 0.092, little: -0.061, thumb: 0.086 },
    Cut { x: -0.054, thick: 0.030, y: 0.095, little: -0.067, thumb: 0.092 },
    Cut { x: -0.020, thick: 0.027, y: 0.099, little: -0.072, thumb: 0.086 },
    Cut { x: 0.012, thick: 0.024, y: 0.104, little: -0.075, thumb: 0.077 },
];
/// How square the palm is cut: an oval has 2.
const SQUARE: f32 = 2.5;
/// How much lower the hand lies at its edges, on the side of the little finger and of the thumb.
const ARCH: (f32, f32) = (0.016, 0.016);

/// What stands out on the palm, or lies in it: where, how far it reaches, and how high it is on the back or on the palm's side.
struct Mound { x: f32, z: f32, long: f32, wide: f32, back: f32, palm: f32 }
const MOUNDS: [Mound; 3] = [
    // The ball of the thumb, and the one across from it.
    Mound { x: -0.070, z: 0.048, long: 0.045, wide: 0.030, back: 0., palm: 0.020 },
    Mound { x: -0.075, z: -0.044, long: 0.050, wide: 0.024, back: 0., palm: 0.006 },
    // The hollow between them.
    Mound { x: -0.030, z: 0.004, long: 0.045, wide: 0.030, back: 0., palm: -0.007 },
];
/// How high a knuckle stands, how far it reaches, and how deep it is between two of them.
const KNUCKLE: (f32, f32) = (0.0050, 0.016);
/// Where the leather between two fingers ends: before the knuckles by so much, and at the outer edges by less.
const WEBS: [f32; 5] = [0.026, 0.036, 0.032, 0.028, 0.022];

/// Over how much of the skin a joint bends, to each side of it: at the knuckle, in the middle and before the tip.
const BENDS: [f32; 3] = [0.027, 0.016, 0.012];
const THUMB_BENDS: [f32; 2] = [0.020, 0.015];
/// A corner of the cage grows by this, because rounding it off takes as much away again.
const ROUNDED: f32 = 1. / 0.925;

/// The angles of one finger: forward at each of its three joints, and to the thumb's side.
type Bent = [f32; 4];
/// A pose. `haft`: how thick what is held is, against the radius of the grip, or 0. `sits`: how far the palm settles down on it.
/// `thumb`: how it is turned about its root, along and by the length of that, and forward at its two joints.
struct Pose { haft: f32, sits: f32, fingers: [Option<Bent>; FINGERS], thumb: [f32; 5] }

/// A place on the skin at rest. `on`: how much of it belongs to each finger, and to the thumb at last. `down`: how far it is from the
/// knuckle towards the tip, and `thumb` from the root of the thumb. `turns`: how much of the thumb's turn it takes along.
#[derive(Clone, Copy, Default)]
struct Place { at: V, on: [f32; FINGERS + 1], down: f32, thumb: f32, turns: f32 }

impl Place {
    fn add(self, o: Place, k: f32) -> Place {
        Place { at: self.at + o.at * k, on: std::array::from_fn(|i| self.on[i] + o.on[i] * k), down: self.down + o.down * k, thumb: self.thumb + o.thumb * k, turns: self.turns + o.turns * k }
    }
}
fn mean(of: &[Place]) -> Place { of.iter().fold(Place::default(), |m, &p| m.add(p, 1. / of.len() as f32)) }

/// Turns `v` about an axis of length 1.
fn about(v: V, axis: V, by: f32) -> V {
    let (s, c) = by.sin_cos();
    v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1. - c))
}
fn bell(x: f32) -> f32 { (-x * x).exp() }

/// Which way a finger points at rest, and the thumb with the way its nail looks.
fn points(f: &Finger) -> V { let (s, c) = f.fan.sin_cos(); V(c, 0., s) }
fn thumb() -> (V, V) { let d = POINTS.norm(); (d, (NAIL - d * NAIL.dot(d)).norm()) }

struct Skin { at: Vec<Place>, faces: Vec<[usize; 4]> }
impl Skin {
    fn join(&mut self, low: &[usize], high: &[usize]) {
        for k in 0..low.len() { let j = (k + 1) % low.len(); self.faces.push([low[k], high[k], high[j], low[j]]); }
    }
}

/// The back of the hand has two corners to a finger, one on its ridge and one between it and the next, and so has the palm.
const ACROSS: usize = FINGERS * 2 + 1;
const AROUND: usize = ACROSS * 2 + 2;

/// The ring round the palm at the `row`th cut, from the thumb's side over the back to the little finger and home through the palm.
fn palm(row: usize) -> [Place; AROUND] {
    let last = &PALM[PALM.len() - 1];
    std::array::from_fn(|k| {
        let edge = k == ACROSS || k == AROUND - 1;
        let back = k < ACROSS;
        let i = if back { k } else if k == ACROSS { ACROSS - 1 } else { (ACROSS * 2 - k).min(ACROSS - 1) };
        // Where that corner is across the knuckles, and the same share of the way across further back.
        let of = |i: usize| HAND[i.min(FINGERS - 1)].knuckle;
        let (f, ridge) = (i / 2, i % 2 == 1);
        let z = if i == 0 { of(0).2 + 0.014 } else if i == ACROSS - 1 { of(FINGERS - 1).2 - 0.013 } else if ridge { of(f).2 } else { (of(f - 1).2 + of(f).2) * 0.5 };
        let z = if edge { if k == ACROSS { last.little } else { last.thumb } } else { z };
        let share = (z - last.little) / (last.thumb - last.little);
        let mut on = [0.; FINGERS + 1];
        if ridge { on[f] = 1.; } else if i == 0 { on[0] = 1.; } else if i == ACROSS - 1 { on[FINGERS - 1] = 1.; } else { on[f - 1] = 0.5; on[f] = 0.5; }
        let knuckle = (0..FINGERS).fold(V::default(), |m, n| m + of(n) * on[n]);
        // The last three rings follow the knuckles: behind them, over them, and where the fingers part.
        let web = if ridge { (WEBS[f] + WEBS[f + 1]) * 0.5 + 0.004 } else { WEBS[i / 2] };
        let ending = PALM.len() - 1;
        let (cut, x) = if row < ending { (&PALM[row], PALM[row].x) } else { (last, knuckle.0 + [-0.012, 0.010, web][row - ending]) };
        let front = smooth(last.x - 0.03, last.x + 0.01, x);
        let z = lerp(cut.little + (cut.thumb - cut.little) * share, z, front);
        let q = (share * 2. - 1.).clamp(-1., 1.);
        let round = if edge { 0. } else { (1. - q.abs().powf(SQUARE)).powf(1. / SQUARE) };
        // The knuckles make the arch themselves, and further back it is that of the wrist.
        let y = lerp(cut.y - q * q * smooth(-0.15, -0.07, x) * if q < 0. { ARCH.0 } else { ARCH.1 }, knuckle.1 - 0.002, front);
        let thick = lerp(cut.thick, 0.0185, front);
        let mut y = if back { y + thick * round } else { y - thick * round };
        for m in &MOUNDS { let high = bell((x - m.x) / m.long) * bell((z - m.z) / m.wide); y += if edge { 0. } else if back { m.back } else { -m.palm } * high; }
        let past = x - knuckle.0;
        if back && !edge {
            let near = bell(past / KNUCKLE.1);
            y += if ridge { KNUCKLE.0 * near } else if i % (ACROSS - 1) == 0 { -0.002 * near } else { -KNUCKLE.0 * 0.7 * near };
        }
        // Between two fingers the leather dips, more on the back than in the palm.
        if row == ending + 2 && !ridge && !edge && i % (ACROSS - 1) != 0 { y = lerp(y, knuckle.1, if back { 0.45 } else { 0.25 }); }
        let at = V(x, y, z);
        // What lies near the bone in the ball of the thumb goes along with it.
        let way = at - ROOT;
        let far = way.dot(thumb().0).clamp(0., THUMB_BONES[0]);
        let turns = 0.85 * smooth(0.095, 0.020, (way - thumb().0 * far).len()) * smooth(-0.02, 0.060, way.dot(thumb().0));
        Place { at, on, down: past, thumb: way.dot(thumb().0), turns }
    })
}

/// The cage, before it is rounded off. Every ring goes round the same way, so every face looks out.
fn cage() -> Skin {
    let mut skin = Skin { at: vec![], faces: vec![] };
    let rows = PALM.len() + 2;
    for row in 0..rows { skin.at.extend(palm(row)); }
    // The thumb grows out of a hole of six faces, between the rings of these numbers.
    const HOLE: usize = 2;
    let at = |row: usize, k: usize| row * AROUND + (k + AROUND) % AROUND;
    for row in 0..rows - 1 {
        for k in 0..AROUND {
            if (HOLE..HOLE + 2).contains(&row) && (AROUND - 4..AROUND - 1).contains(&k) { continue; }
            skin.faces.push([at(row, k), at(row + 1, k), at(row + 1, k + 1), at(row, k + 1)]);
        }
    }
    let side = AROUND - 1;
    let rim = [(HOLE, side - 3), (HOLE, side - 2), (HOLE, side - 1), (HOLE, side), (HOLE + 1, side), (HOLE + 2, side), (HOLE + 2, side - 1), (HOLE + 2, side - 2),
        (HOLE + 2, side - 3), (HOLE + 1, side - 3)]
        .map(|(row, k)| at(row, k));

    // Between two fingers one corner lies halfway through the hand, and belongs to both.
    let web: [usize; FINGERS + 1] = std::array::from_fn(|n| match n {
        0 => at(rows - 1, side),
        FINGERS => at(rows - 1, ACROSS),
        _ => {
            let (a, b) = (at(rows - 1, n * 2), at(rows - 1, ACROSS * 2 - n * 2));
            let mut p = mean(&[skin.at[a], skin.at[b]]);
            p.at.0 += 0.003;
            skin.at.push(p);
            skin.at.len() - 1
        }
    });
    for (n, f) in HAND.iter().enumerate() {
        let (back, low) = (n * 2, ACROSS * 2 - n * 2);
        // From the ridge towards the little finger, and round.
        let root = [at(rows - 1, back + 1), at(rows - 1, back + 2), web[n + 1], at(rows - 1, low - 2), at(rows - 1, low - 1), at(rows - 1, low), web[n], at(rows - 1, back)];
        let d = points(f);
        let mut on = [0.; FINGERS + 1];
        on[n] = 1.;
        grow(&mut skin, &root, |_, k| k as f32 * TAU / SIDES as f32, (f.knuckle, d, V(0., 1., 0.)), &f.bones, &FINGER, f.thick, on);
    }
    let (d, nail) = thumb();
    let mut on = [0.; FINGERS + 1];
    on[THUMB] = 1.;
    // The corners of the hole lie round the thumb as they come, and further on its own lie evenly.
    let across = nail.cross(d);
    let turned = |p: &Place| { let off = p.at - ROOT; off.dot(across).atan2(off.dot(nail)) };
    let step = TAU / rim.len() as f32;
    let (x, y) = rim.iter().enumerate().fold((0f32, 0f32), |(x, y), (k, &i)| { let (s, c) = (turned(&skin.at[i]) - k as f32 * step).sin_cos(); (x + c, y + s) });
    let first = y.atan2(x);
    let own = rim.map(|i| turned(&skin.at[i]));
    grow(&mut skin, &rim, |ring, k| {
        let even = first + k as f32 * step;
        let off = (own[k] - even + PI).rem_euclid(TAU) - PI;
        even + off * if ring == 0 { 0.5 } else { 0. }
    }, (ROOT, d, nail), &THUMB_BONES, &THUMB_OVALS, 1., on);
    // The two corners in the middle of the hole are on no face.
    let mut own = vec![usize::MAX; skin.at.len()];
    let mut at = vec![];
    for i in skin.faces.iter_mut().flatten() {
        if own[*i] == usize::MAX { own[*i] = at.len(); at.push(skin.at[*i]); }
        *i = own[*i];
    }
    Skin { at, faces: skin.faces }
}

/// Grows a finger out of a ring of the cage. `turned`: where the corners of its rings lie, as an angle from the back of it.
fn grow(skin: &mut Skin, root: &[usize], turned: impl Fn(usize, usize) -> f32, (knuckle, d, back): (V, V, V), bones: &[f32; 3], ovals: &[Oval], thick: f32, on: [f32; FINGERS + 1]) {
    let across = back.cross(d);
    let sides = root.len();
    let mut last = root.to_vec();
    let put = |skin: &mut Skin, down: f32, off: V| {
        let place = Place { at: knuckle + d * down + off, on, down, ..Place::default() };
        // No finger bends what is on the thumb.
        skin.at.push(if on[THUMB] > 0. { Place { down: -0.05, thumb: down, turns: smooth(-0.02, 0.085, down), ..place } } else { place });
        skin.at.len() - 1
    };
    // The way across to the forefinger, for the thumb.
    let web = HAND[0].knuckle - knuckle;
    let web = if on[THUMB] > 0. { (web - d * web.dot(d)).norm() } else { V::default() };
    for (i, o) in ovals.iter().enumerate() {
        let down = bones[..o.bone].iter().sum::<f32>() + bones[o.bone] * o.down;
        let ring: Vec<usize> = (0..sides).map(|k| {
            let (s, c) = turned(i, k).sin_cos();
            let off = (across * (s * o.wide) + back * (c * if c > 0. { o.back } else { o.palm })) * (ROUNDED * thick);
            put(skin, down + off.dot(web) * LEANS.get(i).unwrap_or(&0.), off)
        }).collect();
        // The thumb's mound goes over from the palm to its first ring.
        if i == 0 && on[THUMB] > 0. {
            let half: Vec<usize> = (0..sides).map(|k| { let p = mean(&[skin.at[last[k]], skin.at[ring[k]]]); skin.at.push(p); skin.at.len() - 1 }).collect();
            skin.join(&last, &half);
            last = half;
        }
        skin.join(&last, &ring);
        last = ring;
    }
    let end = put(skin, bones.iter().sum::<f32>() + 0.002, back * -0.002);
    for k in (0..sides).step_by(2) { skin.faces.push([end, last[(k + 2) % sides], last[k + 1], last[k]]); }
}

/// Rounds a cage off once, after Catmull and Clark: every face becomes four.
fn rounded(cage: &Skin) -> Skin {
    let n = cage.at.len();
    let mut at = vec![Place::default(); n];
    let middles: Vec<Place> = cage.faces.iter().map(|f| mean(&f.map(|i| cage.at[i]))).collect();
    // Every edge with the faces on it, in an order that is always the same.
    let mut edges: Vec<(usize, usize, usize)> = cage.faces.iter().enumerate()
        .flat_map(|(k, f)| (0..4).map(move |i| { let (a, b) = (f[i], f[(i + 1) % 4]); (a.min(b), a.max(b), k) })).collect();
    edges.sort_unstable();
    let mut ends: Vec<(usize, usize)> = edges.iter().map(|e| (e.0, e.1)).collect();
    ends.dedup();
    let first_edge = n + middles.len();
    // Of every corner: its faces, its edges, and those of them that are open.
    let mut faces = vec![(Place::default(), 0.); n];
    for (f, &m) in cage.faces.iter().zip(&middles) { for &i in f { faces[i] = (faces[i].0.add(m, 1.), faces[i].1 + 1.); } }
    let mut halves = vec![Place::default(); n];
    let mut open = vec![(Place::default(), 0.); n];
    at.extend(&middles);
    for &(a, b) in &ends {
        let half = mean(&[cage.at[a], cage.at[b]]);
        let from = edges.partition_point(|e| (e.0, e.1) < (a, b));
        let on: Vec<Place> = edges[from..].iter().take_while(|e| (e.0, e.1) == (a, b)).map(|e| middles[e.2]).collect();
        at.push(if on.len() == 2 { mean(&[half, mean(&on)]) } else { half });
        for i in [a, b] {
            halves[i] = halves[i].add(half, 1.);
            if on.len() == 1 { open[i] = (open[i].0.add(half, 1.), open[i].1 + 1.); }
        }
    }
    for i in 0..n {
        let was = cage.at[i];
        at[i] = if open[i].1 > 0. { mean(&[was, Place::default().add(open[i].0, 1. / open[i].1)]) } else {
            let k = faces[i].1;
            Place::default().add(faces[i].0, 1. / (k * k)).add(halves[i], 2. / (k * k)).add(was, (k - 3.) / k)
        };
    }
    let edge = |a: usize, b: usize| first_edge + ends.binary_search(&(a.min(b), a.max(b))).expect("an edge");
    let faces = cage.faces.iter().enumerate().flat_map(|(k, f)| {
        let k = n + k;
        (0..4).map(move |i| (k, f[i], f[(i + 1) % 4], f[(i + 3) % 4]))
    }).map(|(k, a, next, before)| [a, edge(a, next), k, edge(before, a)]).collect();
    Skin { at, faces }
}

/// How thick the flesh of a finger is between each of its bones and the haft, and how far each of its joints can bend.
const FLESH: [f32; 3] = [0.0155, 0.0140, 0.0130];
const MOST: [f32; 3] = [1.6, 1.9, 1.3];
/// Where the middle of the haft lies under the open hand.
const OPEN: f32 = 0.046;

/// A finger that closes on a haft: every bone comes down until it lies on it.
fn closed(f: &Finger, radius: f32, haft: f32, sits: f32) -> Bent {
    let (mut x, mut y) = (f.knuckle.0, f.knuckle.1 + radius - OPEN - sits);
    let mut way = 0.;
    let mut bent = [0.; 4];
    for k in 0..3 {
        let to = y.atan2(-x) - ((haft + FLESH[k] * f.thick) / x.hypot(y)).min(1.).asin();
        let by = (to - way + 1.).rem_euclid(TAU) - 1.;
        bent[k] = by.clamp(0., MOST[k]);
        way += bent[k];
        x += way.cos() * f.bones[k];
        y -= way.sin() * f.bones[k];
    }
    bent
}

/// A finger that closes on something that is not round: the same, on the thing as it is where that finger lies. A knuckle also
/// gives a little backwards, where a wide thing lies across the whole hand.
fn lies_on(f: &Finger, lift: f32, held: &Held) -> Bent {
    const STEP: f32 = 0.05;
    let (mut x, mut y) = (f.knuckle.0, f.knuckle.1 + lift);
    let mut way = 0.;
    let mut bent = [0.; 4];
    for k in 0..3 {
        let end = |by: f32| V((way + by).cos(), -(way + by).sin(), 0.) * f.bones[k];
        let touches = |by: f32| [0.3, 0.6, 1.].iter().any(|&t| [-0.007, 0.007].iter()
            .any(|&beside| held.far(V(x, y, f.knuckle.2 + beside) + end(by) * t) < FLESH[k] * f.thick));
        let mut by = if k == 0 { -GIVES } else { 0. };
        while by < MOST[k] && !touches(by + STEP) { by += STEP; }
        // As near as it comes within that step.
        let mut step = STEP;
        for _ in 0..5 { step *= 0.5; if !touches(by + step) { by += step; } }
        bent[k] = by.min(MOST[k]);
        way += bent[k];
        x += way.cos() * f.bones[k];
        y -= way.sin() * f.bones[k];
    }
    bent
}
/// How far a knuckle bends back.
const GIVES: f32 = 0.30;

/// A finger that lays the pad of its tip on the front of a trigger, wherever that is before the knuckle.
fn pulls(f: &Finger, lift: f32, [root, end]: [V; 2]) -> Bent {
    // The pad is so far down the last bone, and that bends less than the one before it.
    const PAD: f32 = 0.55;
    const LESS: f32 = 0.6;
    let to = root.lerp(end, PULLED) - f.knuckle - V(0., lift, 0.);
    let (x, y) = (to.0.hypot(to.2) + FLESH[2] + TRIGGER, to.1);
    let at = |by: f32| {
        let (b, c) = (by, by * (1. + LESS));
        (f.bones[0] + f.bones[1] * b.cos() + f.bones[2] * PAD * c.cos(), -f.bones[1] * b.sin() - f.bones[2] * PAD * c.sin())
    };
    let (mut by, mut step) = (0., MOST[1] * 0.5);
    for _ in 0..12 { let (a, b) = at(by + step); if a.hypot(b) > x.hypot(y) { by += step; } step *= 0.5; }
    let (a, b) = at(by);
    [b.atan2(a) - y.atan2(x), by, by * LESS, to.2.atan2(to.0)]
}
/// The thumb laid back, out of the way of what the hand goes to: under a barrel, and at a trigger.
const CLEAR: [[f32; 5]; 2] = [[-0.17, 0.21, 0.71, 0.84, 0.73], [0.64, 0.14, -0.34, 0.05, 0.62]];
/// How far down a trigger the finger lies, and how thick that is there, from its middle.
const PULLED: f32 = 0.62;
const TRIGGER: f32 = 0.010;

/// Where the hand goes from where it was posed, to lie on something wide: its far edge comes to where the fingers can turn round
/// it, the forefinger to just below the trigger, and the palm down on it.
pub(super) fn settled(held: &Held, shape: Shape, radius: f32) -> V {
    let pose = &POSES[shape as usize];
    let edge = (0..=80).map(|i| 0.16 - i as f32 * 0.004)
        .find(|&x| (-12..=12).any(|j| held.far(V(x, j as f32 * 0.01, HAND[1].knuckle.2)) < 0.)).unwrap_or(ROUND);
    let mut by = V(edge - ROUND, 0., held.pull().map_or(0., |[_, end]| end.2 - HAND[0].knuckle.2 - BELOW));
    let lift = radius - OPEN - pose.sits;
    // Down from well off it, to where the first of these touches. A stock too thick to go between the thumb and the forefinger has
    // the hand further back.
    for _ in 0..BACKS {
        let touches = |y: f32| HAND.iter().any(|f| [-0.085, -0.045, -0.005].iter().any(|&back| {
            held.far(V(by.0, 0., by.2) + f.knuckle + V(back, lift + y, 0.)) < PALM_FLESH
        }));
        let (mut y, mut step) = (0.12, 0.12);
        for _ in 0..10 { if !touches(y - step) { y -= step; } else { step *= 0.5; } }
        by.1 = y;
        if held.pull().is_none() || held.far(by + WEB + V(0., lift, 0.)) > -0.003 { break; }
        by.0 -= 0.003;
    }
    by
}
/// How far before the open hand's middle the far edge of a wide thing lies, how far the forefinger is below the trigger when it is
/// straight, and how thick the hand is from the knuckles' height to the palm.
const ROUND: f32 = 0.080;
const BELOW: f32 = 0.048;
const PALM_FLESH: f32 = 0.026;
/// The leather between the thumb and the forefinger, and how many steps back it may push the hand.
const BACKS: usize = 9;
const WEB: V = V(-0.018, 0.066, 0.066);

/// How much of a joint's angle a place takes along that is so far past it. It is the angle that is shared out, so the back of a
/// bent joint stays round.
fn share(past: f32, over: f32) -> f32 { smooth(-over, over, past) }

impl Pose {
    /// Where a place on the skin is in this pose, with the haft along the third axis.
    fn go(&self, fingers: &[Bent; FINGERS], radius: f32, p: &Place) -> V {
        let mut at = p.at;
        for (n, f) in HAND.iter().enumerate() {
            if p.on[n] <= 0.001 || p.down <= -BENDS[0] { continue; }
            let d = points(f);
            let across = V(0., 1., 0.).cross(d);
            let bent = &fingers[n];
            let mut to = p.at;
            for k in (0..3).rev() {
                let joint = f.bones[..k].iter().sum::<f32>();
                let by = share(p.down - joint, BENDS[k]);
                if by == 0. { continue; }
                let hinge = f.knuckle + d * joint;
                to = hinge + about(to - hinge, across, bent[k] * by);
                if k == 0 { to = hinge + about(to - hinge, V(0., -1., 0.), (bent[3] - f.fan) * by); }
            }
            at = at + (to - p.at) * p.on[n];
        }
        let [x, y, z, middle, tip] = self.thumb;
        if p.turns > 0.001 {
            let (d, nail) = thumb();
            let across = nail.cross(d);
            let mut to = p.at;
            for (k, bent) in [(2, tip), (1, middle)] {
                let joint = THUMB_BONES[..k].iter().sum::<f32>();
                let hinge = ROOT + d * joint;
                to = hinge + about(to - hinge, across, bent * share(p.thumb - joint, THUMB_BENDS[k - 1]) * p.on[THUMB]);
            }
            let turn = V(x, y, z);
            to = ROOT + about(to - ROOT, turn.norm(), turn.len() * p.turns);
            at = at + (to - p.at);
        }
        V(at.0, at.1 + radius - OPEN - self.sits * smooth(-0.135, -0.03, p.at.0), at.2)
    }
    fn fingers(&self, radius: f32, held: Option<&Held>) -> [Bent; FINGERS] {
        let lift = radius - OPEN - self.sits;
        std::array::from_fn(|n| self.fingers[n].unwrap_or_else(|| match held {
            Some(held) => match held.pull() { Some(pull) if n == 0 => pulls(&HAND[n], lift, pull), _ => lies_on(&HAND[n], lift, held) },
            None => closed(&HAND[n], radius, radius * self.haft, self.sits),
        }))
    }
    /// The thumb comes round from where it is clear of everything towards how it is in this pose, until it lies on what is held.
    fn thumb_on(&self, held: &Held, radius: f32) -> [f32; 5] {
        const STEPS: usize = 40;
        let (d, _) = thumb();
        let clear = CLEAR[usize::from(held.pull().is_some())];
        let mut thumb = clear;
        for i in 0..=STEPS {
            let next = Pose { haft: self.haft, sits: self.sits, fingers: [NO; FINGERS],
                thumb: std::array::from_fn(|k| lerp(clear[k], self.thumb[k], i as f32 / STEPS as f32)) };
            let touches = (0..8).any(|k| {
                let down = 0.052 + k as f32 * 0.014;
                let p = Place { at: ROOT + d * down, on: [0., 0., 0., 0., 1.], down: -0.05, thumb: down, turns: 1. };
                held.far(next.go(&[[0.; 4]; FINGERS], radius, &p)) < 0.0165
            });
            if touches { break; }
            thumb = next.thumb;
        }
        thumb
    }
}

/// A place on the skin as it is posed: where, which way it looks, and how light it is there.
#[derive(Clone, Copy)]
struct Point { at: V, out: V, tone: f32 }

/// The skin of the hand in a pose.
fn posed(skin: &Skin, pose: &Pose, radius: f32, held: Option<&Held>) -> Vec<Point> {
    let fingers = pose.fingers(radius, held);
    let pose = &Pose { haft: pose.haft, sits: pose.sits, fingers: pose.fingers, thumb: held.map_or(pose.thumb, |held| pose.thumb_on(held, radius)) };
    let mut all: Vec<Point> = skin.at.iter().map(|p| {
        let at = pose.go(&fingers, radius, p);
        // Leather gives where it lies on something.
        if let Some(held) = held {
            let at = (0..3).fold(at, |at, _| { let deep = held.far(at); if deep < 0. { at - held.out(at) * deep } else { at } });
            return Point { at, out: V::default(), tone: 0. };
        }
        let off = at.0.hypot(at.1);
        let k = (radius * pose.haft / off.max(0.001)).max(1.);
        Point { at: V(at.0 * k, at.1 * k, at.2), out: V::default(), tone: 0. }
    }).collect();
    // What lies about each place, and how far off that is.
    let mut about = vec![(V::default(), 0f32, 0f32); all.len()];
    for f in &skin.faces {
        let [a, b, c, d] = f.map(|i| all[i].at);
        let out = (c - a).cross(d - b);
        let middle = (a + b + c + d) * 0.25;
        for &i in f {
            all[i].out = all[i].out + out;
            let (sum, far, n) = about[i];
            about[i] = (sum + middle, far + (middle - all[i].at).len(), n + 1.);
        }
    }
    for (p, (sum, far, n)) in all.iter_mut().zip(about) {
        p.out = p.out.norm();
        // Less light comes into a fold: what lies lower than the leather about it is darker, and a ridge is worn lighter.
        let low = (sum - p.at * n).dot(p.out) / far.max(1e-6);
        p.tone = (1. - low * FOLDS).clamp(DARKEST, 1.06);
    }
    all
}
/// How much darker a fold is for its depth, and the darkest there is.
const FOLDS: f32 = 0.9;
const DARKEST: f32 = 0.58;

/// A finger that finds its angles on the haft by itself, and one that is told them.
const NO: Option<Bent> = None;
const fn bent(a: f32, b: f32, c: f32, side: f32) -> Option<Bent> { Some([a, b, c, side]) }
/// Fingers that all close on the haft.
const HAFT: [Option<Bent>; FINGERS] = [NO; FINGERS];
/// In the order of `Shape`, with the open hand first.
static POSES: [Pose; SHAPES] = [
    // Open.
    Pose { haft: 0., sits: 0., fingers: [bent(0.02, 0.10, 0.08, 0.14), bent(0.06, 0.10, 0.08, -0.06), bent(0.08, 0.12, 0.08, -0.24), bent(0.14, 0.10, 0.06, -0.36)], thumb: [-0.27, 0.01, 0.34, 0.02, 0.10] },
    // Maul.
    Pose { haft: 0.92, sits: 0.030, fingers: HAFT, thumb: [0.41, -0.27, -0.14, 0.32, 0.61] },
    // Greatsword.
    Pose { haft: 0.92, sits: 0.030, fingers: HAFT, thumb: [0.08, -0.14, -0.16, 0.50, 0.81] },
    // Sword.
    Pose { haft: 0.92, sits: 0.030, fingers: HAFT, thumb: [0.17, -0.20, -0.05, 0.42, 0.77] },
    // Axe.
    Pose { haft: 0.92, sits: 0.027, fingers: HAFT, thumb: [0.32, -0.16, -0.10, 0.35, 0.62] },
    // Knife.
    Pose { haft: 0.92, sits: 0.034, fingers: HAFT, thumb: [-0.14, -0.12, -0.18, 0.66, 0.99] },
    // Spear.
    Pose { haft: 0.92, sits: 0.029, fingers: HAFT, thumb: [0.19, -0.23, -0.02, 0.38, 0.79] },
    // Bill.
    Pose { haft: 0.92, sits: 0.029, fingers: HAFT, thumb: [0.23, -0.17, -0.08, 0.40, 0.69] },
    // Pick.
    Pose { haft: 0.92, sits: 0.027, fingers: HAFT, thumb: [0.29, -0.15, -0.06, 0.35, 0.65] },
    // Staff.
    Pose { haft: 0.92, sits: 0.027, fingers: HAFT, thumb: [0.31, -0.27, -0.11, 0.33, 0.71] },
    // Flail.
    Pose { haft: 0.92, sits: 0.030, fingers: HAFT, thumb: [0.23, -0.15, -0.10, 0.40, 0.66] },
    // Shield.
    Pose { haft: 0.92, sits: 0.033, fingers: HAFT, thumb: [-0.10, -0.08, -0.01, 0.63, 0.93] },
    // Lantern.
    Pose { haft: 0.8, sits: 0.032, fingers: HAFT, thumb: [-0.31, -0.06, 0.06, 0.71, 1.26] },
    // Torch.
    Pose { haft: 0.78, sits: 0.028, fingers: HAFT, thumb: [0.12, -0.07, -0.09, 0.40, 0.71] },
    // Bow.
    Pose { haft: 0.92, sits: 0.024, fingers: [bent(0.88, 0.95, 0.55, 0.02), bent(0.84, 0.92, 0.50, -0.02), bent(0.84, 0.90, 0.50, -0.04), bent(0.22, 0.34, 0.22, -0.10)], thumb: [-0.55, -0.11, -0.51, 1.00, 0.72] },
    // Nock.
    Pose { haft: 0., sits: 0.021, fingers: [bent(0.86, 1.10, 1.21, 0.25), bent(0.89, 1.40, 0.95, -0.11), bent(0.81, 1.26, 1.10, 0.05), bent(0.95, 1.30, 0.70, -0.06)], thumb: [-0.51, -0.17, 0.28, 0.56, 0.58] },
    // NockRelease.
    Pose { haft: 0., sits: 0.021, fingers: [bent(0.30, 0.38, 0.22, 0.10), bent(0.34, 0.42, 0.24, 0.0), bent(0.40, 0.46, 0.27, -0.08), bent(0.46, 0.50, 0.30, -0.16)], thumb: [-0.45, -0.12, 0.30, 0.42, 0.42] },
    // CrossbowTrigger.
    Pose { haft: 0.92, sits: 0.028, fingers: [bent(0.55, 0.27, 0., 0.13), NO, NO, NO], thumb: [0.39, -0.28, -0.09, 0.30, 0.60] },
    // CrossbowBrace.
    Pose { haft: 0.92, sits: 0.030, fingers: HAFT, thumb: [0.20, -0.14, -0.14, 0.43, 0.70] },
    // CrossbowHook.
    Pose { haft: 0., sits: 0.026, fingers: [bent(1.13, 0.49, 1.21, 0.25), bent(1.17, 0.70, 1.29, -0.19), bent(1.10, 0.57, 1.30, 0.05), bent(0.95, 1.30, 0.70, -0.06)], thumb: [-0.45, -0.18, 0.28, 0.54, 0.58] },
    // CrossbowPinch.
    Pose { haft: 0., sits: 0.025, fingers: [bent(0.85, 0.76, 0.81, 0.10), NO, NO, NO], thumb: [-0.07, 0.17, 0.18, 0.73, 0.32] },
    // Fist.
    Pose { haft: 0., sits: 0.025, fingers: [bent(1.11, 1.95, 0.78, 0.), bent(1.18, 1.95, 0.83, 0.), bent(1.07, 1.95, 0.99, 0.), bent(0.74, 1.95, 1.14, 0.)], thumb: [-0.03, 0.01, 0.03, 0.81, 0.63] },
    // Trigger.
    Pose { haft: 0., sits: 0.012, fingers: HAFT, thumb: [0.24, 0.08, 0.11, -0.00, 0.02] },
    // GunSupport.
    Pose { haft: 0., sits: 0.012, fingers: HAFT, thumb: [-0.06, 0.32, 0.48, 0.06, 0.59] },
    // Horn.
    Pose { haft: 0.92, sits: 0.030, fingers: HAFT, thumb: [0.41, -0.27, -0.14, 0.32, 0.61] },
    // Rod.
    Pose { haft: 0.8, sits: 0.032, fingers: HAFT, thumb: [-0.31, -0.06, 0.06, 0.71, 1.26] },
];

struct Hand { skin: Skin, corners: Vec<u16>, open: Vec<V> }
fn hand() -> &'static Hand {
    static HAND: OnceLock<Hand> = OnceLock::new();
    HAND.get_or_init(|| {
        let skin = rounded(&cage());
        let corners = skin.faces.iter().flat_map(|&[a, b, c, d]| [a, b, c, a, c, d]).map(|i| i as u16).collect();
        let open = posed(&skin, &POSES[0], OPEN, None).iter().map(|p| p.at).collect();
        Hand { skin, corners, open }
    })
}

/// The hand in white: `color` has how light each place of it is, and whoever draws it says what it is made of.
pub(super) fn vertices(shape: Shape, side: usize, open: bool, radius: f32) -> Vec<Vertex> {
    let pose = match (shape, open) {
        (Shape::Nock, true) => Shape::NockRelease as usize,
        (_, true) => 0,
        (_, false) => shape as usize,
    };
    drawn(shape.along(), side, &posed(&hand().skin, &POSES[pose], radius, None))
}

/// The same, closed on something that is not round.
pub(super) fn closed_on(shape: Shape, side: usize, radius: f32, held: &Held) -> Vec<Vertex> {
    drawn(shape.along(), side, &posed(&hand().skin, &POSES[shape as usize], radius, Some(held)))
}

fn drawn(along: f32, side: usize, skin: &[Point]) -> Vec<Vertex> {
    let sign = if side == 0 { -1. } else { 1. };
    let points: Vec<Vertex> = skin.iter().zip(&hand().open).map(|(&Point { at: V(x, y, z), out: n, tone }, &rest)| {
        // The grain lies on the open hand, so it stays where it is while the fingers open and close.
        let light = tone * (0.76 + 0.24 * ((rest.0 + 0.146) / 0.042).clamp(0., 1.));
        Vertex { at: [x, y * sign, z * along], normal: array(V(n.0, n.1 * sign, n.2 / along).norm()), local: array(rest * 5.),
            color: [light, light, light, 1.], depth: 0.02 }
    }).collect();
    corners(side).map(|i| points[i as usize]).collect()
}

/// The glove's own vertex at every place in the list it is drawn from. The left hand is the right one in a mirror.
pub(super) fn corners(side: usize) -> impl Iterator<Item = u16> {
    let all = &hand().corners;
    (0..all.len()).map(move |i| all[if side == 0 { i / 3 * 3 + 2 - i % 3 } else { i }])
}

/// Where a place on the open right hand lies on the hand as a whole, for the hand of that side.
pub(super) fn on_hand(V(x, y, z): V, side: usize) -> Spot {
    Spot { along: ((0.196 - x) / 0.343).clamp(0., 0.9999), round: (if side == 0 { z } else { -z }).atan2(y - 0.09) / TAU }
}
/// From here on forward, against its knuckle, the leather belongs to a finger, and the thumb is one past this share of its first bone.
const KNUCKLED: f32 = -0.016;
const PARTS: f32 = 0.82;

/// Where each of the vertices it is drawn from lies at rest. A face is all on one finger or on the hand.
pub(super) fn spots(side: usize) -> &'static [Spot] {
    static SPOTS: [OnceLock<Vec<Spot>>; 2] = [const { OnceLock::new() }; 2];
    SPOTS[side].get_or_init(|| {
        let of: Vec<[Spot; 4]> = hand().skin.faces.iter().map(|f| on_sheet(f, side)).collect();
        let all: Vec<Spot> = of.iter().flat_map(|&[a, b, c, d]| [a, b, c, a, c, d]).collect();
        (0..all.len()).map(|i| all[if side == 0 { i / 3 * 3 + 2 - i % 3 } else { i }]).collect()
    })
}

/// For every place in that list, the first place that has the same vertex.
pub(super) fn first_corners(side: usize) -> &'static [u32] {
    static FIRST: [OnceLock<Vec<u32>>; 2] = [const { OnceLock::new() }; 2];
    FIRST[side].get_or_init(|| {
        let mut seen = vec![u32::MAX; hand().skin.at.len()];
        corners(side).enumerate().map(|(i, k)| { let first = &mut seen[k as usize]; if *first == u32::MAX { *first = i as u32; } *first }).collect()
    })
}

/// The four corners of a face, on the sheet of the finger that has most of it.
fn on_sheet(face: &[usize; 4], side: usize) -> [Spot; 4] {
    let hand = hand();
    let p = face.map(|i| hand.skin.at[i]);
    let all = mean(&p);
    let n = (0..=THUMB).fold(0, |m, n| if all.on[n] > all.on[m] { n } else { m });
    let own = if n == THUMB { all.on[n] > 0.99 && all.thumb > THUMB_BONES[0] * PARTS } else { all.down > KNUCKLED };
    if !own { return face.map(|i| on_hand(hand.open[i], side)); }
    let (from, d, back, bones, begins) = if n == THUMB { let (d, nail) = thumb(); (ROOT, d, nail, &THUMB_BONES, THUMB_BONES[0] * PARTS) }
        else { (HAND[n].knuckle, points(&HAND[n]), V(0., 1., 0.), &HAND[n].bones, KNUCKLED) };
    let long = bones.iter().sum::<f32>() + 0.002;
    let across = back.cross(d);
    let off = |at: V| { let off = at - from; (off.dot(across), off.dot(back)) };
    let middle = off(all.at);
    p.map(|p| {
        let (x, y) = off(p.at);
        // The very tip lies on every side of the finger.
        let (x, y) = if x.hypot(y) < 0.004 { middle } else { (x, y) };
        let round = x.atan2(y) / TAU;
        let along = (long - (p.at - from).dot(d)) / (long - begins);
        Spot::digit(n, along, if side == 0 { -round } else { round })
    })
}

/// Where a place lies on the open right hand, in tiles in the frame of the grip. It is nowhere if that is on the arm.
pub(super) fn rest(at: Spot, side: usize) -> Option<V> {
    // Each in the order of how far along they are, and those that are as far in the order of the skin.
    static SHEET: OnceLock<[Vec<(Spot, V)>; THUMB + 2]> = OnceLock::new();
    let sheets = SHEET.get_or_init(|| {
        let mut sheets = [const { vec![] }; THUMB + 2];
        for f in &hand().skin.faces {
            for (s, &i) in on_sheet(f, 1).iter().zip(f) { sheets[s.on_digit().map_or(0, |(n, _)| n + 1)].push((*s, hand().open[i])); }
        }
        for s in &mut sheets { s.sort_by(|a, b| a.0.along.total_cmp(&b.0.along)); }
        sheets
    });
    let digit = at.on_digit();
    if digit.is_none() && at.along >= 1. { return None; }
    let round = if side == 0 { -at.round } else { at.round };
    // What is nearest on that sheet, with the hand twice as long as it is far round, and the fingers too.
    let far = |s: &Spot| { let by = s.round - round; ((s.along - at.along) * 2.).hypot(by - by.round()) };
    let sheet = &sheets[digit.map_or(0, |(n, _)| n + 1)];
    let from = sheet.partition_point(|s| s.0.along < at.along);
    // Both ways from there, until the way along is by itself longer than the best.
    let mut best = (f32::INFINITY, None);
    let mut nearer = |(s, to): &(Spot, V)| {
        if (s.along - at.along).abs() * 2. > best.0 { return false; }
        if far(s) < best.0 { best = (far(s), Some(*to)); }
        true
    };
    for s in &sheet[from..] { if !nearer(s) { break; } }
    for s in sheet[..from].iter().rev() { if !nearer(s) { break; } }
    best.1
}

/// For each of those the finger it is on, counted from 1 with the thumb at last, and whether it is past the last joint.
#[cfg(test)]
pub(super) fn digits(side: usize) -> impl Iterator<Item = (u8, bool)> {
    corners(side).map(|i| {
        let p = &hand().skin.at[i as usize];
        let n = (0..=THUMB).fold(0, |m, n| if p.on[n] > p.on[m] { n } else { m });
        let bones = if n == THUMB { &THUMB_BONES } else { &HAND[n].bones };
        (n as u8 + 1, if n == THUMB { p.thumb } else { p.down } > bones[0] + bones[1])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glove_is_one_skin_that_is_open_at_the_wrist_alone() {
        let skin = &hand().skin;
        let mut edges: Vec<_> = skin.faces.iter().flat_map(|f| (0..4).map(|i| (f[i], f[(i + 1) % 4]))).collect();
        edges.sort_unstable();
        assert!(edges.windows(2).all(|e| e[0] != e[1]), "two faces go the same way along an edge");
        let open: Vec<_> = edges.iter().filter(|e| edges.binary_search(&(e.1, e.0)).is_err()).collect();
        assert_eq!(open.len(), AROUND * 2);
        assert!(open.iter().all(|e| skin.at[e.0].at.0 < -0.14), "there is a hole in the hand");
        let mut seen = vec![false; skin.at.len()];
        seen[0] = true;
        loop {
            let before = seen.iter().filter(|s| **s).count();
            for &(a, b) in &edges { if seen[a] { seen[b] = true; } }
            if seen.iter().filter(|s| **s).count() == before { break; }
        }
        assert!(seen.iter().all(|s| *s), "a piece of the hand hangs loose");
    }

    #[test]
    fn a_finger_that_closes_lies_on_the_haft_and_not_in_it() {
        for (i, pose) in POSES.iter().enumerate().filter(|(_, p)| p.haft > 0.) {
            for radius in [0.030, 0.036, 0.042, 0.048] {
                let (haft, skin) = (radius * pose.haft, &hand().skin);
                let places = posed(skin, pose, radius, None);
                assert!(places.iter().all(|p| p.at.0.hypot(p.at.1) > haft - 1e-5), "pose {i} goes into a haft of {radius}");
                for n in (0..FINGERS).filter(|&n| pose.fingers[n].is_none()) {
                    let gap = places.iter().zip(&skin.at).filter(|(_, p)| p.on[n] > 0.9 && p.down > HAND[n].bones[0])
                        .map(|(p, _)| p.at.0.hypot(p.at.1) - haft).fold(f32::INFINITY, f32::min);
                    assert!(gap < 0.004, "finger {n} of pose {i} stays {gap} off a haft of {radius}");
                }
            }
        }
    }

    #[test]
    fn a_place_on_the_hand_is_the_same_whatever_it_holds_and_no_other_is_near_it() {
        use Shape::*;
        let all = [Maul, Greatsword, Sword, Axe, Knife, Spear, Bill, Pick, Staff, Flail, Shield, Lantern, Torch, Bow, Nock, NockRelease,
            CrossbowTrigger, CrossbowBrace, CrossbowHook, CrossbowPinch, Fist, Trigger, GunSupport, Horn, Rod];
        assert_eq!(all.len() + 1, SHAPES);
        let rest = &hand().open;
        for shape in all { for side in 0..2 { for open in [false, true] {
            let drawn = vertices(shape, side, open, 0.036);
            assert_eq!(drawn.len(), corners(side).count());
            assert!(drawn.iter().zip(corners(side)).all(|(v, i)| v.local == array(rest[i as usize] * 5.)));
        } } }
        // From one corner of a face to the next it is a small step, and from one finger to another a wide one.
        let skin = &hand().skin;
        assert!(skin.faces.iter().all(|f| (0..4).all(|i| (rest[f[i]] - rest[f[(i + 1) % 4]]).len() < 0.030)));
        let on = |n: usize| skin.at.iter().zip(rest).filter(move |(p, _)| p.on[n] > 0.99
            && if n == THUMB { p.thumb > THUMB_BONES[0] } else { p.down > HAND[n].bones[0] * 0.75 }).map(|(_, &at)| at);
        for a in 0..=THUMB { for b in 0..a { for p in on(a) { for q in on(b) { assert!((p - q).len() > 0.005, "{a} and {b} are in one place"); } } } }
        // The back of the hand is not its palm.
        let palm = posed(skin, &POSES[0], OPEN, None);
        let (back, inside): (Vec<&Point>, Vec<&Point>) = palm.iter().filter(|p| p.out.1.abs() > 0.7).partition(|p| p.out.1 > 0.);
        assert!(back.iter().all(|p| inside.iter().all(|q| (p.at - q.at).len() > 0.010)));
    }

    #[test]
    fn each_finger_has_places_of_its_own_that_go_on_from_the_back_of_the_hand() {
        for side in 0..2 {
            let (spots, digits): (_, Vec<_>) = (spots(side), digits(side).collect());
            assert_eq!(spots.len(), digits.len());
            let mut cells: Vec<(usize, usize)> = vec![];
            for (s, (n, _)) in spots.chunks(3).zip(digits.chunks(3).map(|d| d[1])) {
                let on = s[0].on_digit().map(|d| d.0);
                assert!(s.iter().all(|s| s.on_digit().map(|d| d.0) == on), "a face lies on two sheets: {s:?}");
                if let Some(d) = on { cells.push((d, super::super::marks::cell(s[1]))); assert!((0.0..1.0).contains(&s[1].on_digit().unwrap().1)); }
                let _ = n;
            }
            for (d, c) in &cells { assert!(cells.iter().all(|(e, b)| b != c || e == d), "two fingers share cell {c}"); }
            for d in 0..=THUMB { assert!(cells.iter().filter(|c| c.0 == d).count() > 100, "finger {d} has no places"); }
        }
        // A knuckle is on its own finger, and the same corner is in one place whichever sheet a face has it on.
        for n in 0..FINGERS {
            let at = rest(Spot::knuckle(n), 1).unwrap();
            assert!((at - HAND[n].knuckle).len() < 0.030, "knuckle {n} is at {at:?}");
        }
        for (f, i) in hand().skin.faces.iter().flat_map(|f| (0..4).map(move |i| (f, i))) {
            let s = on_sheet(f, 1)[i];
            let to = (rest(s, 1).unwrap() - hand().open[f[i]]).len();
            assert!(to < 0.012, "{s:?} is {to} from where it is drawn");
        }
        assert!(rest(Spot::BACK, 1).unwrap().1 > rest(Spot::PALM, 1).unwrap().1 + 0.03);
        assert!(rest(Spot { along: 1.4, round: 0. }, 1).is_none());
    }

    #[test]
    fn whatever_is_bent_once_for_six_triangles_is_the_same_vertex_in_all_of_them() {
        for side in 0..2 {
            let first = first_corners(side);
            for open in [false, true] {
                let all = vertices(Shape::Sword, side, open, 0.034);
                assert_eq!(first.len(), all.len());
                for (i, &k) in first.iter().enumerate() {
                    let (a, b) = (&all[i], &all[k as usize]);
                    assert!(k as usize <= i && (a.at, a.normal, a.local, a.color) == (b.at, b.normal, b.local, b.color));
                }
            }
            assert!(first.iter().enumerate().filter(|(i, k)| *i == **k as usize).count() * 4 < first.len());
        }
    }
}
