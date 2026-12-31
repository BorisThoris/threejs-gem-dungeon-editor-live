//! Close weapon surfaces share their pose and the scene's lights.

mod arm;
mod bow;
mod bracer;
mod crossbow;
pub(crate) mod cut;
mod finish;
mod firearms;
pub(crate) mod flesh;
mod glove;
mod hafted;
mod handheld;
mod held;
mod marks;
pub(crate) mod own;
mod shaft;
mod shield;
mod spot;
mod torch;
mod worn;
pub(crate) mod grip;

use bytemuck::{Pod, Zeroable};
use finish::{BAND, BLADE, BLOCK, BRACE, CORE, HILT, KNOB, RIBS, STRIKES};
use gem_core::ether::Body;
use gem_core::tuning::contact::{ARM, END, GIVES, GUARD};
use gem_matter::{Act, Figure, Part, R, Stuff, V, Zone, plan, smooth};
use crate::camera::{Camera, NEAR};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// The broad blade in the greatsword figure. Its centre sits above the grip.
const BLADE_PART: usize = 11;
const BLADE_CENTRE: f32 = 0.835;
const GREATSWORD_PARTS: u32 = 17;
const MAUL_HEAD: usize = 9;
const MAUL_CENTRE: f32 = 0.87;
const MAUL_PARTS: u32 = 18;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Vertex {
    pub(super) at: [f32; 3],
    normal: [f32; 3],
    pub(crate) local: [f32; 3],
    pub(crate) color: [f32; 4],
    pub(super) depth: f32,
}

/// What is held is drawn at this part of its depth, which is in front of everything.
const CLOSE: f32 = 0.02;
/// Over how much of the edge, from the hand on, a blow goes from there to the depth the rules have.
const ROOT: f32 = 0.2;
/// How far from the eye an edge has to be before its depth is told, in tiles. The rules see nothing nearer either.
const BEFORE: f32 = 0.1;

/// A blow under way: `hand` is where its edge begins and `way` which way its end lies, `reach` how far it strikes, and `share` how
/// much of the depth that has in the rules it is drawn with. With none of it the weapon lies over everything.
#[derive(Clone, Copy)]
pub(crate) struct Strike { hand: V, way: V, reach: f32, share: f32 }

impl Strike {
    /// The edge of a weapon in its grip, from the end that strikes in that stroke, as the rules have it in `gem_core::contact`.
    pub(crate) fn of(f: Figure, act: Act, (at, turn): (V, R), length: f32, reach: f32, share: f32) -> Option<Strike> {
        if share <= 0. { return None; }
        let blade = if (f, act) == (Figure::ArmSpear, Act::Stir) { turn.2 * -1. } else { turn.2 };
        let way = if (f, act) == (Figure::ArmPick, Act::Attack) { turn.0 } else { blade };
        Some(Strike { hand: at + blade * (GUARD * length), way, reach, share })
    }
    /// The same in the world, where `place` puts a point of the hand's space and `go` turns a way in it.
    pub(crate) fn placed(self, place: impl Fn(V) -> V, go: impl Fn(V) -> V) -> Strike { Strike { hand: place(self.hand), way: go(self.way), ..self } }

    /// Draws an edge as far off as the rules have it touch somebody there, so that it goes into a body and not over it.
    pub(crate) fn sink(self, mesh: &mut [Vertex], cam: &Camera) {
        let far = mesh.iter().map(|v| self.rank(v)).fold(f32::MIN, f32::max) - END * self.way.len();
        let end = mesh.iter().filter(|v| self.rank(v) >= far).fold((V::default(), 0.), |a, v| (a.0 + vector(v.at), a.1 + 1.));
        if end.1 == 0. { return; }
        let line = self.line(end.0 * (1. / end.1), cam);
        for v in mesh { line.sinks(v, cam); }
    }
    /// How far along the blow it is.
    fn rank(&self, v: &Vertex) -> f32 { vector(v.at).dot(self.way.norm()) }
    /// Its edge from the hand to there.
    fn line(&self, tip: V, cam: &Camera) -> Line { Line { hand: seen(self.hand, cam), tip: seen(tip, cam), reach: self.reach, share: self.share } }
}

/// So far to the right and up a place is at one tile ahead, and how far ahead.
fn seen(p: V, cam: &Camera) -> (f32, f32, f32) {
    let d = p - vector(cam.eye);
    let z = d.dot(vector(cam.fwd)).max(BEFORE);
    (d.dot(vector(cam.right)) / z, d.dot(vector(cam.up)) / z, z)
}

/// The edge of a blow as the eye sees it, from the hand to where it strikes. `weapon_mesh.wgsl` has `sinks` once more, for weapons that are cut
/// on the card.
#[derive(Clone, Copy, Default)]
struct Line { hand: (f32, f32, f32), tip: (f32, f32, f32), reach: f32, share: f32 }

impl Line {
    fn sinks(&self, v: &mut Vertex, cam: &Camera) {
        let (hand, tip) = (self.hand, self.tip);
        let (x, y) = (tip.0 - hand.0, tip.1 - hand.1);
        let long = (x * x + y * y).max(1e-4);
        let (a, b, z) = seen(vector(v.at), cam);
        if z <= BEFORE { return; }
        let on = (((a - hand.0) * x + (b - hand.1) * y) / long).clamp(0., 1.);
        // What lies behind something else of the weapon stays behind it: only the line itself is moved.
        let line = 1. / ((1. - on) / hand.2 + on / tip.2);
        let reaches = (ARM + (self.reach + GIVES - ARM) * on) / (1. + a * a + b * b).sqrt();
        let shown = (reaches + z - line).max(NEAR);
        // Never nearer than it lies at rest: at the eye itself all of it would be equally deep, and what is behind would show through.
        let depth = ((1. - NEAR / shown) / (1. - NEAR / z)).max(v.depth);
        v.depth += (depth - v.depth) * self.share * smooth(0., ROOT, on);
    }
}

/// A blade that is longer than its figure has it: from `at` on each length of `way` is so much more than one.
#[derive(Clone, Copy)]
pub(crate) struct Grown { pub at: V, pub way: V, pub by: f32, /// Which way its two edges lie.
    pub side: V, /// How far its end is bent aside, and how long the blade is that bends.
    pub bent: V, pub long: f32 }

/// How much narrower a real blade is than the figure has it, at so much of its length: it tapers evenly from 5 cm at the cross to 2 near the
/// point. Measured from the Knight of Albion, a sword of type XII, 80 cm long and 2 inches wide at its base.
const TAPER: [(f32, f32); 6] = [(0., 1.), (0.105, 0.94), (0.385, 0.81), (0.656, 0.67), (0.836, 0.69), (0.946, 1.)];
fn tapers(at: f32) -> f32 { TAPER.windows(2).find(|w| at < w[1].0).map_or(1., |w| w[0].1 + (w[1].1 - w[0].1) * ((at - w[0].0) / (w[1].0 - w[0].0)).max(0.)) }
/// How long the blade of the figure is from the cross on.
const BLADE_LONG: f32 = 1.;

impl Grown {
    pub(crate) fn placed(self, place: impl Fn(V) -> V, go: impl Fn(V) -> V) -> Grown { Grown { at: place(self.at), way: go(self.way), side: go(self.side), bent: go(self.bent), ..self } }
    /// Where a corner of the surface is then. `weapon_mesh.wgsl` has this once more, for weapons that are cut on the card.
    fn lays(&self, mut v: Vertex) -> Vertex {
        let (long, wide, d, n) = (self.way.dot(self.way), self.side.dot(self.side), vector(v.at) - self.at, vector(v.normal));
        let far = d.dot(self.way) / long;
        if far <= 0. { return v; }
        let slim = self.side * (d.dot(self.side) / wide * (tapers(far / BLADE_LONG) - 1.));
        let out = far / self.long;
        v.at = array(vector(v.at) + self.way * (far * self.by) + slim + self.bent * (out * out));
        v.normal = array((n - self.way * (n.dot(self.way) * (self.by / (1. + self.by) / long))).norm());
        v
    }
    /// The grains go by their parts and the surface by itself, since one part of it bears the hilt as well.
    /// Of the surface only what looks at the eye is left: in a blow its depth changes so much along so little of it that the far side would
    /// come through.
    pub(crate) fn grow(self, parts: &mut [Part], mesh: &mut Vec<Vertex>, first: usize, eye: V) {
        let long = self.way.dot(self.way);
        let more = |v: V| self.way * (v.dot(self.way) / long * self.by);
        // A blade that is held at one end bends the more the further out.
        let aside = |v: V| { let far = v.dot(self.way) / long / self.long; self.bent * (far * far) };
        for p in parts {
            if (p.at - self.at).dot(self.way) <= 0. { continue; }
            p.at = p.at + more(p.at - self.at) + aside(p.at - self.at);
            p.turn = R(p.turn.0 + more(p.turn.0), p.turn.1 + more(p.turn.1), p.turn.2 + more(p.turn.2));
        }
        for v in &mut mesh[first..] { *v = self.lays(*v); }
        let mut kept = first;
        for i in (first..mesh.len()).step_by(3) {
            if !faces(&mesh[i..i + 3], eye) { continue; }
            for k in 0..3 { mesh[kept + k] = mesh[i + k]; }
            kept += 3;
        }
        mesh.truncate(kept);
    }
}

/// Whether the outside of a face is what the eye sees of it.
fn faces(face: &[Vertex], eye: V) -> bool {
    let [a, b, c] = [0, 1, 2].map(|k| vector(face[k].at));
    let n = (b - a).cross(c - a);
    n.dot(eye - a) * n.dot(vector(face[0].normal) + vector(face[1].normal) + vector(face[2].normal)) >= 0.
}

fn array(v: V) -> [f32; 3] { [v.0, v.1, v.2] }
fn vector(v: [f32; 3]) -> V { V(v[0], v[1], v[2]) }

fn face(out: &mut Vec<Vertex>, points: [V; 4], color: [f32; 4]) {
    let n = (points[1] - points[0]).cross(points[2] - points[0]).norm();
    let indices = [0, 1, 2, 0, 2, 3];
    let count = if (points[3] - points[0]).len() > 0.00001 { 6 } else { 3 };
    for &i in &indices[..count] {
        let p = array(points[i]);
        out.push(Vertex { at: p, local: p, normal: array(n), color, depth: CLOSE });
    }
}

/// Rings around a swept shaft. The inner faces at either end are closed.
fn round(out: &mut Vec<Vertex>, rows: &[(V, f32, f32)], colors: &[[f32; 4]]) {
    let ring = |row: (V, f32, f32), i| {
        let a = i as f32 * TAU / 12.;
        row.0 + V(row.1 * a.cos(), row.2 * a.sin(), 0.)
    };
    for (j, pair) in rows.windows(2).enumerate() {
        for i in 0..12 {
            face(out, [ring(pair[0], i), ring(pair[0], i + 1), ring(pair[1], i + 1), ring(pair[1], i)], colors[j % colors.len()]);
        }
    }
    for (row, sign) in [(rows[0], -1), (rows[rows.len() - 1], 1)] {
        for i in 0..12 {
            face(out, [row.0, ring(row, i), ring(row, i + sign), row.0], colors[0]);
        }
    }
}

fn blade(out: &mut Vec<Vertex>) {
    // The cutting edges, the sloped bevels and the hollow run down both sides.
    let rows = [(0.145, 0.075, 0.018), (0.25, 0.078, 0.020), (0.52, 0.074, 0.018),
        (0.90, 0.065, 0.016), (1.19, 0.051, 0.013), (1.38, 0.035, 0.010), (1.53, 0.001, 0.001)];
    let section = [(-1., 0.), (-0.68, 0.91), (-0.29, 0.96), (-0.14, 0.58), (0.14, 0.58), (0.29, 0.96), (0.68, 0.91),
        (1., 0.), (0.68, -0.91), (0.29, -0.96), (0.14, -0.58), (-0.14, -0.58), (-0.29, -0.96), (-0.68, -0.91)];
    let p = |row: (f32, f32, f32), i: usize| { let (x, y) = section[i % section.len()]; V(x * row.1, y * row.2, row.0) };
    for pair in rows.windows(2) {
        for i in 0..section.len() {
            let steel = match i {
                0 | 6 | 7 | 13 => BLADE[0],
                2..=4 | 9..=11 => BLADE[1],
                _ => BLADE[2],
            };
            face(out, [p(pair[0], i + 1), p(pair[0], i), p(pair[1], i), p(pair[1], i + 1)], steel);
        }
    }
}

fn hilt(out: &mut Vec<Vertex>) {
    let ([iron, edge], brass, leather) = (HILT, KNOB, BAND);
    let at = |z, x, y| (V(0., 0., z), x, y);
    let mut wrap = Vec::new();
    for i in 0..=48 {
        let z = -0.405 + i as f32 * 0.011;
        let r = 0.034 + if i % 4 == 2 { 0.0025 } else { 0. };
        wrap.push(at(z, r, r * 0.91));
    }
    round(out, &wrap, &leather);
    round(out, &[at(-0.455, 0.028, 0.025), at(-0.441, 0.057, 0.040), at(-0.413, 0.060, 0.044),
        at(-0.390, 0.040, 0.037), at(-0.379, 0.034, 0.032)], &[brass, iron, iron, edge]);
    round(out, &[at(0.106, 0.036, 0.034), at(0.115, 0.050, 0.039), at(0.173, 0.062, 0.038),
        at(0.196, 0.052, 0.031)], &[brass, iron, brass]);
    for sign in [-1., 1.] {
        let begin = out.len();
        let quillon = |z: f32, x: f32, y: f32, sweep: f32| (V(sweep, 0., z), x, y);
        round(out, &[quillon(0.020, 0.032, 0.032, 0.),
            quillon(0.104, 0.032, 0.025, 0.006), quillon(0.199, 0.026, 0.019, 0.025),
            quillon(0.260, 0.018, 0.019, 0.057), quillon(0.278, 0.010, 0.012, 0.065)],
            &[iron, iron, edge, brass]);
        for v in &mut out[begin..] {
            let V(x, y, z) = vector(v.at);
            let V(nx, ny, nz) = vector(v.normal);
            v.at = array(V(sign * z, y, 0.15 + x));
            v.local = v.at;
            v.normal = array(V(sign * nz, ny, nx));
        }
    }
    for sign in [-1., 1.] {
        face(out, [V(sign * 0.051, -0.018, 0.39), V(sign * 0.145, 0., 0.53),
            V(sign * 0.075, -0.015, 0.46), V(sign * 0.051, -0.018, 0.39)], iron);
        face(out, [V(sign * 0.051, 0.018, 0.39), V(sign * 0.075, 0.015, 0.46),
            V(sign * 0.145, 0., 0.53), V(sign * 0.051, 0.018, 0.39)], edge);
    }
}

fn greatsword() -> &'static [Vertex] {
    static STEEL: OnceLock<Vec<Vertex>> = OnceLock::new();
    STEEL.get_or_init(|| {
        let mut v = Vec::new();
        blade(&mut v);
        hilt(&mut v);
        v
    })
}

fn maul() -> &'static [Vertex] {
    static IRON: OnceLock<Vec<Vertex>> = OnceLock::new();
    IRON.get_or_init(|| {
        let mut mesh = vec![];
        let row = |z, x, y| (V(0., 0., z), x, y);
        let (oak, iron, face_steel, brass) = (CORE, BLOCK, STRIKES, BRACE);
        round(&mut mesh, &[row(-0.500, 0.041, 0.037), row(-0.468, 0.052, 0.043),
            row(-0.33, 0.045, 0.041), row(0., 0.045, 0.038), row(0.45, 0.041, 0.037),
            row(0.68, 0.048, 0.044), row(0.96, 0.052, 0.041)], &[brass, oak, oak, oak, oak, iron]);
        let [rear, lead] = gem_matter::hands::long_grips(Figure::ArmMaul);
        for (center, before, after) in [(rear, 0.105, 0.115), (lead, 0.112, 0.120)] {
            let rings: Vec<_> = (0..=14).map(|i| {
                let r = if i % 3 == 1 { 0.048 } else { 0.046 };
                row(center - before + (before + after) * i as f32 / 14., r, r * 0.89)
            }).collect();
            round(&mut mesh, &rings, &RIBS);
        }

        // A forged cheek between two hard striking faces. The chamfers show at each edge of the iron.
        let profile = [(-0.287, 0.091, 0.098), (-0.269, 0.111, 0.119),
            (-0.220, 0.109, 0.115), (-0.180, 0.092, 0.103), (-0.150, 0.092, 0.103),
            (0.0, 0.095, 0.105), (0.150, 0.092, 0.103), (0.180, 0.092, 0.103),
            (0.220, 0.109, 0.115), (0.269, 0.111, 0.119), (0.287, 0.091, 0.098)];
        let section = [(1., 0.79), (0.78, 1.), (-0.78, 1.), (-1., 0.79),
            (-1., -0.79), (-0.78, -1.), (0.78, -1.), (1., -0.79)];
        let p = |(x, y, z): (f32, f32, f32), i: usize| {
            let (a, b) = section[i % section.len()];
            V(x, y * a, MAUL_CENTRE + z * b)
        };
        for (i, pair) in profile.windows(2).enumerate() {
            let material = match i { 3 | 6 => brass, 0 | 1 | 8 | 9 => face_steel, _ => iron };
            for j in 0..section.len() {
                face(&mut mesh, [p(pair[0], j), p(pair[0], j + 1), p(pair[1], j + 1), p(pair[1], j)], material);
            }
        }
        for end in [profile[0], profile[profile.len() - 1]] {
            let centre = V(end.0, 0., MAUL_CENTRE);
            for j in 0..section.len() {
                face(&mut mesh, [centre, p(end, j), p(end, j + 1), centre], face_steel);
            }
        }
        let wedge = [(0.171, 0.075, 0.774, 0.801), (0.307, 0.064, 0.724, 0.791), (0.342, 0.055, 0.726, 0.746)];
        let corner = |(x, y, low, high): (f32, f32, f32, f32), i: usize| {
            V(x, if i < 2 { -y } else { y }, if i == 0 || i == 3 { low } else { high })
        };
        for pair in wedge.windows(2) {
            for i in 0..4 {
                let j = (i + 1) % 4;
                face(&mut mesh, [corner(pair[0], i), corner(pair[0], j), corner(pair[1], j), corner(pair[1], i)], iron);
            }
        }
        face(&mut mesh, std::array::from_fn(|i| corner(wedge[2], i)), face_steel);
        mesh
    })
}

/// The drawn steel sits in the same grip as the figure, including forged dimensions and the point's movement at contact.
pub(crate) use bow::nock as bow_nock;
pub(crate) use torch::held_grip as torch_grip;

/// These meshes use the posed haft as their base, before the first arm part.
pub(crate) fn separate_haft(f: Figure) -> bool {
    matches!(f, Figure::ArmBill | Figure::ArmPick | Figure::ArmStaff | Figure::ArmFlail)
}

/// The radial scale of the actual hilt after its forged proportions are applied.
pub(crate) fn grip_width(f: Figure, parts: &[Part]) -> f32 {
    let i = match f {
        Figure::ArmGreatsword => BLADE_PART,
        Figure::ArmMaul => MAUL_HEAD,
        f if separate_haft(f) => 0,
        Figure::ArmSword | Figure::ArmAxe | Figure::ArmKnife | Figure::ArmSpear => match handheld::model(f) {
            Some((anchor, ..)) => anchor,
            None => return 1.,
        },
        _ => return firearms::frame(f, parts).map_or(1., |(_, turn)| turn.0.len()),
    };
    parts.get(i).map_or(1., |p| p.turn.0.len())
}

pub(crate) fn draw(out: &mut Vec<Vertex>, figure: Figure, skin: &Body, parts: &[Part], glow: f32, hot: f32) -> u32 {
    lay(out, figure, skin, parts, (glow, hot), true)
}

/// Without `tint` it has the finishes it was given, and not the color of its steel over them.
fn lay(out: &mut Vec<Vertex>, figure: Figure, skin: &Body, parts: &[Part], (glow, hot): (f32, f32), tint: bool) -> u32 {
    if figure == Figure::Torch { return torch::draw(out, skin, parts, hot); }
    if glow > 0. || hot > 0. { return 0; }
    if let Some(hidden) = firearms::draw(out, figure, skin, parts) { return hidden; }
    if figure == Figure::ArmShield { return shield::draw(out, skin, parts); }
    let share = skin.share(Zone::Held);
    if share < 0.92 { return 0; }
    if matches!(figure, Figure::ArmCrossbow | Figure::WCrossbow) {
        return if share == 1. { crossbow::draw(out, parts) } else { 0 };
    }
    if figure == Figure::ArmBow { return if share == 1. { bow::draw(out, parts) } else { 0 }; }
    if shaft::draws(figure) {
        return if whole_shaft(figure, skin) { shaft::draw(out, figure, parts) } else { 0 };
    }
    if separate_haft(figure) {
        return if shows_plain_steel(figure, skin, share) { hafted::draw(out, figure, parts, share, tint) } else { 0 };
    }
    let (anchor, centre, hidden, geometry) = match figure {
        Figure::ArmGreatsword | Figure::WGreatsword if share == 1. => (BLADE_PART, V(0., 0., BLADE_CENTRE), GREATSWORD_PARTS, greatsword()),
        Figure::ArmMaul | Figure::WMaul if share == 1. => (MAUL_HEAD, V(0., 0., MAUL_CENTRE), MAUL_PARTS, maul()),
        _ => {
            let Some(model) = handheld::model(figure) else { return 0; };
            if !shows_plain_steel(figure, skin, share) { return 0; }
            model
        }
    };
    let Some(part) = parts.get(anchor) else { return 0; };
    // As it was made: what has become of it since is on each place by itself (`own`).
    let Some(steel) = steel_grain(figure, anchor).filter(|_| !skin.skin.is_empty()).map(|i| &plan(figure).slots[i]) else { return 0; };
    let color = steel.rgb.map(|c| (c as f32 / 150.).clamp(0.60, 1.20));
    let put = grip::Put::new(part.at - part.turn.go(centre), part.turn);
    out.extend(geometry.iter().map(|&v| {
        let finish = if tint && v.local[2] > 0.15 && v.color[3] > 0.6 {
            [color[0], color[1], color[2], 1. - (1. - share) * 2.]
        } else { [1.; 4] };
        put.on(v, finish)
    }));
    hidden
}

/// The same in a hand, close to the eye, where every place looks like the grains that are there. A shaft keeps its faces, for it is the
/// same one in the air. What is cut so finely goes to `cuts`, and without them to `out` with all its corners.
pub(crate) fn draw_near<'a>(out: &mut Vec<Vertex>, cuts: Option<&mut cut::Cuts>, f: Figure, body: impl Into<own::Skin<'a>>, parts: &[Part], glow: f32, hot: f32) -> u32 {
    let (from, body) = (out.len(), body.into());
    let hidden = draw(out, f, &body, parts, glow, hot);
    own::dress(out, cuts, from, f, body, hidden, !shaft::draws(f));
    hidden
}

/// Complete weapons with shared surface models use them in the world and in a hand.
pub(crate) fn draw_loose(out: &mut Vec<Vertex>, f: Figure, body: &Body, parts: &[Part], ground: f32, depth: f32) -> bool {
    if !matches!(f, Figure::WGreatsword | Figure::WMaul | Figure::WCrossbow) || body.left as usize != body.skin.len() {
        return false;
    }
    let from = out.len();
    let covered = draw(out, f, body, parts, 0., 0.);
    if covered == 0 { return false; }
    own::dress(out, None, from, f, body.into(), covered, false);
    place_mesh(&mut out[from..], ground, depth);
    true
}

pub(crate) fn is_arrow(f: Figure) -> bool {
    (Figure::Arrow as usize..=Figure::BalmArrow as usize).contains(&(f as usize))
}

/// A complete shaft keeps the same surface after it leaves the hand.
pub(crate) fn draw_world_shaft(out: &mut Vec<Vertex>, f: Figure, body: &Body, parts: &[Part], ground: f32) -> bool {
    if !shaft::draws(f) || !whole_shaft(f, body) { return false; }
    let from = out.len();
    let covered = shaft::draw(out, f, parts);
    own::dress(out, None, from, f, body.into(), covered, false);
    place_mesh(&mut out[from..], ground, 1.);
    covered != 0
}

fn whole_shaft(f: Figure, body: &Body) -> bool {
    // The grain model shows the changes that a complete surface cannot.
    body.left as usize == body.skin.len() && !plan(f).slots.iter().zip(&body.skin).any(|(s, g)|
        g.heat > 0 || s.stuff != g.stuff || s.glow != g.glow || s.rgb != g.rgb)
}

pub(crate) fn draw_world_torch(out: &mut Vec<Vertex>, body: &Body, parts: &[Part]) -> u32 {
    let from = out.len();
    let covered = torch::draw(out, body, parts, 0.);
    own::dress(out, None, from, Figure::Torch, body.into(), covered, false);
    place_mesh(&mut out[from..], 0., 1.);
    covered
}

fn place_mesh(mesh: &mut [Vertex], ground: f32, depth: f32) {
    for v in mesh {
        v.at[2] += ground;
        v.depth = depth;
    }
}

fn shows_plain_steel(f: Figure, skin: &Body, share: f32) -> bool {
    let edge = plan(f).slots.iter().zip(&skin.skin);
    // A coating or heated edge needs the individual grains to show exactly where it has changed.
    if edge.clone().any(|(s, g)| s.zone == Zone::Held && (s.stuff != g.stuff || s.glow != g.glow || g.heat > 0)) { return false; }
    if share == 1. { return true; }
    // A little wear dulls the finish. An absent blade or head must still show what is left.
    let length = gem_core::snaps::length(f);
    edge.enumerate().any(|(i, (s, g))| s.zone == Zone::Held && s.stuff == Stuff::Iron && g.held
        && !length.keeps(gem_core::snaps::Broke::Snapped, i))
}

fn steel_grain(figure: Figure, anchor: usize) -> Option<usize> {
    static STEEL: [OnceLock<Option<usize>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *STEEL[figure as usize].get_or_init(|| plan(figure).slots.iter().position(|s| s.part as usize == anchor && s.normal.1.abs() > 0.9))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{hands, pose};

    /// Steel is never dark, whatever a smith puts in it. Blood and void are nothing like it, and have all of their colour.
    #[test]
    fn only_what_is_no_metal_is_dark() {
        use gem_core::{Weapon, make::Make};
        for (w, stock) in [(Weapon::Sword, 8), (Weapon::Knife, 11)].into_iter().chain((1..=7).flat_map(|s| [Weapon::Sword, Weapon::Knife, Weapon::Greatsword].map(|w| (w, s)))) {
            for seed in 1..10 {
                let m = Make::read(&format!("{seed:08x}{:02x}10{stock:x}0", w as u8)).expect("a mark that can be read");
                let f = w.arm();
                let blade = |body: &Body| {
                    let (mut parts, mut out) = (vec![], vec![]);
                    pose(f, gem_matter::Act::Idle, 0., &mut parts);
                    draw_near(&mut out, None, f, body, &parts, 0., 0.);
                    out.retain(|v| v.local[2] > 0.4);
                    [0, 1, 2].map(|c| out.iter().map(|v| v.color[c]).sum::<f32>() / out.len() as f32)
                };
                let mut body = Body::whole(f);
                let plain = blade(&body);
                crate::hands::inlay(&mut body, f, m);
                let seen = blade(&body);
                let left = [0, 1, 2].map(|c| seen[c] / plain[c]);
                let (low, high) = left.into_iter().fold((f32::MAX, 0f32), |(l, h), v| (l.min(v), h.max(v)));
                assert_eq!(low < 0.35 && high > low * 2., stock > 7, "{} of stock {stock}: {left:.2?} of plain steel", m.name(w));
                assert!(stock > 7 || low > 0.5, "{} of stock {stock} is dark: {left:.2?} of plain steel", m.name(w));
            }
        }
    }

    #[test]
    fn a_parry_keeps_the_blade_across_the_sight_while_the_grip_yields() {
        use crate::{camera::Camera, grains::Grains, hands::parry};
        let f = Figure::ArmSword;
        let body = Body::whole(f);
        let (anchor, centre, _, mesh) = handheld::model(f).expect("a sword mesh");
        let length = mesh.iter().map(|v| v.local[2]).max_by(f32::total_cmp).unwrap();
        let heel = V(0., 0., 0.175) - centre;
        let tip = V(0., 0., length) - centre;
        for tan in [(1., 9. / 16.), (1.45, 0.56), (0.72, 0.58)] {
            let mut view = Camera::default();
            (view.fwd, view.right, view.up, view.tan) = ([1., 0., 0.], [0., 1., 0.], [0., 0., 1.], tan);
            let mut guard_base = [V::default(); 2];
            for (i, age) in [0., 0.035].into_iter().enumerate() {
                let (cross, jolt) = parry::catch(age);
                let mut right = [(0., 0.); 2];
                for left in [false, true] {
                    let mut out = Grains::default();
                    let cam = view.turned(0., -0.11 * jolt);
                    out.held_on(f, &body, Act::Carry, cross, V(-0.24 - 0.15 * jolt, 0., 0.20), &cam, 0., 0., left);
                    let project = |at| {
                        let V(ahead, across, up) = out.in_hand(anchor as u16, at);
                        assert!(ahead > 0.5);
                        (across / (ahead * tan.0), up / (ahead * tan.1))
                    };
                    let [base, end] = [project(heel), project(tip)];
                    if !left {
                        guard_base[i] = out.in_hand(anchor as u16, heel);
                        assert!(base.0 > 0.04 && end.0 < -0.28, "{tan:?} at {age}: {base:?} {end:?}");
                        let crossing = base.1 + (end.1 - base.1) * base.0 / (base.0 - end.0);
                        assert!((-0.74..-0.025).contains(&crossing), "{tan:?} at {age}: {crossing}");
                        right = [base, end];
                    } else {
                        for (a, b) in [base, end].into_iter().zip(right) {
                            assert!((a.0 + b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5);
                        }
                    }
                }
            }
            assert!(guard_base[0].0 - guard_base[1].0 > 0.10, "the caught grip should yield backwards");
        }
        assert_eq!(parry::catch(parry::RECOVER), (0., 0.));
    }

    /// How far off something of that depth looks as if it were, straight ahead.
    fn looks(v: &Vertex, cam: &crate::camera::Camera) -> f32 {
        let z = (vector(v.at) - vector(cam.eye)).dot(vector(cam.fwd));
        NEAR / (1. - v.depth * (1. - NEAR / z))
    }

    #[test]
    fn a_blade_in_its_blow_is_as_deep_as_its_reach_and_the_hand_is_not() {
        use crate::{camera::Camera, grains::Grains};
        let mut cam = Camera::default();
        (cam.fwd, cam.right, cam.up, cam.tan) = ([1., 0., 0.], [0., 1., 0.], [0., 0., 1.], (1., 9. / 16.));
        for (f, act) in [(Figure::ArmSword, Act::Attack), (Figure::ArmSword, Act::Open), (Figure::ArmAxe, Act::Attack), (Figure::ArmMaul, Act::Attack)] {
            for left in [false, true] { for reach in [1.4, 2.2] {
                let u = hands::BLOW_LANDS;
                let drawn = |share| {
                    let mut out = Grains::default();
                    out.strike = Strike::of(f, act, hands::grip(f, act, u), 1., reach, share);
                    out.held_on(f, &Body::whole(f), act, u, V::default(), &cam, 0., 0., left);
                    out.held_corners(&cam)
                };
                let (still, blow) = (drawn(0.), drawn(1.));
                assert!(!blow.is_empty() && still.len() == blow.len());
                assert!(still.iter().zip(&blow).all(|(a, b)| a.at == b.at && a.depth == CLOSE), "{f:?}: only the depth is another");
                let long = |v: &Vertex| v.local[2];
                // The grip and what is under it.
                assert!(blow.iter().filter(|v| long(v) < 0.05).all(|v| v.depth < 0.1), "{f:?} {act:?}: the hand lies over everything");
                // A hide tells its places in a measure of its own, and no weapon ends in one.
                let hard = || blow.iter().filter(|v| (v.color[3] * 0.5) as u8 != gem_matter::looks::Lies::Creased as u8);
                let end = hard().map(long).fold(0., f32::max);
                let tip: Vec<_> = hard().filter(|v| long(v) > end - 0.01).collect();
                let far = tip.iter().map(|v| {
                    let d = vector(v.at);
                    looks(v, &cam) * d.len() / d.0
                }).sum::<f32>() / tip.len() as f32;
                assert!((far - reach - GIVES).abs() < 0.25, "{f:?} {act:?}, left {left}: the end is {far:.2} off and reaches {:.2}", reach + GIVES);
            } }
        }
    }

    #[test]
    fn a_weapon_at_rest_is_never_hidden_by_a_wall() {
        use crate::{camera::Camera, grains::Grains, hands::Hands};
        use gem_core::{Act as Does, Input, Weapon, World, tuning::DT};
        for weapon in [Weapon::Sword, Weapon::Maul] { for x in [6.2, 6.5] {
            let mut w = World::lab_walls(5, gem_core::map::Biome::Stone, 1);
            w.lab_stand(x, 8.5);
            w.equip(weapon);
            w.player.face = 0.;
            let (mut hands, mut out, mut cam) = (Hands::default(), Grains::default(), Camera::default());
            let (mut rests, mut blows) = (0, 0);
            for i in 0..130 {
                w.step(&Input { aim: Some(0.), attack: i == 65, ..Default::default() });
                out.begin(DT, gem_core::inspect::Lens::Off);
                cam.follow(&w, 0., gem_core::View::default(), 0., DT, false);
                cam.tan = (1., 9. / 16.);
                hands.hold(&w, &w.events, &cam, &mut out, (640., 360.), w.time, DT, false, false, None);
                let room = w.weapon_clearance([true; 2]).into_iter().fold(f32::MAX, f32::min);
                let held = out.held_corners(&cam);
                if i < 65 {
                    rests += held.len();
                    assert!(held.iter().all(|v| v.depth == CLOSE), "{weapon:?} at {x}: a weapon at rest has a depth of its own");
                }
                // Hard by a wall a blow stays in front of it as well.
                blows += usize::from(w.player.act == Does::Attack);
                for v in &held { assert!(looks(v, &cam) < room, "{weapon:?} at {x}: it is {:.2} deep and the wall {room:.2} off", looks(v, &cam)); }
            }
            assert!(rests > 0 && blows > 0, "{weapon:?} at {x}: {rests} places at rest, {blows} frames of a blow");
        } }
    }

    #[test]
    fn solid_weapons_use_the_grip_and_keep_the_arms_separate() {
        for (f, anchor, centre, hidden, mesh) in [
            (Figure::ArmGreatsword, BLADE_PART, BLADE_CENTRE, GREATSWORD_PARTS, greatsword()),
            (Figure::ArmMaul, MAUL_HEAD, MAUL_CENTRE, MAUL_PARTS, maul()),
        ] {
            let p = plan(f);
            assert!(p.slots.iter().filter(|s| s.zone == Zone::Held).all(|s| u32::from(s.part) < hidden), "{f:?}");
            assert!(p.slots.iter().filter(|s| matches!(s.zone, Zone::ArmL | Zone::ArmR)).all(|s| u32::from(s.part) >= hidden), "{f:?}");
            assert!(steel_grain(f, anchor).is_some(), "{f:?}");
            assert!(mesh.iter().all(|v| vector(v.at).len().is_finite() && vector(v.normal).len() > 0.9), "{f:?}");
            let mut parts = vec![];
            for (act, step) in [(Act::Idle, 0.), (Act::Charge, 3. / 7.), (Act::Open, 3. / 7.)] {
                pose(f, act, step, &mut parts);
                let (at, turn) = hands::grip(f, act, step);
                assert!((parts[anchor].at - turn.2 * centre - at).len() < 0.005, "{f:?} {act:?}");
                parts[anchor].turn.0 = parts[anchor].turn.0 * 1.27;
                assert!((grip_width(f, &parts) - 1.27).abs() < 0.002, "{f:?} {act:?}");
            }
        }
    }

    #[test]
    fn loose_heavy_weapons_share_the_held_surface_with_world_depth() {
        use gem_matter::moves::{Grip, hold};
        for (f, anchor, centre, mesh) in [
            (Figure::WGreatsword, BLADE_PART, BLADE_CENTRE, greatsword()),
            (Figure::WMaul, MAUL_HEAD, MAUL_CENTRE, maul()),
        ] {
            let at = V(2., 4., 0.4);
            let mut parts = Vec::new();
            hold(f, &Grip { at, turn: R::ID }, &mut parts);
            assert!((parts[anchor].at - V(0., 0., centre) - at).len() < 0.005, "{f:?}");
            let mut rendered = Vec::new();
            assert!(draw_loose(&mut rendered, f, &Body::whole(f), &parts, 0.6, 1.));
            assert_eq!(rendered.len(), mesh.len());
            assert!(rendered.iter().all(|v| v.depth == 1.));
        }
    }

    #[test]
    fn close_blades_follow_their_grips_and_end_where_the_authored_weapons_end() {
        for f in [Figure::ArmSword, Figure::ArmKnife, Figure::ArmSpear, Figure::ArmAxe] {
            let (anchor, centre, hidden, geometry) = handheld::model(f).expect("a solid model");
            let body = Body::whole(f);
            let held: Vec<_> = plan(f).slots.iter().filter(|s| s.zone == Zone::Held).collect();
            assert!(held.iter().all(|s| u32::from(s.part) < hidden), "{f:?} weapon beyond masking boundary");
            assert!(plan(f).slots.iter().filter(|s| s.zone == Zone::ArmR).all(|s| u32::from(s.part) >= hidden), "{f:?} arm inside masking boundary");
            let mut parts = vec![];
            let mut drawn = vec![];
            for (act, step) in [(Act::Idle, 0.), (Act::Charge, 2. / 7.), (Act::Open, 3. / 7.), (Act::Stir, 3. / 7.)] {
                pose(f, act, step, &mut parts);
                let (at, turn) = hands::grip(f, act, step);
                assert!((parts[anchor].at - parts[anchor].turn.go(centre) - at).len() < 0.004,
                    "{f:?} {act:?} anchor {anchor} at {:?}", turn.back(parts[anchor].at - at));
                drawn.clear();
                assert_eq!(draw(&mut drawn, f, &body, &parts, 0., 0.), hidden, "{f:?}");
                assert_eq!(drawn.len(), geometry.len());
                let ends = |v: V| if f == Figure::ArmAxe { v.0 } else { v.2 };
                let original = held.iter().map(|s| ends(turn.back(parts[s.part as usize].put(s.at) - at))).fold(0., f32::max);
                let solid = drawn.iter().map(|v| ends(turn.back(vector(v.at) - at))).fold(0., f32::max);
                assert!((original - solid).abs() < 0.055, "{f:?} {act:?} edge: {original} original, {solid} solid");
                assert!(drawn.iter().all(|v| vector(v.at).len().is_finite() && vector(v.normal).len() > 0.9), "{f:?}");
            }
        }
    }

    #[test]
    fn a_torch_grip_does_not_draw_a_sword_and_a_coated_edge_keeps_its_grains() {
        let f = Figure::ArmSword;
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let mut drawn = vec![];
        let empty_grip = gem_core::gear::hand(f, Some(gem_core::Weapon::Found), &Default::default(), 0);
        assert_eq!(draw(&mut drawn, f, &empty_grip, &parts, 0., 0.), 0);
        let mut coated = Body::whole(f);
        let i = plan(f).slots.iter().position(|s| s.zone == Zone::Held && s.stuff == gem_matter::Stuff::Iron).unwrap();
        coated.skin[i].stuff = gem_matter::Stuff::Gem;
        assert_eq!(draw(&mut drawn, f, &coated, &parts, 0., 0.), 0);
        assert!(drawn.is_empty());
    }

    #[test]
    fn small_nicks_keep_the_solid_blade_and_a_snap_reveals_the_stump() {
        let f = Figure::ArmSword;
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let weapon = gem_core::Weapon::Sword;
        let mut g = gem_core::gear::Gear::default();
        g.dull[weapon as usize] = 0.08;
        let mut drawn = vec![];
        let worn = gem_core::gear::hand(f, Some(weapon), &g, 0);
        assert!(worn.share(Zone::Held) < 1.);
        assert_ne!(draw(&mut drawn, f, &worn, &parts, 0., 0.), 0);
        g.blades[weapon as usize].broke = gem_core::snaps::Broke::Snapped;
        let b = gem_core::gear::hand(f, Some(weapon), &g, 0);
        drawn.clear();
        assert_eq!(draw(&mut drawn, f, &b, &parts, 0., 0.), 0);
        assert!(drawn.is_empty());
    }
}
