//! From shapes to grains: every shape is walked over in even rows, and what the figure hides or cuts away is left out.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::sdf::*;
use crate::slow::breath;
use crate::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

pub struct Blueprint {
    pub plan: Plan,
    /// The size of every shape at rest, so that a pose can say how far it has stretched.
    pub(crate) rest: Vec<V>,
}
/// How far apart they sit, in grains. With every other row shifted, squares of `COVER` close it from any side.
pub(crate) const SPACING: f32 = 1.12;
/// A cloth sways in this many bands, each a part of its own.
const BANDS: usize = 4;
pub(crate) fn parts_of(s: &Shape) -> usize { if let Shape::Cloth(_) = s { BANDS } else { 1 } }
/// Sway at the top and bottom of a band goes with the square of how far down it is; between, in a straight line.
fn band(i: usize, h: f32, sway: (f32, f32)) -> (V, V) {
    let (a, b) = (i as f32 / BANDS as f32, (i + 1) as f32 / BANDS as f32);
    let k = -(a + b) / h;
    (v(-a * b * sway.0, -a * b * sway.1, 0.), v(sway.0 * k, sway.1 * k, 0.))
}
fn extent(s: &Shape) -> V {
    match *s {
        Shape::Ball(r) => r,
        Shape::Block(h, _) => h,
        Shape::Cyl(r, h, _) => v(r, r, h),
        Shape::Limb(l, ..) => v(1., 1., l),
        _ => v(1., 1., 1.),
    }
}

/// The moment a figure is measured in: nothing folded away, nothing hidden in the floor.
fn rest(f: Figure) -> (Act, f32) {
    match f { Figure::Bat => (Act::Fly, 0.28), Figure::Harrier | Figure::Moth => (Act::Idle, 0.27), Figure::Chest | Figure::Spikes => (Act::Open, 1.), _ => (Act::Idle, 0.) }
}

/// Its parts as they were when it was measured.
pub(crate) fn at_rest(b: &Blueprint, f: Figure, out: &mut Vec<Part>) { let (act, t) = rest(f); pose(b, f, act, t, out); }

thread_local! { static SCENE: RefCell<Model> = RefCell::default(); }

/// The same of an elder's foot, which is put together before the crown is grown on it.
pub(crate) fn foot_at_rest(b: &Blueprint, f: Figure) -> Vec<Part> { let (mut out, (act, t)) = (vec![], rest(f)); SCENE.with_borrow_mut(|m| posed(m, &b.rest, f, act, t, &mut out)); out }
pub fn pose(b: &Blueprint, f: Figure, act: Act, t: f32, out: &mut Vec<Part>) {
    if f == Figure::RoofTile { out.clear(); out.push(Part::default()); return; }
    if crate::tree::is(f) || crate::elder::is(f) { return crate::tree::pose(&b.rest, out); }
    SCENE.with_borrow_mut(|m| posed(m, &b.rest, f, act, t, out));
}

/// How many poses are kept. Those near each other in a fight take turns at about a dozen.
const POSES: usize = 32;
type Moment = (*const Blueprint, Figure, Act, u32);
/// The last poses there were, each with the moment it is of, and which of them the next one takes the place of.
#[derive(Default)]
struct Kept { all: Vec<(Moment, Vec<Part>)>, next: usize }
thread_local! { static KEPT: RefCell<Kept> = RefCell::default(); }

/// The same as `pose`. The rules ask for one body dozens of times in a step, and a figure at the same moment to the bit is always the same.
pub(crate) fn pose_again(b: &'static Blueprint, f: Figure, act: Act, t: f32, out: &mut Vec<Part>) {
    // A tree has one pose, which is only copied, and in a trial the bank may read otherwise from one world to the next.
    if f == Figure::RoofTile || crate::tree::is(f) || crate::elder::is(f) || crate::trial::on() { return pose(b, f, act, t, out); }
    let now: Moment = (b, f, act, t.to_bits());
    let known = KEPT.with_borrow(|k| k.all.iter().find(|(was, _)| *was == now).map(|(_, parts)| out.clone_from(parts)).is_some());
    if known { return; }
    pose(b, f, act, t, out);
    KEPT.with_borrow_mut(|k| {
        if k.all.len() < POSES { k.all.push((now, out.clone())); return; }
        let old = &mut k.all[k.next];
        old.0 = now;
        old.1.clone_from(out);
        k.next = (k.next + 1) % POSES;
    });
}
fn posed(m: &mut Model, rest: &[V], f: Figure, act: Act, t: f32, out: &mut Vec<Part>) {
    figure(m, f, act, t);
    laid(m, rest, scale(f), out);
}
/// The same for a figure that somebody else puts together: the shapes `figure` puts, in its order, wherever `draw` has them.
pub fn pose_by(b: &Blueprint, k: f32, draw: impl FnOnce(&mut Model), out: &mut Vec<Part>) { SCENE.with_borrow_mut(|m| { m.clear(R::ID); draw(m); laid(m, &b.rest, k, out); }); }
fn laid(m: &Model, rest: &[V], k: f32, out: &mut Vec<Part>) {
    out.clear();
    for (p, &was) in m.prims.iter().zip(rest) {
        if let Shape::Cloth(c) = p.shape {
            for i in 0..BANDS { let (o, lean) = band(i, c.h, c.sway); out.push(Part { at: (p.t + p.r.go(o)) * k, turn: R(p.r.0, p.r.1, p.r.2 + p.r.go(lean)) }); }
        } else {
            let e = extent(&p.shape);
            out.push(Part { at: p.t * k, turn: R(p.r.0 * (e.0 / was.0), p.r.1 * (e.1 / was.1), p.r.2 * (e.2 / was.2)) });
        }
    }
}
/// The player's hands are only ever seen from their eyes: what never faces them, or never comes near the screen, can go.
async fn in_sight(f: Figure, rest: &[V], slots: &mut Vec<Slot>, spots: &mut Vec<V>, plate: &mut Vec<u16>) {
    let (mut m, mut parts) = (Model::default(), vec![]);
    let mut seen = vec![false; slots.len()];
    for act in [Act::Idle, Act::Attack, Act::Open, Act::Cast] {
        for i in 0..=14 {
            breath().await;
            posed(&mut m, rest, f, act, i as f32 / 14., &mut parts);
            for (s, seen) in slots.iter().zip(&mut seen) {
                if *seen { continue; }
                let p = &parts[s.part as usize];
                let at = p.put(s.at);
                *seen = at.1.abs() < at.0 * 0.95 && at.2 > at.0 * -0.65 && p.face(s.normal).dot(at) < 0.2 * at.len();
            }
        }
    }
    let mut keep = seen.iter(); slots.retain(|_| *keep.next().unwrap());
    let mut keep = seen.iter(); spots.retain(|_| *keep.next().unwrap());
    let mut keep = seen.iter(); plate.retain(|_| *keep.next().unwrap());
}

/// How many places are tried between one breath and the next: a few tenths of a millisecond in a browser.
const AT_ONCE: usize = 32;

/// The same whether it is done in one go or a breath at a time.
pub async fn blueprint(f: Figure) -> Blueprint { blueprint_at(f, false).await }

pub(crate) async fn blueprint_at(f: Figure, limbs: bool) -> Blueprint {
    if f == Figure::RoofTile { return roof_tile(); }
    if limbs { return sculpted_at(f, true).await; }
    if let Some(s) = crate::sheet::file(f) { return s.build().await.unwrap_or_else(|e| panic!("the sheet of {f:?}, {e}")); }
    if let Some(b) = crate::tree::blueprint(f).await { b } else if crate::elder::is(f) { crate::elder::blueprint(f).await } else { sculpted(f).await }
}
/// A fixed lattice so detached roof grains keep their addresses in a packed body.
fn roof_tile() -> Blueprint {
    let (side, layers) = (ROOF_TILE_SIDE, ROOF_TILE_LAYERS);
    let size = side * side * layers;
    let mut slots = Vec::with_capacity(size);
    let mut near = Vec::with_capacity(size);
    let rgb = Stuff::Stone.rgb().unwrap();
    let directions = [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)];
    for z in 0..layers { for y in 0..side { for x in 0..side {
        let mid = |p: usize| (p as f32 + 0.5) * GRAIN;
        let at = V(mid(x) - 0.5, mid(y) - 0.5, mid(z));
        near.push(directions.map(|(dx, dy, dz)| {
            let (a, b, c) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy), z.wrapping_add_signed(dz));
            if a < side && b < side && c < layers { ((c * side + b) * side + a) as u16 } else { NONE }
        }));
        slots.push(Slot { part: 0, at, normal: V::default(), rgb, stuff: Stuff::Stone, glow: 0,
            zone: Zone::Torso, worn: false, over: Zone::Torso, core: false, big: 1., thin: false });
    } } }
    let thin = crate::thin::mixed(&vec![Some(0); size]);
    Blueprint { plan: Plan { slots, parts: 1, size: (1., layers as f32 * GRAIN), grain: GRAIN,
        flame: None, near, of: vec![], sections: vec![], thin }, rest: vec![] }
}

pub(crate) async fn sculpted(f: Figure) -> Blueprint { sculpted_at(f, false).await }

async fn sculpted_at(f: Figure, limbs: bool) -> Blueprint {
    let mut m = Model::default();
    let (act, t) = rest(f);
    if limbs { crate::moves::limb_model(&mut m, f); } else { figure(&mut m, f, act, t); }
    m.seal();
    let k = scale(f);
    let near_eye = matches!(f, Figure::ArmLantern | Figure::ArmSword | Figure::ArmSpear | Figure::ArmAxe | Figure::ArmPistol | Figure::ArmBlunderbuss | Figure::LegKick | Figure::ArmShield | Figure::ArmCrossbow) || (Figure::ArmMaul as u16..=Figure::ArmCaster as u16).contains(&(f as u16));
    // Whoever is talked to is looked in the face, and into a satchel one looks from as near: as fine as the marks painted on it.
    let faced = matches!(f, Figure::Smith | Figure::Lamplighter | Figure::Watcher | Figure::Outfitter) || crate::props::carried(f) || f == Figure::ThrowingStar;
    // What lies open on the bench looks as loose as on the floor, where a grain is drawn no wider than it is.
    let grain = if limbs { GRAIN * 0.52 } else if near_eye { GRAIN * 0.3 } else if f == Figure::Bench { GRAIN / crate::COVER } else if faced { GRAIN * 0.6 } else if matches!(f, Figure::PuzzlePlate | Figure::PlateFace) { GRAIN * 0.5 } else if crate::roots::is_run(f) { GRAIN * crate::roots::FINE } else { GRAIN * crate::green::coarse(f) };
    let gap = grain * SPACING / k;
    let zone = |g: u16| m.prims[m.groups[g as usize].from].zone;
    let all: Vec<u16> = (0..m.groups.len() as u16)
        .filter(|&g| !limbs || matches!(zone(g), Zone::ArmL | Zone::ArmR | Zone::LegR)).collect();
    let balls: Vec<(V, f32)> = m.spheres().collect();
    let mut slots: Vec<Slot> = vec![];
    // Where each slot is at rest, unscaled.
    let mut spots: Vec<V> = vec![];
    let mut faces: Vec<V> = vec![];
    // Which piece of what is worn each belongs to, 0 for the body: every plate hangs by its own straps.
    let mut plate: Vec<u16> = vec![];
    let mut seen = Cells::new(gap);
    let first: Vec<usize> = m.prims.iter().scan(0, |n, p| { let at = *n; *n += parts_of(&p.shape); Some(at) }).collect();
    let mut skin = vec![];
    for &group in &all {
        let gi = group as usize;
        let g = &m.groups[gi];
        let list = [group];
        // The heads that can go on one haft stand in the same place: none of them hides grains of another.
        if f == Figure::Wrought { faces.fill(V::default()); }
        // Who can cover or shade it at all.
        let near: Vec<u16> = all.iter().copied().filter(|&o| (!limbs || zone(o) == zone(group)) && (f != Figure::Wrought || o == group) && (balls[o as usize].0 - balls[gi].0).len() < balls[o as usize].1 + balls[gi].1 + 0.45).collect();
        // What it wears throws no shade on it: it may be gone.
        let bare: Vec<u16> = near.iter().copied().filter(|&o| !m.worn(o)).collect();
        let solid = stuff_of(m.prims[g.from].mat.ramp).unwrap_or(Stuff::Ash);
        for p in &m.prims[g.from..g.to] {
            if p.mat.void { continue; }
            // Finer where there is something to see.
            let s = gap * p.mat.big * if p.zone == Zone::Head { 0.85 } else if p.mat.thin { 0.9 } else { 1. };
            skin.clear();
            walk(&p.shape, s, &mut skin);
            let melt = m.prims[g.from..g.to].iter().fold(0f32, |a, q| a.larger(q.k)) * 0.3;
            for (n, &q) in skin.iter().enumerate() {
                if n % AT_ONCE == 0 { breath().await; }
                let mut at = p.r.go(q) + p.t;
                let (d, _, id) = m.dist(at, &list);
                if d > 0.3 * s || d < -0.3 * s - melt { continue; }
                let n = slope(&m, &list, at);
                if d.abs() > 0.02 * s { at = at - n * d; }
                if at.2 < -0.02 && !near_eye && !limbs || !seen.free(at, n, 0.55 * s, &spots, &faces) || m.buried(at, gi, &near, 1.2 * gap) { continue; }
                // Where shapes meet, the one on top says what it is.
                let i = id as usize;
                let p = &m.prims[i];
                if p.mat.void { continue; }
                let rgb = tint(&m, if p.worn { &near } else { &bare }, p, at, n);
                // A square sticks out by half its width: it sits that much deeper, or as deep as there is.
                let deep = 0.45 * gap * p.mat.big;
                seen.add(at);
                faces.push(n);
                spots.push(at);
                plate.push(if p.worn { gi as u16 + 1 } else { 0 });
                let at = if let Shape::Cloth(_) = p.shape { at } else { at - n * (-m.dist(at - n * deep, &list).0).clamp(0., deep) };
                let at = if p.mat.rough > 0. { at + n * ((hash2((at.0 * 977.) as i32, (at.1 * 977.) as i32, (at.2 * 977.) as i32 as u32) - 0.5) * p.mat.rough * s) } else { at };
                let (part, own) = place(p, first[i], p.r.back(at - p.t));
                let seam = p.mat.seam.filter(|s| (s.runs)(p.local(at)));
                let (rgb, stuff, glow) = seam.map_or_else(|| (rgb, p.mat.stuff.or_else(|| stuff_of(p.mat.ramp)).unwrap_or(solid), (p.mat.glow * 255.) as u8), |s| (s.rgb, s.stuff, s.glow));
                slots.push(Slot { part, at: own * k, normal: p.r.back(n), rgb, stuff, glow, zone: p.zone, worn: p.worn, over: p.over, core: false, big: p.mat.big, thin: false });
            }
        }
    }
    if !limbs { dots(&m, &all, k, &first, &mut slots, &mut spots, &mut plate); }
    if solid(f) { fill(&m, &all, k, gap, &first, &mut slots, &mut spots, &mut plate).await; }
    let rest: Vec<V> = m.prims.iter().map(|p| extent(&p.shape)).collect();
    if near_eye { in_sight(f, &rest, &mut slots, &mut spots, &mut plate).await; }
    breath().await;
    if !limbs && !slots.iter().any(|s| s.zone == Zone::Heart) {
        // No heart of its own: what is nearest the middle of the body will do.
        let body: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].zone == Zone::Torso).collect();
        let body = if body.is_empty() { (0..slots.len()).collect() } else { body };
        let mid = body.iter().fold(V::default(), |a, &i| a + spots[i]) * (1. / body.len() as f32);
        let mut far: Vec<(f32, usize)> = body.iter().map(|&i| ((spots[i] - mid).len(), i)).collect();
        far.sort_by(|a, b| a.0.against(&b.0));
        for &(_, i) in &far[..far.len().div_ceil(7)] { slots[i].zone = Zone::Heart; }
    }
    let parts: usize = m.prims.iter().map(|p| parts_of(&p.shape)).sum();
    let fire = |s: &&Slot| s.stuff == Stuff::Ember && s.glow > 200;
    let flame = (0..parts as u16).map(|p| (slots.iter().filter(fire).filter(|s| s.part == p).count(), p)).max_by_key(|&(n, p)| (n, std::cmp::Reverse(p))).filter(|b| b.0 > 0).map(|(n, p)| (p, slots.iter().filter(fire).filter(|s| s.part == p).fold(V::default(), |a, s| a + s.at) * (1. / n as f32)));
    let wide = spots.iter().fold((0f32, 0f32), |a, p| (a.0.larger(p.1.abs()), a.1.larger(p.2)));
    breath().await;
    let bigs: Vec<f32> = slots.iter().map(|s| s.big).collect();
    let near = if f == Figure::Wrought { crate::wrought::tied(&spots, &slots, gap).await } else { neighbours(&spots, &plate, gap, &bigs).await };
    let turned: Vec<crate::R> = m.prims.iter().flat_map(|p| std::iter::repeat_n(p.r, parts_of(&p.shape))).collect();
    let faces: Vec<V> = slots.iter().map(|s| turned[s.part as usize].go(s.normal)).collect();
    let of: Vec<Option<u16>> = slots.iter().map(|s| (!s.core).then_some(s.part)).collect();
    let thin = if near_eye || f == Figure::Wrought { crate::thin::all(&of) } else { crate::thin::thin(&spots, &faces, &of, gap).await };
    // It is kept for good, so it keeps no room to grow in.
    slots.shrink_to_fit();
    Blueprint { plan: Plan { slots, parts, size: (wide.0 * 2. * k, wide.1 * k), grain, flame, near, thin, of: vec![], sections: vec![] }, rest }
}

/// The same all the way through: broken, it shows more of itself and not that it was a shell.
pub fn solid(f: Figure) -> bool { matches!(f, Figure::Pillar | Figure::Statue | Figure::Post | Figure::Slab | Figure::Oak | Figure::Oak1 | Figure::Oak2 | Figure::Pine | Figure::Pine1 | Figure::Birch | Figure::Birch1 | Figure::Stump | Figure::Log | Figure::Block | Figure::Boulder | Figure::Fallen | Figure::Lode | Figure::Gland | Figure::Roundstone
    | Figure::Slime | Figure::Gob) || crate::roots::is_run(f) }
/// How much further apart the grains inside are than those on the face: near enough to be neighbours.
const CORE: f32 = 1.68;
/// Grains inside what is solid, in even rows shifted by half, coloured as stone is where nobody has touched it.
async fn fill(m: &Model, all: &[u16], k: f32, gap: f32, first: &[usize], slots: &mut Vec<Slot>, spots: &mut Vec<V>, plate: &mut Vec<u16>) {
    let (mut lo, mut hi) = (spots[0], spots[0]);
    for p in &*spots { lo = v(lo.0.smaller(p.0), lo.1.smaller(p.1), lo.2.smaller(p.2)); hi = v(hi.0.larger(p.0), hi.1.larger(p.1), hi.2.larger(p.2)); }
    let s = gap * CORE;
    let n = |a: f32, b: f32| ((b - a) / s) as i32 + 1;
    for z in 0..=n(lo.2, hi.2) { for y in 0..=n(lo.1, hi.1) { breath().await; for x in 0..=n(lo.0, hi.0) {
        let off = if z % 2 == 1 { 0.5 } else { 0. };
        let at = lo + v((x as f32 + off) * s, (y as f32 + off) * s, z as f32 * s * ROW);
        let (d, _, id) = m.dist(at, all);
        if d > -0.75 * gap { continue; }
        let p = &m.prims[id as usize];
        // Bark is only ever the skin of wood.
        let stuff = p.mat.stuff.map(|s| if s == Stuff::Bark { Stuff::Wood } else { s }).or_else(|| stuff_of(p.mat.ramp)).unwrap_or(Stuff::Stone);
        // Leaves have air between them.
        if stuff == Stuff::Leaf { continue; }
        let (part, own) = place(p, first[id as usize], p.r.back(at - p.t));
        // Paler than the face, which is dark with handling, and no two grains of it quite alike.
        let ramp = if p.mat.stuff == Some(Stuff::Bark) { WOOD } else { p.mat.ramp };
        let light = (ramp.len() as f32 * 0.62 + hash2(x + 40 * z, y, 7) * 1.6 - 0.8).clamp(0., ramp.len() as f32 - 1.) as usize;
        slots.push(Slot { part, at: own * k, normal: V::default(), rgb: bytes(ramp[light]), stuff, glow: 0, zone: p.zone, worn: false, over: p.over, core: true, big: 1., thin: false });
        spots.push(at);
        plate.push(0);
    } } }
}

/// Which part of a shape a point belongs to, and where it is in it.
fn place(p: &Prim, first: usize, own: V) -> (u16, V) {
    let Shape::Cloth(c) = p.shape else { return (first as u16, own) };
    let i = ((-own.2 / c.h * BANDS as f32).larger(0.) as usize).smaller(BANDS - 1);
    let (o, lean) = band(i, c.h, c.sway);
    ((first + i) as u16, own - o - lean * own.2)
}
fn slope(m: &Model, list: &[u16], p: V) -> V {
    let e = 0.004;
    [v(1., -1., -1.), v(-1., -1., 1.), v(-1., 1., -1.), v(1., 1., 1.)].iter().fold(V::default(), |a, &k| a + k * m.dist(p + k * e, list).0).norm()
}
/// A shape's colour at a point: its ramp and pattern, dark in the hollows, a touch lighter where it faces up.
fn tint(m: &Model, all: &[u16], p: &Prim, at: V, n: V) -> [u8; 3] {
    let open = [(0.08, 3.2), (0.22, 1.6)].iter().fold(1., |o, &(h, k)| o - (h - m.dist_to(at + n * h, all, h).0).larger(0.) * k).clamp(0., 1.);
    let lit = (0.60 + 0.10 * n.2) * (0.42 + 0.58 * open);
    let (ramp, steps) = (p.mat.ramp, p.mat.ramp.len() as f32);
    let val = (0.5 + (lit - 0.5) * p.mat.gain) * steps + p.mat.bias + 0.15 * p.mat.spec + p.mat.pat.map_or(0., |f| f(p.local(at)));
    let k = (val * 2. - 0.5).floor().clamp(0., steps * 2. - 2.) as usize;
    let (a, b) = (bytes(ramp[k / 2]), bytes(ramp[k.div_ceil(2)]));
    [0, 1, 2].map(|i| ((a[i] as u16 + b[i] as u16) / 2) as u8)
}
fn bytes(c: u32) -> [u8; 3] { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }

/// Deliberate marks: eyes, rivets, cracks. Each takes the place of the grains under it.
fn dots(m: &Model, all: &[u16], k: f32, first: &[usize], slots: &mut Vec<Slot>, spots: &mut Vec<V>, plate: &mut Vec<u16>) {
    for d in &m.dots {
        // Onto whatever is there: a rivet on a plate, an eye on the skull behind it.
        let all: Vec<u16> = all.iter().copied().filter(|&g| m.worn(g) == d.worn).collect();
        let mut c = d.p;
        for _ in 0..3 { c = c - d.n * m.dist(c, &all).0.smaller(0.05); }
        let (_, gi, i) = m.dist(c, &all);
        let i = i as usize;
        let p = &m.prims[i];
        let (x, y) = { let r = aim(d.n, v(0., 0., 1.)); (r.0, r.1) };
        let (n, half) = (d.size as i32, d.size as f32 * 0.5 / 32. / k);
        let keep: Vec<bool> = spots.iter().zip(&*plate).map(|(&s, &w)| { let o = s - c; (w > 0) != d.worn || o.dot(d.n).abs() > 0.05 || o.dot(x).abs().larger(o.dot(y).abs()) > half * 0.9 }).collect();
        let mut k0 = keep.iter(); slots.retain(|_| *k0.next().unwrap());
        let mut k0 = keep.iter(); spots.retain(|_| *k0.next().unwrap());
        let mut k0 = keep.iter(); plate.retain(|_| *k0.next().unwrap());
        for j in 0..n * n {
            let o = |i: i32| ((i as f32 + 0.5) / n as f32 * 2. - 1.) * half;
            let at = c + x * o(j % n) + y * o(j / n) + d.n * 0.012;
            let (part, own) = place(p, first[i], p.r.back(at - p.t));
            slots.push(Slot { part, at: own * k, normal: p.r.back(d.n), rgb: bytes(d.rgb), stuff: if d.glow > 0.5 { if d.rgb & 255 > (d.rgb >> 16) { Stuff::Ether } else { Stuff::Ember } } else { p.mat.stuff.or_else(|| stuff_of(p.mat.ramp)).unwrap_or(Stuff::Ash) }, glow: (d.glow * 255.) as u8, zone: p.zone, worn: p.worn, over: p.over, core: false, big: 1., thin: false });
            spots.push(at);
            plate.push(if p.worn { gi + 1 } else { 0 });
        }
    }
}

// ------------------------------------------------------------ rows over shapes
/// Rows are this much closer than the grains in them, each shifted by half: a honeycomb.
const ROW: f32 = 0.87;
/// A closed curve round z at height `z`, in even steps.
fn round(s: f32, odd: bool, z: f32, curve: impl Fn(f32) -> (f32, f32), out: &mut Vec<V>) {
    const N: usize = 36;
    let pts: [(f32, f32); N + 1] = std::array::from_fn(|i| curve(i as f32 / N as f32 * TAU));
    let long: f32 = pts.windows(2).map(|w| (w[1].0 - w[0].0).hypotenuse(w[1].1 - w[0].1)).sum();
    if long < s * 1.6 { out.push(v((pts[0].0 + pts[N / 2].0) * 0.5, (pts[0].1 + pts[N / 2].1) * 0.5, z)); return; }
    let step = long / (long / s).round();
    let (mut run, mut next) = (0., if odd { step * 0.5 } else { 0. });
    for w in pts.windows(2) {
        let l = (w[1].0 - w[0].0).hypotenuse(w[1].1 - w[0].1);
        while next < run + l && next < long - step * 0.01 { let u = (next - run) / l; out.push(v(lerp(w[0].0, w[1].0, u), lerp(w[0].1, w[1].1, u), z)); next += step; }
        run += l;
    }
}
fn ring(s: f32, odd: bool, r: f32, z: f32, out: &mut Vec<V>) {
    if r < s * 0.3 { out.push(v(0., 0., z)); return; }
    let n = (TAU * r / s).round().larger(3.) as i32;
    for i in 0..n { let (y, x) = ((i as f32 + if odd { 0.5 } else { 0. }) * TAU / n as f32).sine_cosine(); out.push(v(x * r, y * r, z)); }
}
/// Rings along a line of (radius, height): one at every corner, evenly between.
fn turned(s: f32, line: &[(f32, f32)], out: &mut Vec<V>) {
    let mut odd = false;
    for w in line.windows(2) {
        let n = ((w[1].0 - w[0].0).hypotenuse(w[1].1 - w[0].1) / (s * ROW)).round().larger(1.);
        for i in 0..n as i32 { let u = i as f32 / n; odd = !odd; ring(s, odd, lerp(w[0].0, w[1].0, u), lerp(w[0].1, w[1].1, u), out); }
    }
    let e = line[line.len() - 1];
    ring(s, !odd, e.0, e.1, out);
}
/// Angles that cut a quarter-and-more of an ellipse into even lengths, pole to pole.
fn poles(s: f32, r: f32, z: f32) -> Vec<f32> {
    const N: usize = 32;
    let at = |i: usize| { let (a, b) = (i as f32 / N as f32 * PI).sine_cosine(); (a * r, b * z) };
    let run: Vec<f32> = (0..=N).scan(0., |l, i| { if i > 0 { let (a, b) = (at(i - 1), at(i)); *l += (b.0 - a.0).hypotenuse(b.1 - a.1); } Some(*l) }).collect();
    let n = (run[N] / s).round().larger(2.);
    (0..=n as usize).map(|k| { let to = run[N] * k as f32 / n; let i = run.partition_point(|&l| l < to).clamp(1, N); (i as f32 - 1. + (to - run[i - 1]) / (run[i] - run[i - 1]).larger(1e-6)) / N as f32 * PI }).collect()
}

fn walk(shape: &Shape, s: f32, out: &mut Vec<V>) {
    match *shape {
        Shape::Ball(r) => for (i, a) in poles(s * ROW, (r.0 + r.1) * 0.5, r.2).into_iter().enumerate() { let ((q, c), odd) = (a.sine_cosine(), i % 2 == 1); if (r.0 - r.1).abs() < 0.2 * r.0 { let from = out.len(); ring(s, odd, r.0 * q, r.2 * c, out); for p in &mut out[from..] { p.1 *= r.1 / r.0; } } else { round(s, odd, r.2 * c, |t| (r.0 * q * t.cosine(), r.1 * q * t.sine()), out); } },
        Shape::Rock(r, _) => {
            let from = out.len();
            walk(&Shape::Ball(r), s, out);
            // Drawn in to the chipped faces.
            for p in &mut out[from..] { let (mut a, mut b) = (0., 1.); for _ in 0..9 { let c = (a + b) * 0.5; if shape.dist(*p * c) < 0. { a = c } else { b = c } } *p = *p * a; }
        }
        Shape::Block(h, _) => {
            // Each pair of faces in rows, with the edges kept straight. Doubles along the edges fall to the sieve.
            for (k, (a, b, c)) in [(h.0, h.1, h.2), (h.1, h.2, h.0), (h.2, h.0, h.1)].into_iter().enumerate() {
                let (rows, n) = ((2. * a / (s * ROW)).round().larger(1.) as i32, (2. * b / s).round().larger(1.) as i32);
                for i in 0..=rows {
                    let odd = i % 2;
                    for j in 0..=n + odd {
                        let (x, y) = (a * (2. * i as f32 / rows as f32 - 1.), b * (2. * (j as f32 - 0.5 * odd as f32).clamp(0., n as f32) / n as f32 - 1.));
                        for z in [-c, c] { out.push(match k { 0 => v(x, y, z), 1 => v(z, x, y), _ => v(y, z, x) }); }
                    }
                }
            }
        }
        Shape::Cyl(r, h, _) => turned(s, &[(0., h), (r, h), (r, -h), (0., -h)], out),
        Shape::Cone(a, b, h) => turned(s, &[(0., h), (b, h), (a, -h), (0., -h)], out),
        Shape::Ring(a, b) => { let n = (TAU * b / s).round().larger(3.); for i in 0..n as i32 { let (z, x) = (i as f32 / n * TAU).sine_cosine(); ring(s, i % 2 == 1, a + b * x, b * z, out); } }
        Shape::Limb(l, a, b) => {
            let lean = ((a - b) / l).clamp(-0.99, 0.99).arcsine();
            // Down over one end, along, and round the other.
            let cap = |r: f32| (r * (PI * 0.5) / (s * ROW)).round().larger(1.) as i32;
            for i in 0..cap(b) { let (q, c) = (i as f32 / cap(b) as f32 * (PI * 0.5 - lean)).sine_cosine(); ring(s, i % 2 == 1, b * q, l + b * c, out); }
            let (p, e) = ((b * lean.cosine(), l + b * lean.sine()), (a * lean.cosine(), a * lean.sine()));
            let n = ((p.0 - e.0).hypotenuse(p.1 - e.1) / (s * ROW)).round().larger(1.);
            for i in 0..n as i32 { let u = i as f32 / n; ring(s, i % 2 == 1, lerp(p.0, e.0, u), lerp(p.1, e.1, u), out); }
            for i in 0..=cap(a) { let (q, c) = (PI * 0.5 - lean + i as f32 / cap(a) as f32 * (PI * 0.5 + lean)).sine_cosine(); ring(s, (n as i32 + i) % 2 == 1, a * q, a * c, out); }
        }
        Shape::Cloth(c) => {
            let mut r = c.top - s * 0.9;
            while r > 0. { round(s, false, 0., |t| (r * c.flat * t.cosine(), r * t.sine()), out); r -= s; }
            let n = (c.h.hypotenuse(c.hem - c.top) / (s * ROW)).round().larger(1.);
            for i in 0..=n as i32 {
                let u = i as f32 / n;
                let from = out.len();
                round(s, i % 2 == 1, -c.h * u, |t| { let r = c.reach(u, t); (r * t.cosine() * c.flat + c.sway.0 * u * u, r * t.sine() + c.sway.1 * u * u) }, out);
                // The hem is torn.
                if c.rag > 0. { let mut k = from; while k < out.len() { let p = out[k]; let t = (p.1 - c.sway.1 * u * u).arctangent2((p.0 - c.sway.0 * u * u) / c.flat); if c.h * (1. - u) < c.tear(t) { out.swap_remove(k); } else { k += 1; } } }
            }
        }
        Shape::Crystal(r, up, down, n) => {
            let seg = TAU / n;
            for (h, sign) in [(up, 1.), (down, -1.)] {
                let steps = (r.hypotenuse(h) / (s * ROW)).round().larger(1.) as i32;
                for i in (sign < 0.) as i32..=steps { let u = i as f32 / steps as f32; round(s, i % 2 == 1, h * u * sign, |t| { let a = (t / seg - (t / seg).round()) * seg; let q = r * (1. - u) / a.cosine(); (q * t.cosine(), q * t.sine()) }, out); }
            }
        }
    }
}

// -------------------------------------------------------------- who is next to whom
/// Points by the cell they are in. Cells share buckets now and then, so a point may turn up that is far away, or twice.
struct Cells { side: f32, first: Vec<u32>, next: Vec<u32> }
const BUCKETS: usize = 1 << 15;
impl Cells {
    fn new(side: f32) -> Cells { Cells { side, first: vec![u32::MAX; BUCKETS], next: vec![] } }
    fn cell(&self, p: V) -> [i32; 3] { [p.0, p.1, p.2].map(|x| (x / self.side).floor() as i32) }
    fn bucket(c: [i32; 3]) -> usize { (c[0].wrapping_mul(73_856_093) ^ c[1].wrapping_mul(19_349_663) ^ c[2].wrapping_mul(83_492_791)) as u32 as usize % BUCKETS }
    /// The next point, numbered in the order they come.
    fn add(&mut self, p: V) {
        let b = Cells::bucket(self.cell(p));
        self.next.push(self.first[b]);
        self.first[b] = self.next.len() as u32 - 1;
    }
    /// Hands everything in the cells that come within `r` of p to `f`, until it says false.
    fn about(&self, p: V, r: f32, mut f: impl FnMut(usize) -> bool) -> bool {
        let (a, b) = (self.cell(p - v(r, r, r)), self.cell(p + v(r, r, r)));
        for x in a[0]..=b[0] { for y in a[1]..=b[1] { for z in a[2]..=b[2] {
            let mut i = self.first[Cells::bucket([x, y, z])];
            while i != u32::MAX { if !f(i as usize) { return false; } i = self.next[i as usize]; }
        } } }
        true
    }
    /// Nothing that faces the same way is there yet.
    fn free(&self, p: V, n: V, r: f32, spots: &[V], faces: &[V]) -> bool {
        self.about(p, r, |i| { let o = spots[i] - p; o.dot(o) > r * r || faces[i].dot(n) < 0.4 })
    }
}

/// What a plate hangs by, at most.
const STRAPS: usize = 12;
/// Up to five close by, each naming the other; then whatever hangs apart is tied to the nearest thing with a slot left.
/// The body is tied together first and by itself, so that it holds without what it wears; each plate of that (`plate`, 0
/// for the body) hangs on it by straps of its own.
pub(crate) async fn neighbours(spots: &[V], plate: &[u16], gap: f32, big: &[f32]) -> Vec<[u16; 6]> {
    let n = spots.len();
    let (mut near, mut held) = (vec![[NONE; 6]; n], vec![0usize; n]);
    let mut root: Vec<u32> = (0..n as u32).collect();
    fn top(root: &mut [u32], mut i: usize) -> usize { while root[i] as usize != i { root[i] = root[root[i] as usize]; i = root[i] as usize; } i }
    // Points sorted by cell, so that neighbours lie near each other in memory too.
    let most = big.iter().fold(1f32, |a, b| a.larger(*b));
    let side = gap * 1.7 * most;
    // Between two that are not the same size, by the bigger.
    let wide = |i: usize, j: usize| big[i].larger(big[j]);
    let cell = |p: V| [p.0, p.1, p.2].map(|x| (x / side).floor() as i32);
    let mut order: Vec<(u32, u32)> = spots.iter().enumerate().map(|(i, &p)| (Cells::bucket(cell(p)) as u32, i as u32)).collect();
    order.sort_unstable();
    let mut start = vec![0u32; BUCKETS + 1];
    for &(b, _) in &order { start[b as usize + 1] += 1; }
    for b in 0..BUCKETS { start[b + 1] += start[b]; }
    let packed: Vec<(V, u32)> = order.iter().map(|&(_, i)| (spots[i as usize], i)).collect();
    let mut tie = |i: usize, j: usize, most: usize, near: &mut Vec<[u16; 6]>, root: &mut Vec<u32>| {
        if held[i] >= most || held[j] >= most || near[i].contains(&(j as u16)) { return false; }
        near[i][held[i]] = j as u16; near[j][held[j]] = i as u16;
        held[i] += 1; held[j] += 1;
        let (a, b) = (top(root, i), top(root, j));
        root[a.larger(b)] = a.smaller(b) as u32;
        true
    };
    // Each finds who is close once; then the closest are tied first, all round.
    let mut close: Vec<Vec<(f32, u32)>> = vec![vec![]; n];
    for (i, &p) in spots.iter().enumerate() {
        if i % (AT_ONCE * 8) == 0 { breath().await; }
        let c = cell(p);
        for x in -1..=1 { for y in -1..=1 { for z in -1..=1 {
            let b = Cells::bucket([c[0] + x, c[1] + y, c[2] + z]);
            for &(q, j) in &packed[start[b] as usize..start[b + 1] as usize] { let o = q - p; let d = o.dot(o); if j as usize > i && d < side * side && (most == 1. || d < (gap * 1.7 * wide(i, j as usize)).raised(2)) && plate[i] == plate[j as usize] { close[i].push((d.sqrt(), j)); } }
        } } }
        close[i].sort_by(|a, b| a.0.against(&b.0));
    }
    for r in [0.8, 1.15, 1.7] {
        breath().await;
        for (i, close) in close.iter().enumerate() { for &(d, j) in close { if d >= r * gap * most { break; } if most > 1. && d >= r * gap * wide(i, j as usize) { continue; } tie(i, j as usize, 5, &mut near, &mut root); } }
    }
    let mut dressed = plate.iter().all(|p| *p == 0);
    loop {
        breath().await;
        // Every loose piece reaches for the nearest of the body that is not itself, the smallest first.
        let mut pieces: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in (0..n).filter(|&i| dressed || plate[i] == 0) { pieces.entry(top(&mut root, i)).or_default().push(i); }
        if pieces.len() < 2 { if dressed { return near; } dressed = true; continue; }
        let mut pieces: Vec<Vec<usize>> = pieces.into_values().collect();
        pieces.sort_by_key(|p| (p.len(), p[0]));
        // The rest reach for the body, even where what it wears is more than it.
        if dressed && plate.iter().any(|p| *p > 0) { pieces.retain(|p| p.iter().all(|&i| plate[i] > 0)); } else { pieces.pop(); }
        // Where nothing has a seat left to tie anything to, it stays in pieces: whoever asked can see that.
        let mut tied = false;
        for piece in pieces {
            breath().await;
            let own = top(&mut root, piece[0]);
            let mut best = (f32::MAX, 0, 0);
            // A few hundred of its points are enough to find where it comes closest.
            let free: Vec<usize> = piece.iter().copied().filter(|&i| near[i][5] == NONE).collect();
            let free: Vec<usize> = free.iter().copied().step_by(free.len().div_ceil(256).max(1)).collect();
            // What lies further from the box round them than the best so far need not be held against each of them. The box is
            // allowed a hair, so that rounding never decides.
            let (lo, hi) = free.iter().fold((v(f32::MAX, f32::MAX, f32::MAX), v(f32::MIN, f32::MIN, f32::MIN)), |(a, b), &i| { let p = spots[i]; (v(a.0.smaller(p.0), a.1.smaller(p.1), a.2.smaller(p.2)), v(b.0.larger(p.0), b.1.larger(p.1), b.2.larger(p.2))) });
            let far = |p: V| { let o = v((lo.0 - p.0).larger(p.0 - hi.0).larger(0.), (lo.1 - p.1).larger(p.1 - hi.1).larger(0.), (lo.2 - p.2).larger(p.2 - hi.2).larger(0.)); o.dot(o) * 0.999 };
            for j in 0..n {
                if plate[j] > 0 || near[j][5] != NONE || far(spots[j]) > best.0 || top(&mut root, j) == own { continue; }
                for &i in &free { let o = spots[i] - spots[j]; if o.dot(o) < best.0 { best = (o.dot(o), i, j); } }
            }
            if best.0 < f32::MAX { tied |= tie(best.1, best.2, 6, &mut near, &mut root); }
            if plate[piece[0]] == 0 { continue; }
            for &i in free.iter().step_by(free.len().div_ceil(STRAPS).max(1)) {
                if near[i][5] != NONE { continue; }
                breath().await;
                let mut to = (f32::MAX, NONE as usize);
                for j in 0..n { if plate[j] == 0 { let o = spots[i] - spots[j]; let d = o.dot(o); if d < to.0 && near[j][5] == NONE { to = (d, j); } } }
                if to.0 < f32::MAX { tied |= tie(i, to.1, 6, &mut near, &mut root); }
            }
        }
        if !tied { return near; }
    }
}
