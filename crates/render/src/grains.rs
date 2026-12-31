//! Everything that is made of grains, as the grains it is made of: one small square each, drawn by `grain.wgsl`.
//!
//! Bodies and props are posed on the card: every figure's slots go up once (`slots`), and a frame sends only where each
//! part is (`bones`) and one header for each thing drawn (`heads`); `grain.wgsl` puts every grain where its part has gone.
//! A touched body has a row of its own in `skins`, sent again only when it changes. Loose grains and flames
//! are worked out here and go up as squares of their own (`live`).

use crate::camera::V3;
use crate::gpu::Gpu;
use wgpu::{BindGroup, Texture};
use bytemuck::{Pod, Zeroable};
use crate::lens;
use crate::state;
use gem_core::ether::{Body, Grain, Mind};
use gem_core::inspect::Lens;
use gem_core::season::{leaf_life, leaf_step};
use gem_core::{Ev, Event, tuning::DT};
use gem_matter::{Act, Figure, GRAIN, Part, R, Slot, Stuff, V, bank, plan, pose, yaw};

/// One grain for `grain.wgsl`.
#[derive(Clone, Copy, Pod, Zeroable, Default)]
#[repr(C)]
pub struct Dot { at: [u16; 4], rgb: [u8; 4], face: [u8; 4] }

/// What a frame may hold of moving ones.
pub(crate) const LIVE: usize = if cfg!(target_arch = "wasm32") { 30_000 } else { 60_000 };
const RIPPLE: f32 = 0.22;
/// Nearer than this a grain in the air is drawn smaller, so that it is no bigger on the screen than it was here.
const NEAR_EYE: f32 = 1.4;

/// Something in one of its moments, somewhere.
#[derive(Clone, Copy)]
pub struct Pose { pub f: Figure, pub act: Act, pub t: f32, pub at: V3, pub face: f32, /// Towards white, and more light of its own than it has.
    pub flash: f32, pub glow: f32, /// Its fire is out.
    pub dead: bool, /// A lifted door is gone above the lintel.
    pub cut: f32, /// How far its leaves are through their year: 0 in the bud, 1 green, then turning, and 2 all down.
    pub leaf: f32, /// How big it is drawn, beside what it was made as.
    pub size: f32 }
pub fn still(f: Figure, at: V3, face: f32) -> Pose { Pose { f, act: Act::Idle, t: 0., at, face, flash: 0., glow: 0., dead: false, cut: 99., leaf: 1., size: 1. } }

/// Rows for figures nobody has touched, coloured for a lens; one does for all of a kind.
const WHOLE: u32 = 1 << 31;
/// Rows for the player's own hands. No lens looks at those.
const HELD: u32 = 1 << 28;

/// One figure's slots on the card: where they start, and how many are drawn from afar, from the middle distance and near.
struct Fig { /// Whose slots these are: the lab's draft has others as soon as it is changed.
    of: usize, room: u32, at: u32, /// Of something grown, how many show while it is whole, and how many of those are its trunk.
    shell: u32, trunk: u32, n: [u32; 3], /// All of them, with what is inside: for one that has been broken open.
    all: u32, /// Where each slot went, by its place in the plan.
    to: Vec<u32> }
/// A thing to draw this frame, if it is in sight.
#[derive(Clone, Copy)]
struct Item { f: Figure, parts: (u32, u32), mid: V, r: f32, skin: u32, flash: f32, glow: f32, cut: f32, flags: u32, /// How many parts have a solid surface in place of their grains.
    covered: u32, /// How hot the iron in the player's hand is, in the bank's steps.
    hot: f32, /// The floor it stands on.
    ground: f32, /// Of a small piece of something grown, how many grains it has, those that show and those of the trunk. Its skin names each: see `PIECE`.
    own: Option<(u32, u32, u32)>, /// It stays where it is, so that snow comes to lie on it.
    stands: bool, /// What is loose says itself how deep it lies on it, 0 to 1.
    snow: f32 }
/// What a room shows standing, posed when it last changed. Its parts are where they stand.
#[derive(Default)]
struct Set { seen: bool, key: u64, items: Vec<Item>, parts: Vec<Part>, /// The parts as they go to the card.
    bones: Vec<[f32; 4]> }
/// A touched body's row: where it is in `skins`, how long it is, the body's `rev` when sent, and when it was last drawn.
struct Row { id: u32, at: u32, len: u32, rev: u32, used: u64, /// What was on it when it was last coloured.
    load: f32, own: (u32, u32, u32) }

/// On where a skin is: it holds only what is left of a small piece, and from bit `PLACE` of the second number up stands which slot each is.
const PIECE: u32 = 1 << 30;
const PLACE: u32 = 13;
pub(crate) const WIDE: u32 = 2048;
/// The bones fit in one card. The first part shares its high byte with the parts drawn as a mesh.
fn part_start(first: u32, covered: u32) -> u32 {
    debug_assert!(first < (1 << 24) && covered < (1 << 8));
    first | (covered << 24)
}

const BONE_ROWS: u32 = 32;
const HEAD_ROWS: u32 = 4;
const SKIN_ROWS: u32 = 256;
/// Of those, what only the player's hands may have: both, a kick, and the weapon just put away. They have no look to fall back on.
const HELD_ROWS: u32 = 32;
// Who has which bits of a figure's flags. Ask team skin11 before you take a new one. 1 dead, 2 holes, 4 in the hand, 8 charred; 4 to 7 how sick,
// in 16 steps (flux3, not in yet); 8 to 15 how wet; 16 to 23 how far it wakes (glow9, not in yet); 24 to 31 a tree's leaf, 0 for nothing
// said (tree13, not in yet).
const DEAD: u32 = 1;
const HOLES: u32 = 2;
const HAND: u32 = 4;
/// From here up, how sick with poison, 0 to 15.
const SICK: u32 = 4;
/// And from here up, how wet it is, 0 to 255.
const WET: u32 = 8;
/// How wide awake what shines in it is, 0 to 15.
const WAKES: u32 = 16;
/// How much less wide than the rest the grains of a trunk are, in thirtieths: four bits, as the last has. The four under `WET` are the poison's.
const SLIM: u32 = 20;
/// And how its leaves are: 0 says nothing of them, and they are green; else a 127th for each step from the bud on, and one.
const LEAF: u32 = 24;
/// How many grains across one is that has come off.
const LEAF_FLIES: f32 = 2.2;
fn leafy(k: f32) -> u32 { let age = leaf_step(k); if age == 127 { 0 } else { (1 + age as u32) << LEAF } }

/// What lives on the card.
struct Card { slots: Texture, rows: u32, bones: Texture, heads: Texture, skins: Texture, group: BindGroup }

use crate::weapon_mesh::{grip, own::Skin};
use crate::hands::Fit;

struct Eyes {
    shows: gem_core::seen::Shows,
    arms: [Body; 2],
    sleeves: [Option<grip::Sleeve>; 2],
    parts: Vec<Part>,
    mesh: Vec<crate::weapon_mesh::Vertex>,
    frame: u64,
}

/// The eye's own space, mirrored before applying the same fit to a grip and the arm holding it.
fn held_frame(fit: Fit, cam: &crate::camera::Camera, left: bool) -> (V, impl Fn(V) -> V + use<>) {
    let [e, r, u, w] = [cam.eye, cam.right, cam.up, cam.fwd].map(|v| V(v[0], v[1], v[2]));
    let side = if left { -1. } else { 1. };
    (e, move |v| { let v = fit.put(v); w * v.0 + r * (v.1 * side) + u * v.2 })
}

#[derive(Default)]
pub struct Grains {
    lens: Lens, bears: Vec<Figure>, pub live: Vec<Dot>,
    /// The player's own arms, and whatever else is drawn face by face.
    pub(crate) flesh: crate::weapon_mesh::flesh::Flesh,
    pub(crate) weapon_mesh: Vec<crate::weapon_mesh::Vertex>,
    /// The weapons that are cut on the card.
    pub(crate) cuts: crate::weapon_mesh::cut::Cuts,
    /// How what is held next is fitted into the view, while a blow asks for another fit than its arm has at rest.
    pub(crate) fit: Option<Fit>,
    /// The blow that what is held next is in the middle of: its edge is drawn as deep as it reaches.
    pub(crate) strike: Option<crate::weapon_mesh::Strike>,
    /// How much longer than its figure what is held next is, and from where on.
    pub(crate) grown: Option<crate::weapon_mesh::Grown>,
    eyes: Option<Eyes>,
    one: Vec<Part>, rest: Rest, pub spare: [Vec<Part>; 2], blows: Vec<(V, f32)>,
    figs: Vec<Option<Fig>>, slots: Vec<[u32; 4]>, sent: usize,
    rooms: Vec<Set>, items: Vec<Item>, parts: Vec<Part>, bones: Vec<[f32; 4]>, heads: Vec<[u32; 4]>,
    rows: Vec<Row>, /// What `state::texel` says of every place.
    skins: Vec<[u32; 2]>, wanted: Vec<(Item, f32)>, dirty: Vec<u32>, card: Option<Card>, frame: u64, had_bones: Vec<u8>, had_heads: Vec<u8>,
    /// How much of a roof the next thing has on it, if it is one that stands; no lens but one asks.
    pub load: Option<f32>,
    /// How wet the next body is, 0 to 1.
    pub wet: f32,
    /// The same for poison: in the next body.
    pub sick: f32,
    /// And how hot its iron is, if it is something held: 0 to 1, as for `held`.
    pub hot: f32,
    /// How many grains all trees and bushes in sight may come to, those hard by aside; 0 is as many as at the best step.
    pub wood: u32,
    /// How many grains the bodies and props come to.
    pub posed: u32,
}

/// How wide a mote that shows a way is for each tile that it is off, and how much of its colour it gives off, to be seen in the dark.
const MOTE: f32 = 0.011;
const MOTE_GLOWS: u8 = 110;
fn is_stem(s: &Slot) -> bool { s.part == 0 && !s.thin && !s.core }
/// Of loose grains, 0 is kept however far it is, 1 up to the middle distance, 2 and 3 only near. For bodies see `gem_matter::thin`.
fn rank(i: usize) -> u32 { (i as u32).wrapping_mul(0x9e37_79b1) >> 30 }
fn is_petal(s: &Slot) -> bool { s.thin && s.stuff == Stuff::Petal }
fn gloss(s: Stuff) -> u8 { s.row().gloss }
/// Over the four bits of gloss: whether its light answers whoever is near, and how much bigger than the rest it is, in quarters.
/// The top bit of a slot's second number, over the number of its part: a leaf or a twig, seen from both sides.
const THIN: u32 = 1 << 31;
/// Its last three bits: how much wider it is, in quarters; the last of them all is a needle, or, without the gloss of a leaf, a petal.
fn shape(s: &Slot) -> u32 { ((s.stuff.row().stirs > 0.) as u32) << 4 | if s.thin && s.big < 1. && s.stuff == Stuff::Leaf || is_petal(s) { 7 } else { (((s.big - 1.) * 4.).round() as u32).min(6) } << 5 }
/// The half of a doorway's stones that stands inside the passage, a tile from its middle, lies in the plane of the walls
/// there or a hair behind it, and would show through them in broken lines. The half towards the room stays.
fn buried(f: Figure, s: &Slot) -> bool { f == Figure::Frame && (0.96..1.09).contains(&s.at.0.abs()) && s.at.1 < 0.02 }
/// For `dot`, as what burns: a grain of a flame, which `grain.wgsl` draws as large as it is.
pub(crate) const OF_FLAME: u8 = 15;
pub(crate) fn dot(at: V, side: f32, rank: u32, rgb: [u8; 3], glow: u8, n: V, burn: u8, gloss: u8) -> Dot {
    let q = |v: f32| (v * 512.) as u16;
    let b = |v: f32| (v * 127. + 127.) as u8;
    Dot { at: [q(at.0), q(at.1), q(at.2 + 8.), (side * 4096.) as u16 & 16383 | (rank << 14) as u16], rgb: [rgb[0], rgb[1], rgb[2], glow], face: [b(n.0), b(n.1), b(n.2), burn << 4 | gloss] }
}
/// A place in a figure, in 4096ths of a unit from 8 below.
fn q(v: f32) -> u32 { ((v + 8.) * 4096.).clamp(0., 65535.) as u32 }
fn byte(v: f32) -> u32 { (v.clamp(-1., 1.) * 127. + 127.) as u32 }
/// A stump that fire has left.
const CHAR: u32 = 8;
/// What is as big as a tree is seen from this far, and from here on by a sixteenth of its grains.
const BIG_FAR: f32 = 90.;
const BIG_FEW: f32 = if cfg!(target_arch = "wasm32") { 17. } else { 26. };
/// What is grown is drawn with so many of its grains that a leaf is about as big on the screen however far off it is: all that show up
/// to here, and then fewer by the square of the distance, each that much wider.
const LEAFY: f32 = if cfg!(target_arch = "wasm32") { 5.5 } else { 9. };
/// What all of it may come to unless `Grains::wood` says otherwise, and the smallest share of one that still has its shape.
const WOOD: u32 = crate::quality::STEPS[0].wood;
const LEAST: f32 = 0.02;
fn share(far: f32) -> f32 { (LEAFY / far.max(LEAFY)).powi(2).max(LEAST) }
/// How much a tree gives way where there are too many: nothing hard by, and all it is asked to from `LEAFY` on.
fn gives(far: f32) -> f32 { let k = ((far / LEAFY - 0.45) / 0.55).clamp(0., 1.); k * k * (3. - 2. * k) }
/// How much wider each is when only this share of them is drawn; a little more than it takes, for they do not lie quite evenly.
/// No leaf gets wider than the shader's `LEAF_WIDE` for it: past that a crown has more sky in it.
fn wider(share: f32) -> f32 { (1. + 0.24 * (1. - share).min(0.5)) / share.sqrt() }
/// The trunk keeps so many times the share its leaves do, and each that much less wide, or from afar it is a few big blocks.
const STEM: f32 = 4.;
fn stem(share: f32) -> f32 { (share * STEM).min(1.) }
/// How many are drawn of `all`, of which so many are the trunk.
fn drawn((all, trunk): (u32, u32), share: f32) -> f32 { (all - trunk) as f32 * share + trunk as f32 * stem(share) }
/// How much of a tree is left to see behind those nearer: `all` is which way each lies from the eye, how wide it looks and how far it
/// is. It goes up and down with every step one takes and never by a jump.
fn seen_past(all: &[(f32, f32, f32)]) -> Vec<f32> {
    use std::f32::consts::{PI, TAU};
    all.iter().map(|a| {
        let hid: f32 = all.iter().map(|b| {
            let off = ((a.0 - b.0 + PI).rem_euclid(TAU) - PI).abs();
            (1. - off / (a.1 + b.1)).max(0.) * ((a.2 - b.2) / 4.).clamp(0., 1.)
        }).sum();
        1. / (1. + 1.5 * hid)
    }).collect()
}
/// One tree in sight: its share by its distance, how much it gives way, how much of it shows behind others, and its grains.
#[derive(Clone, Copy)]
struct Seen { share: f32, gives: f32, left: f32, of: (u32, u32) }
/// Whatever stands before it, a tree keeps this much of its share: with less of it its trunk is a few big squares.
const KEEPS: f32 = 0.11;
impl Seen { fn part(&self, k: f32) -> f32 { self.share * (1. - self.gives * (1. - (k * self.left).max(KEEPS))) } }
/// How much of their share they may have, so that all in sight stay under `most`, as far as those hard by leave room for it.
fn spare(all: &[Seen], most: f32) -> f32 {
    let sum = |k: f32| all.iter().map(|a| drawn(a.of, a.part(k))).sum::<f32>();
    if sum(1.) <= most { return 1.; }
    let (mut lo, mut hi) = (KEEPS, 1.);
    for _ in 0..10 { let k = (lo + hi) * 0.5; if sum(k) <= most { lo = k } else { hi = k } }
    lo
}
/// How many of a thing's grains are drawn at this distance: 0 a quarter, 1 half, 3 all. The web, and WebGL2 most of all,
/// has less to spend.
fn keep(far: f32) -> u32 { let (half, quarter) = if cfg!(target_arch = "wasm32") { (3., 6.) } else { (4.5, 9.) }; if far > quarter { 0 } else if far > half { 1 } else { 3 } }
/// Figures at rest, each posed the first time it is asked for: a gem that turns in the air is the same gem every frame. With each
/// goes whose parts they are, as in `Fig`: the lab's draft has others as soon as it is changed.
#[derive(Default)]
struct Rest(Vec<(usize, Vec<Part>)>);
impl Rest {
    fn of(&mut self, f: Figure) -> &[Part] {
        let (k, of) = (f as usize, std::ptr::from_ref(plan(f)) as usize);
        if self.0.len() <= k { self.0.resize_with(Figure::ALL.len().max(k + 1), Default::default); }
        let had = &mut self.0[k];
        if had.0 != of { had.0 = of; pose(f, Act::Idle, 0., &mut had.1); }
        &had.1
    }
}
/// Puts a figure together somewhere, after what `out` has.
fn stand(p: &Pose, rest: &mut Rest, one: &mut Vec<Part>, out: &mut Vec<Part>) {
    let parts = if p.act == Act::Idle && p.t == 0. { rest.of(p.f) } else { pose(p.f, p.act, p.t, one); &one[..] };
    let turn = yaw(p.face);
    let turn = R(turn.0 * p.size, turn.1 * p.size, turn.2 * p.size);
    out.extend(parts.iter().map(|q| Part { at: turn.go(q.at) + V(p.at[0], p.at[1], p.at[2]), turn: turn.then(q.turn) }));
}
/// How a thing gives with the wind, which is far less than 1, and in the whole part how deep snow lies on what only stands there, in hundredths.
fn sways_and_bears(it: &Item, snow: &impl Fn(f32, f32) -> f32) -> f32 {
    gem_matter::green::sways(it.f) + ((if it.stands { snow(it.mid.0, it.mid.1) } else { it.snow }) * 100.).round()
}
fn item(p: &Pose, parts: (u32, u32)) -> Item {
    Item { f: p.f, parts, mid: V(p.at[0], p.at[1], p.at[2] + 0.5), r: plan(p.f).size.1.max(0.8), covered: 0, skin: u32::MAX, hot: 0., ground: p.at[2], own: None, stands: false, snow: 0., flash: p.flash, glow: p.glow, cut: p.cut, flags: (if !p.dead { 0 } else if p.f == Figure::Stump { CHAR } else { DEAD }) | leafy(p.leaf) }
}

impl Grains {
    /// Another floor: nothing that stood is standing.
    pub fn forget(&mut self) { self.rooms.clear(); self.blows.clear(); self.rows.clear(); }
    pub fn begin(&mut self, dt: f32, lens: Lens) {
        if self.lens != lens { self.lens = lens; self.rows.clear(); }
        self.live.clear();
        self.weapon_mesh.clear();
        self.flesh.clear();
        self.cuts.clear();
        self.items.clear();
        self.parts.clear();
        self.frame += 1;
        for b in &mut self.blows { b.1 += dt; }
        self.blows.retain(|b| b.1 < RIPPLE);
    }
    /// Every corner of what is held, of the arms and of what is cut on the card as well.
    #[cfg(test)]
    pub(crate) fn held_corners(&self, cam: &crate::camera::Camera) -> Vec<crate::weapon_mesh::Vertex> { [self.flesh.faces(), self.weapon_mesh.clone(), self.cuts.corners(cam)].concat() }
    pub fn looks_at_load(&self) -> bool { self.lens == Lens::Load }
    /// Of what kind the things are that are asked what they bear: for the load lens. What hangs is not, and neither is anything that has no body.
    pub fn bear(&mut self, all: impl Iterator<Item = Figure>) {
        self.bears.clear();
        for f in all { if !self.bears.contains(&f) && !gem_core::shards::hangs(f) { self.bears.push(f); } }
    }
    pub(crate) fn solid_surfaces(&self) -> bool { self.lens == Lens::Off }
    pub fn blow(&mut self, e: &Event, ground: f32) {
        // Where the grains came off says better where it was struck than where whoever was struck stands.
        if e.kind == Ev::Shed && let Some(b) = self.blows.iter_mut().find(|b| b.1 == 0. && (b.0.0 - e.x).hypot(b.0.1 - e.y) < 1.2) { b.0 = V(e.x, e.y, ground + e.h); return; }
        // One that takes nothing off anybody, as a kick, has no light of its own.
        if (e.kind == Ev::Shed || e.kind == Ev::Hit && e.n > 0.) && self.blows.len() < 8 { self.blows.push((V(e.x, e.y, ground + if e.h > 0. { e.h } else { 1. }), 0.)); }
    }

    /// A creature, `id` its own: `put` places its parts in the world, but for the height of the ground.
    pub fn body(&mut self, id: u32, f: Figure, body: &Body, ground: f32, flash: f32, glow: f32, put: impl FnOnce(&mut Vec<Part>, &mut [Vec<Part>; 2])) {
        let mut one = std::mem::take(&mut self.one);
        put(&mut one, &mut self.spare);
        let from = self.parts.len() as u32;
        self.parts.extend(one.iter().map(|p| Part { at: p.at + V(0., 0., ground), turn: p.turn }));
        self.one = one;
        let mid = self.parts.get(from as usize).map_or(V::default(), |p| p.at + V(0., 0., if gem_matter::green::sways(f) > 0. { 0.5 } else { 0. }));
        let holes = !body.skin.is_empty() && (body.left as usize) < body.skin.len();
        let (mut skin, mut own) = (u32::MAX, None);
        if holes && gem_matter::tree::is(f) && self.lens == Lens::Off && body.left as usize * 2 < body.skin.len() {
            // With no room for it, it is better not seen than seen as a whole tree.
            let Some((at, n)) = self.piece(id, f, body) else { self.parts.truncate(from as usize); (self.wet, self.sick, self.hot) = (0., 0., 0.); return; };
            (skin, own) = (at | PIECE, Some(n));
        } else if !body.skin.is_empty() { skin = self.skin(id, f, body); }
        self.items.push(Item { f, parts: (from, self.parts.len() as u32), mid, r: plan(f).size.1.max(1.), covered: 0, skin, hot: std::mem::take(&mut self.hot) * bank::ALIGHT as f32, ground, own, stands: self.load.is_some(), snow: 0., flash, glow, cut: 99., flags: if holes { HOLES } else { 0 } | ((std::mem::take(&mut self.wet).clamp(0., 1.) * 255.) as u32) << WET | ((std::mem::take(&mut self.sick).clamp(0., 1.) * 15.).ceil() as u32) << SICK });
    }
    pub(crate) fn loose_weapon(&mut self, f: Figure, body: &Body, parts: &[Part], ground: f32, depth: f32) -> bool {
        self.lens == Lens::Off && crate::weapon_mesh::draw_loose(&mut self.weapon_mesh, f, body, parts, ground, depth)
    }

    pub(crate) fn torch_surface(&mut self, body: &Body) {
        let Some(item) = self.items.last_mut().filter(|item| item.f == Figure::Torch) else { return };
        if self.lens == Lens::Off {
            let from = item.parts.0 as usize;
            item.covered = crate::weapon_mesh::draw_world_torch(&mut self.weapon_mesh, body, &self.parts[from..]);
        }
    }

    pub(crate) fn loose_shaft(&mut self, f: Figure, body: &Body, parts: &[Part], ground: f32) -> bool {
        self.lens == Lens::Off && crate::weapon_mesh::draw_world_shaft(&mut self.weapon_mesh, f, body, parts, ground)
    }

    pub(crate) fn world_fitting(&mut self, (figure, open): (Figure, bool), at: V, turn: gem_matter::R) {
        let act = if open { Act::Open } else { Act::Idle };
        self.body(0, figure, &Body::default(), 0., 0., 0., |parts, _| {
            crate::hands::mounted(figure, act, at, turn, parts);
        });
    }

    pub(crate) fn world_shaft(&mut self, figure: Figure, pose: Part) {
        let body = Body::default();
        let mut parts = std::mem::take(&mut self.one);
        crate::hands::shaft(figure, pose.at, pose.turn, &mut parts);
        if !self.loose_shaft(figure, &body, &parts, 0.) {
            self.body(0, figure, &body, 0., 0., 0., |out, _| out.extend_from_slice(&parts));
        }
        self.one = parts;
    }

    pub(crate) fn leaving_hand(&mut self, figure: Figure, pose: Part) {
        let body = Body::default();
        self.body(0, figure, &body, 0., 0., 0., |parts, _|
            crate::hands::shaft(figure, pose.at, pose.turn, parts));
        if let Some(item) = self.items.last_mut() {
            let from = item.parts.0 as usize;
            let hidden = if self.lens == Lens::Off {
                crate::weapon_mesh::draw_near(&mut self.weapon_mesh, Some(&mut self.cuts), figure, &body, &self.parts[from..], 0., 0.)
            } else { 0 };
            item.flags |= HAND;
            item.covered = hidden;
        }
    }

    /// The last of them is not seen above this height.
    pub fn trim(&mut self, h: f32) { if let Some(i) = self.items.last_mut() { i.cut = h; } }
    /// The last body's lamp has no flame, even if its housing still stands.
    pub(crate) fn snuff(&mut self) { if let Some(i) = self.items.last_mut() { i.flags |= DEAD; } }
    /// So deep lies snow on the last of them.
    pub fn bears(&mut self, k: f32) { if let Some(i) = self.items.last_mut() { i.snow = k; } }
    /// How wide awake what lives in the last of them is, 0 to 1.
    pub fn wakes(&mut self, k: f32) { if let Some(i) = self.items.last_mut() { i.flags |= ((k.clamp(0., 1.) * 15.).round() as u32) << WAKES; } }
    /// How far the leaves of the last of them are through their year: see `Pose::leaf`.
    pub fn leafs(&mut self, k: f32) { if let Some(i) = self.items.last_mut() { i.flags = i.flags & !(255 << LEAF) | leafy(k); } }
    /// The last of them reaches so far round its own middle, which is not where its first part is.
    pub fn spans(&mut self, mid: V, r: f32) { if let Some(i) = self.items.last_mut() { (i.mid, i.r) = (mid, r); } }
    /// Anything else that moves.
    pub fn put(&mut self, p: Pose) {
        let from = self.parts.len() as u32;
        stand(&p, &mut self.rest, &mut self.one, &mut self.parts);
        self.items.push(item(&p, (from, self.parts.len() as u32)));
    }

    /// What the player holds: `f` posed in the eye's own space, moved by `shift`, carried along with the eye and drawn
    /// in front of everything, its iron as hot as `hot` says, 0 to 1. `body`: what is left of it. Says where on the screen its fire is, -1 to 1 to the right and up, if it has one.
    pub fn held<'a>(&mut self, f: Figure, body: impl Into<Skin<'a>>, act: Act, t: f32, shift: V, cam: &crate::camera::Camera, glow: f32, hot: f32) -> Option<(f32, f32)> {
        self.held_on(f, body, act, t, shift, cam, glow, hot, false)
    }

    pub fn held_on<'a>(&mut self, f: Figure, body: impl Into<Skin<'a>>, act: Act, t: f32, shift: V, cam: &crate::camera::Camera, glow: f32, hot: f32, left: bool) -> Option<(f32, f32)> {
        let mut one = std::mem::take(&mut self.one);
        pose(f, act, t, &mut one);
        let fire = self.held_as_on(f, f, body, &one, shift, cam, glow, hot, left);
        self.one = one;
        fire
    }
    pub(crate) fn wear_arms(&mut self, w: &gem_core::World) {
        self.dress_arms(w);
        // They dry without being made again.
        let wet = gem_core::soaked::on_arms(w.wet_on(w.seated()));
        if let Some(eyes) = &mut self.eyes { for sleeve in eyes.sleeves.iter_mut().flatten() { sleeve.soaks(wet); } }
    }

    fn dress_arms(&mut self, w: &gem_core::World) {
        let who = w.delver;
        let shows = gem_core::seen::Shows::of(who, &w.player);
        if let Some(eyes) = &mut self.eyes && eyes.shows == shows {
            eyes.frame = self.frame;
            return;
        }
        // A nick in the blade or a dent in a plate leaves the arms as they were.
        if let Some(eyes) = &mut self.eyes && eyes.shows.limb() == shows.limb() {
            let mut other = false;
            if eyes.shows.worn() != shows.worn() {
                for (side, sleeve) in eyes.sleeves.iter_mut().enumerate() { if let Some(sleeve) = sleeve { other |= sleeve.wear(&w.player.gear, side); } }
            }
            if !other || shows.whole() {
                (eyes.shows, eyes.frame) = (shows, self.frame);
                return;
            }
        }
        let revs = self.eyes.as_ref().map_or([0; 2], |e| e.arms.each_ref().map(|b| b.rev));
        let arms = [gem_matter::Zone::ArmL, gem_matter::Zone::ArmR].map(|z| {
            gem_core::seen::limb_of(who, &w.player, revs[usize::from(z == gem_matter::Zone::ArmR)], z)
        });
        let sleeves = std::array::from_fn(|side| grip::Sleeve::of(&arms[side], side).map(|mut sleeve| { sleeve.batter(&w.player, side); sleeve.wear(&w.player.gear, side); sleeve }));
        self.eyes = Some(Eyes { shows, arms, sleeves, parts: Vec::new(), mesh: Vec::new(), frame: self.frame });
    }

    /// One of the player's own arms in the world, where its hand takes hold of something: the same as before the eye, and so many times its
    /// size. `joints`: its shoulder and its elbow. False if it is not drawn that way.
    pub(crate) fn reach(&mut self, at: grip::HoldAt, joints: [V; 2], size: f32, cam: &crate::camera::Camera) -> bool {
        if self.lens != Lens::Off { return false; }
        let Some(eyes) = self.eyes.as_mut().filter(|e| e.frame == self.frame) else { return false };
        let Some(sleeve) = &eyes.sleeves[at.side] else { return false };
        sleeve.reach(&mut self.flesh, &mut eyes.mesh, at, joints, size, V(cam.eye[0], cam.eye[1], cam.eye[2]))
    }

    /// Whether an own arm can be drawn where it was worked out to be. Where nobody has dressed the arms none are drawn, and that is no hindrance.
    pub(crate) fn sleeved(&self, side: usize) -> bool {
        self.lens == Lens::Off && self.eyes.as_ref().is_none_or(|e| e.frame != self.frame || e.sleeves[side].is_some())
    }
    /// One of the player's own arms before the eye with its joints where they were worked out to be, in the space `fit` is of.
    pub(crate) fn holds(&mut self, at: grip::HoldAt, joints: [V; 2], width: f32, cam: &crate::camera::Camera, left: bool) {
        let (Some(fit), Some(eyes)) = (self.fit, self.eyes.as_mut().filter(|e| e.frame == self.frame)) else { return };
        let Some(sleeve) = &eyes.sleeves[at.side] else { return };
        let (eye, go) = held_frame(fit, cam, left);
        sleeve.before_eye(&mut self.flesh, &mut eyes.mesh, at, joints, width, &go, eye);
    }
    /// Where the hand of a posed arm is and how it is turned, and its shoulder and elbow.
    pub(crate) fn posed_arm(&mut self, f: Figure, one: &[Part], side: usize) -> Option<(V, gem_matter::R, [V; 2])> {
        let eyes = self.eyes.as_mut().filter(|e| e.frame == self.frame)?;
        let (palm, cuff) = gem_matter::hands::limb_anchors(f)[side]?;
        let (palm, cuff, hold) = (*one.get(palm)?, *one.get(cuff)?, grip::hold(f)?.for_side(side));
        gem_matter::moves::arm_in_view(side, palm, hold.wrist(side, grip::away(f, side, palm)), cuff, &mut eyes.parts);
        let [shoulder, elbow, _] = eyes.sleeves[side].as_ref()?.places(&eyes.parts);
        Some((grip::root(hold, side, palm), palm.turn, [shoulder, elbow]))
    }

    pub fn held_as_on<'a>(&mut self, arm: Figure, f: Figure, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, glow: f32, hot: f32, left: bool) -> Option<(f32, f32)> {
        self.held_gripping_on(arm, f, body, one, shift, cam, glow, hot, left, 0.)
    }

    pub(crate) fn held_gripping_on<'a>(&mut self, arm: Figure, f: Figure, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, glow: f32, hot: f32, left: bool, open: f32) -> Option<(f32, f32)> {
        self.held_with_open_grips(arm, f, body, one, shift, cam, glow, hot, left, [open, 0.])
    }

    pub(crate) fn held_with_open_grips<'a>(&mut self, arm: Figure, f: Figure, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, glow: f32, hot: f32, left: bool, open: [f32; 2]) -> Option<(f32, f32)> {
        if arm == f { self.held_grip_limbs_open(f, one, shift, cam, left, open); }
        self.held_mesh(arm, f, body, one, shift, cam, glow, hot, left, 0)
    }

    pub(crate) fn held_fist<'a>(&mut self, f: Figure, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, open: f32) {
        self.held_hand_meshes(f, one, shift, cam, false, [open; 2], (0., 0.), Some(grip::Hold::Fist), None);
        let body = body.into();
        if body.left != 0 { self.held_mesh(f, f, body, one, shift, cam, 0., 0., false, 0); }
    }

    pub(crate) fn held_torch_arm<'a>(&mut self, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, left: bool) {
        let f = Figure::ArmSword;
        self.held_hand_meshes(f, one, shift, cam, left, [0.; 2], (0., 0.), Some(grip::Hold::Torch), None);
        self.held_mesh(f, f, body, one, shift, cam, 0., 0., left, 0);
    }

    pub(crate) fn held_bow_nocking_on<'a>(&mut self, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, left: bool,
        (open, shaft): (f32, Option<V>), (glow, hot): (f32, f32))
    {
        let f = Figure::ArmBow;
        self.held_hand_meshes(f, one, shift, cam, left, [0., open], (0., 0.), None, shaft);
        self.held_mesh(f, f, body, one, shift, cam, glow, hot, left, 0);
    }

    pub(crate) fn held_crossbow_on<'a>(&mut self, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, left: bool,
        open: f32, (act, phase): (Act, f32), (glow, hot): (f32, f32))
    {
        let f = Figure::ArmCrossbow;
        let fingers = gem_matter::hands::crossbow_fingers(act, phase);
        self.held_hand_meshes(f, one, shift, cam, left, [open, 0.], fingers, None, None);
        self.held_mesh(f, f, body, one, shift, cam, glow, hot, left, 0);
    }

    pub(crate) fn held_grip_limbs_open(&mut self, f: Figure, one: &[Part], shift: V, cam: &crate::camera::Camera, left: bool, open: [f32; 2]) {
        self.held_hand_meshes(f, one, shift, cam, left, open, (0., 0.), None, None);
    }

    fn held_hand_meshes(&mut self, f: Figure, one: &[Part], shift: V, cam: &crate::camera::Camera, left: bool, open: [f32; 2], fingers: (f32, f32), fitted: Option<grip::Hold>, bow_contact: Option<V>) {
        if let Some(mut eyes) = self.eyes.take() {
            if eyes.frame == self.frame {
                let grip = if self.lens == Lens::Off { fitted.or_else(|| grip::hold(f)) } else { None };
                let width = crate::weapon_mesh::grip_width(f, one);
                // The hand under a gun leaves it to load it.
                let fingers = if fingers == (0., 0.) && fitted.is_none() { grip::loading(f, one) } else { fingers };
                let string = bow_contact.or_else(|| (f == Figure::ArmBow).then(|| crate::weapon_mesh::bow_nock(one)).flatten());
                let (eye, go) = held_frame(self.fitted(f, cam), cam, left);
                for (side, points) in gem_matter::hands::limb_anchors(f).into_iter().enumerate() {
                    let Some((palm, cuff)) = points else { continue };
                    let (Some(palm), Some(cuff)) = (one.get(palm), one.get(cuff)) else { continue };
                    let wrist = fitted.or_else(|| grip::hold(f)).map_or(gem_matter::moves::Wrist::Set, |hold| hold.for_side(side).wrist(side, grip::away(f, side, *palm)));
                    gem_matter::moves::arm_in_view(side, *palm, wrist, *cuff, &mut eyes.parts);
                    let mesh = grip.zip(eyes.sleeves[side].as_ref()).is_some_and(|(hold, sleeve)| {
                        sleeve.draw(&mut self.flesh, &mut eyes.mesh, hold.for_side(side), side,
                            *palm, *cuff, &eyes.parts, &go, eye, shift, string, (open[side], width, if side == 0 { fingers } else { (0., 0.) }))
                    });
                    if !mesh {
                        if let Some(sleeve) = &eyes.sleeves[side] { sleeve.gather(&mut eyes.parts); }
                        self.held_limb(f, Figure::OwnLimbs, &eyes.arms[side], &eyes.parts, shift, cam, left, side as u32);
                    }
                }
            }
            self.eyes = Some(eyes);
        }
    }

    pub(crate) fn held_limb<'a>(&mut self, arm: Figure, f: Figure, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, left: bool, limb: u32) {
        self.held_mesh(arm, f, body, one, shift, cam, 0., 0., left, ((1 + limb) << 23) | (gem_matter::moves::own_class() as u32) << 10);
    }

    pub(crate) fn held_mesh<'a>(&mut self, arm: Figure, f: Figure, body: impl Into<Skin<'a>>, one: &[Part], shift: V, cam: &crate::camera::Camera, glow: f32, hot: f32, left: bool, skin_key: u32) -> Option<(f32, f32)> {
        let (body, fit) = (body.into(), self.fitted(arm, cam));
        let side = if left { -1. } else { 1. };
        let (e, go) = held_frame(fit, cam, left);
        let from = self.parts.len() as u32;
        self.parts.extend(one.iter().map(|p| Part { at: e + go(p.at + shift), turn: gem_matter::R(go(p.turn.0), go(p.turn.1), go(p.turn.2)) }));
        let fire = plan(f).flame.and_then(|(k, v)| one.get(k as usize).map(|p| p.put(v) + shift)).filter(|v| v.0 > 0.05).map(|v| { let at = fit.seen(v); (at.0 * side, at.1) });
        let (solid, cut) = (self.weapon_mesh.len(), self.cuts.len());
        let hidden = if self.lens == Lens::Off {
            crate::weapon_mesh::draw_near(&mut self.weapon_mesh, Some(&mut self.cuts), f, body, &self.parts[from as usize..], glow, hot)
        } else { 0 };
        if let Some(grown) = self.grown.filter(|_| arm == f) {
            let grown = grown.placed(|v| e + go(v + shift), &go);
            grown.grow(&mut self.parts[from as usize..], &mut self.weapon_mesh, solid, e);
            self.cuts.grow(cut, grown);
        }
        // The weapon alone: hands and sleeves have been drawn before it, and what is fitted to it is no edge.
        if let Some(strike) = self.strike.filter(|_| arm == f) {
            let strike = strike.placed(|v| e + go(v + shift), &go);
            strike.sink(&mut self.weapon_mesh[solid..], cam);
            self.cuts.sink(cut, strike, cam);
        }
        let snuffed = f == Figure::Torch && glow == 0.;
        let flags = HAND | if snuffed { DEAD } else { 0 };
        let skin = self.skin(HELD | (left as u32) << 26 | skin_key | f as u32, f, &body);
        self.items.push(Item { f, parts: (from, self.parts.len() as u32), mid: e, r: 9., covered: hidden, skin, hot: hot * bank::ALIGHT as f32, ground: 0., own: None, stands: false, snow: 0., flash: 0., glow, cut: 99., flags });
        fire
    }

    fn fitted(&self, arm: Figure, cam: &crate::camera::Camera) -> Fit { self.fit.unwrap_or_else(|| Fit::of(arm, cam.tan)) }

    pub(crate) fn held_part(arm: Figure, part: Part, shift: V, cam: &crate::camera::Camera, left: bool) -> Part {
        Self::fitted_part(Fit::of(arm, cam.tan), part, shift, cam, left)
    }

    pub(crate) fn fitted_part(fit: Fit, part: Part, shift: V, cam: &crate::camera::Camera, left: bool) -> Part {
        let (eye, go) = held_frame(fit, cam, left);
        Part { at: eye + go(part.at + shift), turn: gem_matter::R(go(part.turn.0), go(part.turn.1), go(part.turn.2)) }
    }

    /// Where a place in one of the parts of what was `held` last is, in the world.
    pub fn in_hand(&self, part: u16, at: V) -> V { self.items.last().and_then(|i| self.parts.get(i.parts.0 as usize + part as usize)).map_or(V::default(), |p| p.put(at)) }

    /// Puts a figure's slots on the card the first time it is seen: those that show from afar first.
    fn fig(&mut self, f: Figure) -> &Fig {
        let k = f as usize;
        if self.figs.len() <= k { self.figs.resize_with(Figure::ALL.len().max(k + 1), || None); }
        let of = std::ptr::from_ref(plan(f)) as usize;
        if self.figs[k].as_ref().is_none_or(|g| g.of != of) {
            let (slots, thin) = (&plan(f).slots, &plan(f).thin);
            // What is inside comes last, and past the last of them is what is never drawn.
            let (mut order, never): (Vec<u32>, Vec<u32>) = thin.order.iter().map(|i| *i as u32).partition(|i| !buried(f, &slots[*i as usize]));
            // What is grown is drawn by any number of them, of its trunk by more.
            if gem_matter::tree::is(f) { order.sort_by_key(|&i| (slots[i as usize].core, (i.wrapping_mul(0x9e37_79b1) as f32 / if is_stem(&slots[i as usize]) { STEM } else { 1. }) as u32, i)); }
            let all = order.len() as u32;
            let face = order.iter().filter(|i| !slots[**i as usize].core).count() as u32;
            let few = thin.order[..thin.few].iter().filter(|i| !buried(f, &slots[**i as usize])).count() as u32;
            order.extend(never);
            // In its old place if it goes in there, else after the rest.
            let old = self.figs[k].as_ref().filter(|g| g.room as usize >= slots.len()).map(|g| (g.at, g.room));
            let (at, room) = old.unwrap_or((self.slots.len() as u32, slots.len() as u32));
            if old.is_some() { self.sent = self.sent.min(at as usize); } else { self.slots.resize((at + room) as usize, [0; 4]); }
            let mut to = vec![0; slots.len()];
            // Leaves and petals give off no light. That byte says when they are out.
            let petals = gem_matter::tree::petals(f);
            for (j, &i) in order.iter().enumerate() {
                let s = &slots[i as usize];
                to[i as usize] = j as u32;
                let n = s.normal;
                let top = if s.thin && s.stuff == Stuff::Leaf { leaf_life(s) }
                    else if petals.contains(&(i as usize)) { gem_core::petals::lets_go(i as usize - petals.start, petals.len()) }
                    else { s.glow };
                self.slots[at as usize + j] = [q(s.at.0) | q(s.at.1) << 16, q(s.at.2) | (s.part as u32) << 16 | if s.thin { THIN } else { 0 }, byte(n.0) | byte(n.1) << 8 | byte(n.2) << 16 | (gloss(s.stuff) as u32 | shape(s)) << 24, s.rgb[0] as u32 | (s.rgb[1] as u32) << 8 | (s.rgb[2] as u32) << 16 | (top as u32) << 24];
            }
            let shell = slots.iter().filter(|s| !s.core).count() as u32;
            let trunk = slots.iter().filter(|s| is_stem(s)).count() as u32;
            let n = [few, few.max(face / 2), face];
            self.figs[k] = Some(Fig { of, room, at, shell, trunk, n, all, to });
        }
        self.figs[k].as_ref().expect("made above")
    }

    /// Which of `rows` is kept for `id`: the one it has, or a new one. None when the card is full.
    fn row(&mut self, id: u32, len: u32) -> Option<usize> {
        let i = match self.rows.iter().position(|r| r.id == id && r.len == len) {
            Some(i) => i,
            None => {
                // The first stretch of whole rows no one drew this frame or the last.
                let need = len.div_ceil(WIDE) * WIDE;
                let frame = self.frame;
                self.rows.retain(|r| r.used + 1 >= frame);
                self.rows.sort_by_key(|r| r.at);
                let mut at = 0;
                for r in &self.rows { if r.at >= at + need { break; } at = at.max(r.at + r.len.div_ceil(WIDE) * WIDE); }
                let own = if id & (HELD | WHOLE) == HELD { 0 } else { HELD_ROWS };
                if at + need > (SKIN_ROWS - own) * WIDE { return None; }
                self.rows.push(Row { id, at, len, rev: 0, used: 0, load: 0., own: (0, 0, 0) });
                self.rows.len() - 1
            }
        };
        self.rows[i].used = self.frame;
        if self.skins.len() < (SKIN_ROWS * WIDE) as usize { self.skins.resize((SKIN_ROWS * WIDE) as usize, [0; 2]); }
        Some(i)
    }
    /// The colours of a figure nobody has touched, for the lens that is up.
    fn whole(&mut self, f: Figure) -> u32 {
        // Whoever asks what is asked of the matter there gets the same answer about it as about a wall: see `loads`.
        if self.lens == Lens::Load && !self.bears.contains(&f) { return u32::MAX; }
        let p = plan(f);
        let Some(i) = self.row(WHOLE | f as u32, p.slots.len() as u32) else { return u32::MAX };
        let at = self.rows[i].at;
        if self.rows[i].rev == 0 {
            self.rows[i].rev = 1;
            self.paint(f, &Body::whole(f), at, Some(0.));
        }
        at
    }
    /// Every grain of a figure as the lens has it. All of them each time: what one is coloured by may be its neighbours.
    fn paint(&mut self, f: Figure, body: &Body, at: u32, load: Option<f32>) {
        self.fig(f);
        let skin = &body.skin[..];
        let (p, to) = (plan(f), &self.figs[f as usize].as_ref().expect("made above").to);
        let all = if self.lens == Lens::Load { Some(load.map_or_else(|| vec![lens::UNTOLD; p.slots.len()], |k| gem_core::shards::strains(f, body, k).into_iter().map(lens::ramp).collect())) } else { lens::whole(self.lens, p, skin) };
        for (j, k) in to.iter().enumerate() {
            let c = all.as_ref().map_or_else(|| lens::grain(self.lens, p, skin, j), |a| a[j]);
            let held = skin.get(j).is_none_or(|s| s.held);
            self.skins[(at + k) as usize] = [c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 | (held as u32) << 31, 0];
        }
        for r in at / WIDE..(at + to.len() as u32).div_ceil(WIDE) { if !self.dirty.contains(&r) { self.dirty.push(r); } }
    }
    /// Where a small piece of something grown keeps the grains it still has, and no others: each with its place among the figure's slots.
    fn piece(&mut self, id: u32, f: Figure, body: &Body) -> Option<(u32, (u32, u32, u32))> {
        let i = self.row(id, body.left.max(1))?;
        if self.rows[i].rev == 0 || self.rows[i].rev != body.rev.max(1) {
            self.fig(f);
            let (p, to) = (plan(f), &self.figs[f as usize].as_ref().expect("made above").to);
            let mut has: Vec<(u32, usize)> = (0..body.skin.len().min(to.len())).filter(|&j| body.skin[j].held).map(|j| (to[j], j)).collect();
            has.sort_unstable();
            let row = &mut self.rows[i];
            has.truncate(row.len as usize);
            for (k, &(slot, j)) in has.iter().enumerate() {
                let t = state::texel(p, body, j);
                self.skins[row.at as usize + k] = [t[0], t[1] | slot << PLACE];
            }
            let count = |is: fn(&Slot) -> bool| has.iter().filter(|h| is(&p.slots[h.1])).count() as u32;
            (row.rev, row.own) = (body.rev.max(1), (has.len() as u32, count(|s| !s.core), count(is_stem)));
            for r in row.at / WIDE..(row.at + row.len).div_ceil(WIDE) { if !self.dirty.contains(&r) { self.dirty.push(r); } }
        }
        Some((self.rows[i].at, self.rows[i].own))
    }
    /// Where a touched body keeps its skin on the card; marked to go up again if it changed.
    fn skin(&mut self, id: u32, f: Figure, body: &Body) -> u32 {
        let skin = &body.skin;
        let Some(i) = self.row(id, skin.len() as u32) else { return u32::MAX };
        let (at, since) = (self.rows[i].at, self.rows[i].rev);
        let load = self.load.filter(|_| self.lens == Lens::Load && !gem_core::shards::hangs(f));
        let shifts = (load.unwrap_or(0.) - self.rows[i].load).abs() > 0.03;
        if since != body.rev || since == 0 || shifts {
            (self.rows[i].rev, self.rows[i].load) = (body.rev.max(1), load.unwrap_or(0.));
            if self.lens != Lens::Off && id & (HELD | WHOLE) != HELD { self.paint(f, body, at, load); return at; }
            self.fig(f);
            let fig = self.figs[f as usize].as_ref().expect("made above");
            // Only what changed since it was last sent: a blow touches a few blocks of a body, not all of it.
            let all = (since == 0).then_some(0..skin.len());
            let (p, n, skins, dirty) = (plan(f), skin.len().min(fig.to.len()), &mut self.skins, &mut self.dirty);
            let mut put = |j: usize| {
                let w = at + fig.to[j];
                let had = std::mem::replace(&mut skins[w as usize], state::texel(p, body, j))[0] >> 31 == 1;
                if dirty.last() != Some(&(w / WIDE)) && !dirty.contains(&(w / WIDE)) { dirty.push(w / WIDE); }
                had
            };
            for range in all.into_iter().chain(body.changed(since).filter(|_| since != 0)) {
                for j in range.start..range.end.min(n) {
                    // Where one has gone or come, those beside it look otherwise too, and they may be in a block that has not changed.
                    if put(j) != skin[j].held && since != 0 { for k in p.near[j] { if (k as usize) < n { put(k as usize); } } }
                }
            }
        }
        at
    }
    /// What nobody holds. `facing` is the way back to the eye.
    pub fn free(&mut self, grains: &[Grain], alpha: f32, eye: V3, fwd: V3, ground: impl Fn(f32, f32) -> f32) {
        let ahead = (alpha - 1.) * DT;
        let n = V(-fwd[0], -fwd[1], 0.55 - fwd[2]).norm();
        for (i, g) in grains.iter().enumerate() {
            // What lies for good goes by its place, and is the same one of them before and after somebody touches it.
            let rank = rank(if g.stays() && g.mind == Mind::Lie { (g.x.to_bits() ^ g.y.to_bits().rotate_left(16)) as usize } else { i });
            let (dx, dy) = (g.x - eye[0], g.y - eye[1]);
            // Half of them are behind the eye: those cost nothing but the asking.
            if dx * fwd[0] + dy * fwd[1] < -1. { continue; }
            let far = (dx * dx + dy * dy).sqrt();
            if far > 28. || rank > keep(far) { continue; }
            let burning = g.heat > 0.8;
            let (side, glow) = match g.mind {
                Mind::Reel => (1., 130), Mind::Creep => (1., 26),
                // A leaf is no crumb: it is as wide as those that still hang there.
                _ if g.stuff == gem_matter::Stuff::Leaf && !g.pinned => (LEAF_FLIES, g.stuff.row().gleam(g.t)),
                _ => (1., if g.pinned { 90 } else { g.stuff.row().gleam(g.t) }),
            };
            let still = g.pinned || matches!(g.mind, Mind::Lie | Mind::Reel);
            let at = if still { V(g.x, g.y, g.h) } else { V(g.x + g.vx * ahead, g.y + g.vy * ahead, g.h + g.vh * ahead) };
            // One that flies into the eye does not fill it.
            let near = if still { 1. } else { (far / NEAR_EYE).clamp(0.3, 1.) };
            if let Some(rgb) = lens::free(self.lens, g) { self.live.push(dot(at + V(0., 0., ground(g.x, g.y)), GRAIN * near, rank, rgb, 255, n, 0, 0)); continue; }
            // What does not burn can still be hot.
            let hot = if burning || g.heat <= 0. { None } else { bank::shines(g.rgb, (g.heat * 255.) as u8).filter(|_| g.stuff.row().warmth.takes > 0.) };
            if let Some((rgb, glow)) = hot { self.live.push(dot(at + V(0., 0., ground(g.x, g.y)), GRAIN * side * near, rank, rgb, glow, n, 0, gloss(g.stuff))); continue; }
            self.live.push(dot(at + V(0., 0., ground(g.x, g.y)), GRAIN * side * near, rank, if glow > 200 { g.rgb } else { let k = if g.mind == Mind::Fly { 1. - 0.25 * g.t.clamp(0., 0.5) } else { 0.875 }; g.rgb.map(|c| (c as f32 * k) as u8) }, glow, n, if burning { 12 } else { 0 }, gloss(g.stuff)));
        }
    }

    /// What is only to show a way: as fine as a mote on the glass however near it is, so that it hides nothing behind it.
    pub fn shown(&mut self, grains: &[Grain], eye: V3, fwd: V3, ground: impl Fn(f32, f32) -> f32) {
        let n = V(-fwd[0], -fwd[1], 0.55 - fwd[2]).norm();
        for g in grains {
            let at = V(g.x, g.y, g.h + ground(g.x, g.y));
            let far = (at - V(eye[0], eye[1], eye[2])).len();
            self.live.push(dot(at, (far * MOTE).min(GRAIN), 0, g.rgb, MOTE_GLOWS, n, 0, 0));
        }
    }

    /// Sees to it that room `i` stands as `key` says it should; `dress` names everything in it. Posed only when it changes.
    pub fn room(&mut self, i: usize, key: u64, seen: bool, dress: impl FnOnce(&mut Vec<Pose>)) {
        if self.rooms.len() <= i { self.rooms.resize_with(i + 1, Set::default); }
        self.rooms[i].seen = seen;
        if self.rooms[i].key == key && key != 0 { return; }
        let mut wanted = vec![];
        dress(&mut wanted);
        let set = &mut self.rooms[i];
        (set.key, set.items, set.parts) = (key, Vec::with_capacity(wanted.len()), vec![]);
        for p in &wanted {
            let from = set.parts.len() as u32;
            stand(p, &mut self.rest, &mut self.one, &mut set.parts);
            set.items.push(Item { stands: true, ..item(p, (from, set.parts.len() as u32)) });
        }
        set.bones = set.parts.iter().flat_map(|p| { let (r, a) = (p.turn, p.at); [[r.0.0, r.0.1, r.0.2, a.0], [r.1.0, r.1.1, r.1.2, a.1], [r.2.0, r.2.1, r.2.2, a.2]] }).collect();
    }

    /// Ends the frame: what is in sight gets a header, and everything changed goes up to the card.
    /// `snow` says how deep it lies at a place, 0 to 1.
    pub fn end(&mut self, gpu: &Gpu, cam: &crate::camera::Camera, snow: impl Fn(f32, f32) -> f32) {
        self.live.truncate(LIVE);
        self.bones.clear();
        self.heads.clear();
        self.heads.extend([[0; 4]; 4]);
        let eye = V(cam.eye[0], cam.eye[1], cam.eye[2]);
        let mut total = 0;
        let (rooms, items) = (std::mem::take(&mut self.rooms), std::mem::take(&mut self.items));
        let mut wanted = std::mem::take(&mut self.wanted);
        wanted.clear();
        // A room's parts go up as they were set down when it changed, all of it or none; what moves, part by part.
        let bone = |p: &Part| { let (r, a) = (p.turn, p.at); [[r.0.0, r.0.1, r.0.2, a.0], [r.1.0, r.1.1, r.1.2, a.1], [r.2.0, r.2.1, r.2.2, a.2]] };
        let room_cap = (BONE_ROWS * WIDE) as usize;
        for set in rooms.iter().filter(|s| s.seen && !s.items.is_empty()) {
            let mut base = None;
            for it in &set.items {
                let far = (it.mid.0 - eye.0).hypot(it.mid.1 - eye.1) - 1.;
                if far > if gem_matter::green::sways(it.f) > 0. { BIG_FAR } else { cam.reach() } || !cam.sees([it.mid.0, it.mid.1, it.mid.2], it.r) { continue; }
                let at = *base.get_or_insert_with(|| {
                    let at = self.bones.len();
                    if at + set.bones.len() <= room_cap { self.bones.extend_from_slice(&set.bones); }
                    at
                });
                if at + set.bones.len() > room_cap { break; }
                wanted.push((Item { parts: ((at / 3) as u32 + it.parts.0, 0), ..*it }, far));
            }
        }
        for it in &items {
            let mut far = if it.flags & HAND != 0 { 0. } else { (it.mid.0 - eye.0).hypot(it.mid.1 - eye.1) - 1. };
            // A tree that lies there is as far off as its nearest bough, and not as its foot.
            if gem_matter::tree::is(it.f) { far = self.parts[it.parts.0 as usize..it.parts.1 as usize].iter().map(|p| (p.at.0 - eye.0).hypot(p.at.1 - eye.1) - 1.).fold(far, f32::min); }
            if far > if gem_matter::green::sways(it.f) > 0. { BIG_FAR } else { cam.reach() } || it.flags & HAND == 0 && !cam.sees([it.mid.0, it.mid.1, it.mid.2], it.r) { continue; }
            if self.bones.len() + 3 * (it.parts.1 - it.parts.0) as usize > room_cap { break; }
            let first = (self.bones.len() / 3) as u32;
            for p in &self.parts[it.parts.0 as usize..it.parts.1 as usize] { self.bones.extend(bone(p)); }
            wanted.push((Item { parts: (first, 0), ..*it }, far));
        }
        wanted.truncate((HEAD_ROWS * WIDE / 4) as usize - 1);
        if self.lens != Lens::Off { for (it, _) in wanted.iter_mut().filter(|w| w.0.skin == u32::MAX && w.0.flags & HAND == 0) { it.skin = self.whole(it.f); } }
        let grown = |f: Figure| gem_matter::tree::is(f);
        // One that is broken open keeps all of its grains twice as far, with what is inside.
        let seen = |it: &Item, far: f32| if it.flags & HOLES != 0 { far * 0.5 } else { far };
        let most = if self.wood == 0 { WOOD } else { self.wood } as f32;
        let lies: Vec<_> = wanted.iter().filter(|w| grown(w.0.f)).map(|w| { let far = w.1.max(1.); ((w.0.mid.1 - eye.1).atan2(w.0.mid.0 - eye.0), (plan(w.0.f).size.0 * 0.4 / far).atan(), far) }).collect();
        let mut shows = seen_past(&lies).into_iter();
        let all: Vec<_> = wanted.iter().filter(|w| grown(w.0.f)).map(|w| {
            let (g, left) = (self.fig(w.0.f), shows.next().unwrap_or(1.));
            let far = seen(&w.0, w.1);
            Seen { share: share(far), gives: gives(far), left, of: w.0.own.map_or((g.shell, g.trunk), |o| (o.1, o.2)) }
        }).collect();
        let spare = spare(&all, most);
        let mut parts = all.iter().map(|a| a.part(spare));
        for (it, far) in &wanted {
            let far = *far;
            let f = it.f;
            // What is bigger is as far off as something small that is nearer.
            let far = far / gem_matter::green::looms(f);
            let level = keep(far);
            let blow = self.blows.iter().find(|b| (b.0.0 - it.mid.0).hypot(b.0.1 - it.mid.1) < 1.2).copied().unwrap_or((V::default(), RIPPLE));
            let fig = self.fig(f);
            // Broken open, all of it is drawn: from afar as well, or it would look like a shell.
            let open = it.flags & HOLES != 0 && fig.all > fig.n[2];
            let few = far > BIG_FEW;
            let level = if open && !few { 3 } else { level };
            let (at, n) = (fig.at, if few { fig.n[0] / 4 } else if open { fig.all } else { fig.n[level.min(2) as usize] });
            let mut wide = if few { 3.7 } else { gem_matter::thin::WIDER[level.min(2) as usize] };
            // What is solid shows its inside there, and not the back of the far face.
            let (mut n, mut flags) = (n, if open { it.flags & !HOLES } else { it.flags });
            if grown(f) {
                let part = parts.next().unwrap_or(1.);
                let (all, shell, trunk) = it.own.unwrap_or((fig.all, fig.shell, fig.trunk));
                (n, wide) = (if part == 1. && it.flags & HOLES != 0 { all } else { (drawn((shell, trunk), part) as u32).max(shell.min(1)) }, wider(part));
                flags |= (((1. - wider(stem(part)) / wide) * 30.).round().clamp(0., 15.) as u32) << SLIM;
            }
            // These deliberately sparse timber bodies use grains wider than the per-slot size field can draw.
            let stock = match f { Figure::ShelterPost => 1.8, Figure::ShelterScreen => 2.2, _ => 1. };
            let side = plan(f).grain * gem_matter::COVER * wide * stock;
            let b = |v: f32| v.to_bits();
            self.heads.extend([
                [total, at, part_start(it.parts.0, it.covered), it.skin],
                [b(blow.0.0), b(blow.0.1), b(blow.0.2), b(blow.1)],
                [b(it.flash), b(it.glow), b(it.cut), flags],
                // Only what is held needs to know how hot it is, and only what is not how tall.
                [b(side), b(if it.flags & HAND != 0 { it.hot } else { plan(f).size.1 }), b(sways_and_bears(it, &snow)), b(it.ground)],
            ]);
            total += n;
        }
        (self.rooms, self.items, self.wanted) = (rooms, items, wanted);
        self.heads[0][0] = (self.heads.len() / 4 - 1) as u32;
        self.posed = total;
        self.upload(gpu);
    }

    fn upload(&mut self, gpu: &Gpu) {
        let (d, q) = (&gpu.device, &gpu.queue);
        let rows = (self.slots.len() as u32).div_ceil(WIDE).max(64).next_power_of_two().min(WIDE);
        if self.card.as_ref().is_none_or(|c| c.rows < rows) {
            let t = |label, h, f| crate::gpu::texture(d, label, WIDE, h, f, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
            use wgpu::TextureFormat::*;
            let (slots, bones, heads, skins) = match self.card.take() {
                Some(c) => (t("slots", rows, Rgba32Uint), c.bones, c.heads, c.skins),
                None => {
                    self.dirty = (0..SKIN_ROWS).collect();
                    self.skins.resize((SKIN_ROWS * WIDE) as usize, [0; 2]);
                    (t("slots", rows, Rgba32Uint), t("bones", BONE_ROWS, Rgba32Float), t("heads", HEAD_ROWS, Rgba32Uint), t("skins", SKIN_ROWS, Rg32Uint))
                }
            };
            let v = |t: &Texture| t.create_view(&Default::default());
            let group = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("bodies"), layout: &gpu.bodies, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&v(&slots)) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&v(&bones)) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&v(&heads)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&v(&skins)) },
            ] });
            self.sent = 0;
            (self.had_bones, self.had_heads) = (vec![], vec![]);
            self.card = Some(Card { slots, rows, bones, heads, skins, group });
        }
        let c = self.card.as_ref().expect("made above");
        // Whole rows, from the first one that has anything new.
        if self.sent < self.slots.len() {
            let from = self.sent as u32 / WIDE;
            let to = (self.slots.len() as u32).div_ceil(WIDE);
            self.slots.resize((to * WIDE) as usize, [0; 4]);
            put_rows(q, &c.slots, from, bytemuck::cast_slice(&self.slots[(from * WIDE) as usize..(to * WIDE) as usize]), 16);
            let used = self.figs.iter().flatten().map(|f| (f.at + f.room) as usize).max().unwrap_or(0);
            self.slots.truncate(used);
            self.sent = used;
        }
        // Only rows that differ from what the card has: props that stand still cost nothing to send again.
        let used = [self.bones.len(), self.heads.len()].map(|n| n * 16);
        self.bones.resize(self.bones.len().next_multiple_of(WIDE as usize), [0.; 4]);
        self.heads.resize(self.heads.len().next_multiple_of(WIDE as usize), [0; 4]);
        for (t, now, used, had) in [(&c.bones, bytemuck::cast_slice(&self.bones), used[0], &mut self.had_bones), (&c.heads, bytemuck::cast_slice(&self.heads), used[1], &mut self.had_heads)] {
            changed(now, used, had, |(x, y), (w, h), bytes| put_box(q, t, (x, y), (w, h), bytes, 16));
        }
        // Rows beside each other go as one: it is the asking that is dear, not the bytes.
        let mut to = 0;
        while let Some(from) = self.dirty.iter().copied().filter(|r| *r >= to).min() {
            to = from + 1;
            while self.dirty.contains(&to) { to += 1; }
            put_rows(q, &c.skins, from, bytemuck::cast_slice(&self.skins[(from * WIDE) as usize..(to * WIDE) as usize]), 8);
        }
        self.dirty.clear();
    }
    /// What the bodies are drawn with.
    pub fn card(&self) -> Option<&BindGroup> { self.card.as_ref().map(|c| &c.group) }
}

/// Finds what of the first `used` bytes of `now`, which is whole rows, is not what `had` says the texture holds; says it to
/// `send` box by box (corner, size, and the bytes of it), and remembers it. Rows that changed beside each other go as one: it is the
/// asking that is dear. One that changed by itself, as in nearly every frame, goes from its first new texel to its last.
pub(crate) fn changed(now: &[u8], used: usize, had: &mut Vec<u8>, mut send: impl FnMut((u32, u32), (u32, u32), &[u8])) {
    const TEXEL: usize = 16;
    const ROW: usize = WIDE as usize * TEXEL;
    let row = |k: usize| k * ROW..((k + 1) * ROW).min(used);
    let same = |k: usize| had.get(row(k)).is_some_and(|h| h == &now[row(k)]);
    let rows = used.div_ceil(ROW);
    let mut k = 0;
    while k < rows {
        if same(k) { k += 1; continue; }
        let from = k;
        while k < rows && !same(k) { k += 1; }
        if k - from > 1 { send((0, from as u32), (WIDE, (k - from) as u32), &now[from * ROW..k * ROW]); continue; }
        let (now, old) = (&now[row(from)], had.get(from * ROW..).unwrap_or(&[]));
        let new = |i: &usize| old.get(i * TEXEL..(i + 1) * TEXEL) != Some(&now[i * TEXEL..(i + 1) * TEXEL]);
        let n = now.len() / TEXEL;
        let (a, b) = ((0..n).find(new).unwrap_or(0), (0..n).rfind(new).unwrap_or(n - 1) + 1);
        send((a as u32, from as u32), ((b - a) as u32, 1), &now[a * TEXEL..b * TEXEL]);
    }
    had.clear();
    had.extend_from_slice(&now[..used]);
}
/// Sends whole rows of a texture `WIDE` texels across, starting at row `from`.
fn put_rows(q: &wgpu::Queue, t: &Texture, from: u32, bytes: &[u8], texel: u32) { put_box(q, t, (0, from), (WIDE, bytes.len() as u32 / (WIDE * texel)), bytes, texel); }
pub(crate) fn put_box(q: &wgpu::Queue, t: &Texture, (x, y): (u32, u32), (w, h): (u32, u32), bytes: &[u8], texel: u32) {
    if w == 0 || h == 0 { return; }
    q.write_texture(wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, bytes, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * texel), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arm_before_the_eye_is_made_again_for_a_wound_and_a_plate_and_not_for_the_blade() {
        use gem_core::wounds::Ail;
        let mut w = gem_core::World::lab(7);
        let mut g = Grains::default();
        g.wear_arms(&w);
        let now = |g: &Grains| { let e = g.eyes.as_ref().unwrap(); (e.arms.each_ref().map(|a| a.rev), e.sleeves.each_ref().map(|s| s.as_ref().unwrap().plated())) };
        let clean = now(&g);
        assert_eq!(clean.1, [false; 2]);
        w.lab_gear(1., true, false);
        g.wear_arms(&w);
        assert_eq!(now(&g), (clean.0, [true; 2]), "a suit is put on over the same arms");
        w.lab_wound(Ail::Bleed, 1.);
        g.wear_arms(&w);
        let hurt = now(&g);
        assert!(hurt.0 != clean.0 && hurt.1 == [true; 2], "blood shows at once, and the plate stays on");
        w.lab_wound(Ail::Bleed, 0.);
        g.wear_arms(&w);
        assert!(now(&g).0 != hurt.0, "and it goes again");
    }

    #[test]
    fn a_mark_is_on_the_same_place_of_the_hand_whatever_that_holds() {
        use std::collections::BTreeMap;
        let mut w = gem_core::World::lab(7);
        let mut g = Grains::default();
        let cam = crate::camera::Camera::default();
        // Each face by where it lies on the arm at rest, and its color.
        let mut faces = |w: &gem_core::World, hold| {
            g.begin(1. / 60., Lens::Off);
            g.wear_arms(w);
            let grip = gem_matter::moves::Grip { at: V(1., 0., -0.4), turn: gem_matter::aim(V(0., 0., 1.), V(1., 0., 0.)) };
            assert!(g.reach(grip::HoldAt { hold, grip, side: 1, open: 0. }, [V(-0.5, 0.4, -0.7), V(0.1, 0.2, -0.6)], 1., &cam));
            g.flesh.faces().chunks(3).map(|f| ([0, 1, 2].map(|k| (f.iter().map(|v| v.local[k]).sum::<f32>() * 2000.).round() as i32), f[0].color[..3].iter().map(|c| (c * 255.) as i32).collect::<Vec<_>>())).collect::<BTreeMap<_, _>>()
        };
        let holds = [grip::Hold::Sword, grip::Hold::Axe, grip::Hold::Bow, grip::Hold::Staff, grip::Hold::Fist];
        let clean = holds.map(|h| faces(&w, h));
        w.player.lives = 1;
        let hurt = holds.map(|h| faces(&w, h));
        let marked = |n: usize| hurt[n].iter().filter_map(|(at, c)| clean[n].get(at).map(|was| (*at, was != c))).collect::<BTreeMap<_, _>>();
        let first = marked(0);
        for n in 1..holds.len() {
            let both: Vec<(bool, bool)> = marked(n).iter().filter_map(|(at, is)| first.get(at).map(|was| (*was, *is))).collect();
            let (on, off) = (both.iter().filter(|b| b.0 && b.1).count(), both.iter().filter(|b| b.0 != b.1).count());
            println!("{:?}: {} faces in both, {on} marked, {off} in one alone", holds[n], both.len());
            assert!(on > 20 && off * 20 <= on, "{:?}: {on} marked in both and {off} in one alone", holds[n]);
        }
    }

    #[test]
    fn nothing_lies_on_a_whole_arm_and_one_that_is_hot_or_half_gone_keeps_its_shape() {
        use gem_core::limbs::Place;
        let sleeves = |w: &gem_core::World| { let mut g = Grains::default(); g.begin(1. / 60., Lens::Off); g.wear_arms(w); let e = g.eyes.unwrap(); e.sleeves.map(|s| s.map(|s| s.clean())) };
        let mut w = gem_core::World::lab(7);
        assert_eq!(sleeves(&w), [Some(true); 2]);
        w.player.lives -= 1;
        assert_eq!(sleeves(&w), [Some(false); 2]);
        w.player.lives += 1;
        assert_eq!(sleeves(&w), [Some(true); 2]);
        w.lab_limb(Place::Hands, gem_matter::Stuff::Iron, 0.7);
        w.lab_limb_is(Place::Hands, 200., 0.);
        // The stuff goes to one arm first, and there may be none of it on the other.
        let hot = sleeves(&w);
        assert!(hot.iter().all(Option::is_some) && hot.contains(&Some(false)), "a hot arm of iron: {hot:?}");
    }

    #[test]
    fn a_suit_put_on_or_taken_off_shows_the_cuts_as_it_would_from_the_start() {
        let cam = crate::camera::Camera::default();
        let seen = |g: &mut Grains, w: &gem_core::World| {
            g.begin(1. / 60., Lens::Off);
            g.wear_arms(w);
            let grip = gem_matter::moves::Grip { at: V(1., 0., -0.4), turn: gem_matter::aim(V(0., 0., 1.), V(1., 0., 0.)) };
            assert!(g.reach(grip::HoldAt { hold: grip::Hold::Fist, grip, side: 1, open: 0. }, [V(-0.5, 0.4, -0.7), V(0.1, 0.2, -0.6)], 1., &cam));
            g.flesh.faces().iter().map(|v| v.color).collect::<Vec<_>>()
        };
        let mut w = gem_core::World::lab(7);
        w.player.lives = 1;
        let mut kept = Grains::default();
        let bare = seen(&mut kept, &w);
        w.lab_cut(2, 1.);
        let suited = seen(&mut kept, &w);
        assert!(suited != bare && suited == seen(&mut Grains::default(), &w));
        w.player.gear.plates = None;
        assert!(seen(&mut kept, &w) == bare);
    }

    #[test]
    fn a_wet_arm_is_darker_and_is_not_made_again_as_it_dries() {
        let mut w = gem_core::World::lab(7);
        let mut g = Grains::default();
        let cam = crate::camera::Camera::default();
        let mut light = |w: &gem_core::World| {
            g.begin(1. / 60., Lens::Off);
            g.wear_arms(w);
            let grip = gem_matter::moves::Grip { at: V(1., 0., -0.4), turn: gem_matter::aim(V(0., 0., 1.), V(1., 0., 0.)) };
            assert!(g.reach(grip::HoldAt { hold: grip::Hold::Fist, grip, side: 1, open: 0. }, [V(-0.5, 0.4, -0.7), V(0.1, 0.2, -0.6)], 1., &cam));
            let mesh = g.flesh.faces();
            let sum: f32 = mesh.iter().map(|v| v.color[..3].iter().sum::<f32>()).sum();
            (sum / mesh.len() as f32, g.eyes.as_ref().unwrap().arms[1].rev)
        };
        let dry = light(&w);
        w.lab_wet(1.);
        let wet = light(&w);
        assert!(wet.0 < dry.0 * 0.75 && wet.1 == dry.1, "{wet:?} {dry:?}");
        w.lab_wet(0.);
        assert_eq!(light(&w), dry);
    }

    #[test]
    fn shafts_keep_the_same_mesh_when_they_leave_the_hand() {
        let pose = Part { at: V(6., 4., 1.4), turn: gem_matter::aim(V(0.7, -0.5, 0.1), V(0., 0., 1.)) };
        for f in (0..9).map(|look| Figure::Arrow.look(look)).chain(std::iter::once(Figure::CrossbowBolt)) {
            let mut hand = Grains::default();
            let mut air = Grains::default();
            hand.leaving_hand(f, pose);
            air.world_shaft(f, pose);
            assert!(!air.weapon_mesh.is_empty(), "{f:?} in flight fell back to grains");
            assert!(hand.weapon_mesh.iter().map(|v| v.at).eq(air.weapon_mesh.iter().map(|v| v.at)), "{f:?} changed shape");
            assert!(air.items.is_empty(), "{f:?} still draws grain over the surface");
        }
    }

    #[test]
    fn lodged_shafts_keep_their_points_and_show_their_damage() {
        let pose = Part { at: V(6., 4., 1.4), turn: gem_matter::aim(V(0.7, -0.5, 0.1), V(0., 0., 1.)) };
        let ground = 0.7;
        for f in (0..9).map(|look| Figure::Arrow.look(look)).chain(std::iter::once(Figure::CrossbowBolt)) {
            let mut parts = vec![];
            crate::hands::shaft(f, pose.at, pose.turn, &mut parts);
            let mut body = Body::whole(f);
            let mut lodged = Grains::default();
            let mut flight = Grains::default();
            flight.world_shaft(f, pose);
            assert!(lodged.loose_shaft(f, &body, &parts, ground), "{f:?}");
            let mesh = &lodged.weapon_mesh;
            assert_eq!(mesh.len(), flight.weapon_mesh.len(), "{f:?}");
            for (here, air) in mesh.iter().zip(&flight.weapon_mesh) {
                assert_eq!(here.at, [air.at[0], air.at[1], air.at[2] + ground]);
                assert_eq!(here.depth, 1.);
            }
            assert!(lodged.items.is_empty(), "{f:?} still draws grain over the surface");

            lodged.begin(0., Lens::Stuff);
            assert!(!lodged.loose_shaft(f, &body, &parts, ground), "{f:?} must show its materials");
            lodged.begin(0., Lens::Off);
            body.skin[0].heat = 50;
            assert!(!lodged.loose_shaft(f, &body, &parts, ground), "{f:?} must show its heat");
            body.skin[0].heat = 0;
            body.skin[0].held = false;
            body.left -= 1;
            assert!(!lodged.loose_shaft(f, &body, &parts, ground), "{f:?} must show its missing grain");
            assert!(lodged.weapon_mesh.is_empty());
        }
    }

    /// The picture has a petal on the bush as long as the rules have.
    #[test]
    fn the_shader_and_the_rules_let_petals_go_at_once() {
        assert!(include_str!("shaders/grain.wgsl").contains(&format!("const PETAL_LASTS: i32 = {};", gem_core::tuning::season::LASTS)));
        let mut draw = Grains::default();
        let f = Figure::Bush;
        draw.fig(f);
        let fig = draw.figs[f as usize].as_ref().unwrap();
        let range = gem_matter::tree::petals(f);
        for (k, i) in range.clone().enumerate() {
            let code = draw.slots[(fig.at + fig.to[i]) as usize];
            assert_eq!(code[2] >> 29, 7);
            assert_ne!((code[2] >> 24) & 15, 1);
            assert_eq!(code[3] >> 24, gem_core::petals::lets_go(k, range.len()) as u32);
        }
    }
    #[test]
    fn a_leaf_keeps_its_life_when_its_slot_moves_on_the_card() {
        let mut draw = Grains::default();
        let f = Figure::Oak;
        draw.fig(f);
        let fig = draw.figs[f as usize].as_ref().unwrap();
        let mut moved = false;
        for (i, s) in plan(f).slots.iter().enumerate().filter(|(_, s)| s.thin && s.stuff == Stuff::Leaf) {
            let j = fig.to[i];
            moved |= i != j as usize;
            let code = draw.slots[(fig.at + j) as usize];
            assert_eq!(code[3] >> 24, leaf_life(s) as u32, "{i} moved to {j}");
        }
        assert!(moved);
    }
    use gem_matter::sheet;
    /// Two surfaces in one plane fight over every pixel of it.
    #[test]
    fn a_doorway_leaves_the_walls_of_the_passage_alone() {
        let slots = &plan(Figure::Frame).slots;
        let gone = slots.iter().filter(|s| buried(Figure::Frame, s)).count();
        assert!(gone > 50 && gone < slots.len() / 12, "{gone} of {}", slots.len());
        assert!(plan(Figure::Crate).slots.iter().all(|s| !buried(Figure::Crate, s)));
    }
/// Of two rows of trees the one in front keeps its grains, and nothing jumps as one walks past them.
    #[test]
    fn a_wood_is_drawn_where_it_shows() {
        let look = |x: f32| -> Vec<f32> {
            let at = (0..40).map(|i| ((i % 20) as f32 * 3. - 30., 12. + (i / 20) as f32 * 5.));
            seen_past(&at.map(|(tx, ty)| { let far = (tx - x).hypot(ty); (ty.atan2(tx - x), (3f32 / far).atan(), far) }).collect::<Vec<_>>())
        };
        let (mut was, mut x) = (look(0.), 0.);
        assert!(was[10] > 0.8 && was[30] < 0.6 && was[30] > 0.1, "in front {}, behind {}", was[10], was[30]);
        while x < 12. { x += 0.05; let now = look(x); for (a, b) in was.iter().zip(&now) { assert!((a - b).abs() < 0.05, "at {x}: {a} to {b}"); } was = now; }
    }
    /// However many trees there are, and however one walks, they stay under what they may come to and none of them jumps.
    #[test]
    fn a_wood_stays_within_its_means() {
        let n = plan(Figure::Oak).slots.len() as u32;
        for many in [1, 10, 30, 170] {
            let all: Vec<Seen> = (0..many).map(|i| 5. + (i as f32 * 7.3) % 60.).map(|far| Seen { share: share(far), gives: gives(far), left: 1., of: (n, n / 8) }).collect();
            let k = spare(&all, WOOD as f32);
            let sum: f32 = all.iter().map(|a| drawn(a.of, a.part(k))).sum();
            println!("{many} trees: {sum} grains, {k} of their share");
            assert!(sum <= WOOD as f32 + 100. && k > 0.);
        }
        // Where there are too many, and it stands behind others, too.
        for k in [1., 0.3] {
            let grains = |far: f32| drawn((n, n / 8), Seen { share: share(far), gives: gives(far), left: k, of: (n, n / 8) }.part(k));
            let (mut was, mut far) = (grains(1.), 1.);
            assert_eq!(was, n as f32);
            while far < 90. { far += 0.1; let now = grains(far); assert!(now <= was && now > was * 0.85, "at {far}: {was} to {now}"); was = now; }
        }
        // As much of the crown is covered from afar as near by.
        for k in [1., 0.5, 0.25, 0.05] { let c = k * wider(k) * wider(k); assert!((0.99..1.3).contains(&c), "{k}: {c}"); }
    }
    #[test]
    fn snuffing_one_held_torch_only_darkens_its_own_coals() {
        let mut g = Grains::default();
        g.begin(0.1, Lens::Off);
        let cam = crate::camera::Camera::default();
        let body = Body::whole(Figure::Torch);
        for (left, glow) in [(true, 0.11), (false, 0.)] {
            g.held_on(Figure::Torch, &body, Act::Idle, 0., V::default(), &cam, glow, 0., left);
        }
        let [lit, out] = g.items.as_slice() else { panic!("both torches must be drawn"); };
        assert_eq!(lit.flags & DEAD, 0);
        assert_eq!(out.flags & DEAD, DEAD);
        assert_eq!(lit.covered, out.covered, "both solid cases leave the same fuel grains");
        assert_ne!(lit.skin, out.skin, "the torches have separate render state");
    }

    /// A tree in forty pieces costs about what the tree did, and every piece finds room for its own grains.
    #[test]
    fn pieces_of_a_tree_cost_no_more_than_the_tree() {
        let (f, mut g) = (Figure::Oak, Grains::default());
        let n = plan(f).slots.len();
        g.begin(0.1, Lens::Off);
        let mut all = vec![0; n];
        for id in 0..40 {
            let mut b = Body::whole(f);
            for (j, s) in b.skin.iter_mut().enumerate() { s.held = j % 40 == id as usize; }
            b.left = b.skin.iter().filter(|s| s.held).count() as u32;
            g.body(id, f, &b, 0., 0., 0., |parts, _| parts.push(Part::default()));
            let it = *g.items.last().unwrap();
            let ((many, shell, trunk), at) = (it.own.unwrap(), (it.skin & !PIECE) as usize);
            assert!(it.skin & PIECE != 0 && many == b.left && trunk <= shell && shell <= many);
            let to = &g.figs[f as usize].as_ref().unwrap().to;
            for (k, t) in g.skins[at..at + many as usize].iter().enumerate() {
                assert!(t[0] >> 31 == 1 && (k == 0 || g.skins[at + k - 1][1] >> PLACE < t[1] >> PLACE));
                all[to.iter().position(|&w| w == t[1] >> PLACE).unwrap()] += 1;
            }
        }
        assert!(g.items.len() == 40 && all.iter().all(|&k| k == 1));
    }
    /// Whatever is sent, the card ends with what it should have, and a frame in which one thing moved sends little.
    #[test]
    fn the_card_has_what_was_worked_out() {
        const ROW: usize = WIDE as usize * 16;
        let mut card = vec![0u8; ROW * 4];
        let mut had = vec![];
        let mut go = |now: &[u8]| {
            let (mut sent, mut whole) = (0, now.to_vec());
            whole.resize(now.len().next_multiple_of(ROW), 0);
            changed(&whole, now.len(), &mut had, |(x, y), (w, h), bytes| {
                assert_eq!(bytes.len(), (w * h * 16) as usize);
                for r in 0..h as usize { let (to, w) = ((y as usize + r) * ROW + x as usize * 16, w as usize * 16); card[to..to + w].copy_from_slice(&bytes[r * w..(r + 1) * w]); }
                sent += bytes.len();
            });
            assert!(card[..now.len()] == *now);
            sent
        };
        // Seven texels, one row and a bit, three rows and a bit, exactly two; growing and shrinking.
        let make = |texels: usize, salt: usize| (0..texels * 16).map(|i| (i * 7 + i / 251 + salt) as u8).collect::<Vec<_>>();
        for (n, salt) in [(7, 0), (3000, 1), (7, 1), (3000, 2), (7000, 3), (4096, 3), (4096, 4), (20, 4), (7000, 3)] { go(&make(n, salt)); }
        let mut now = make(7000, 3);
        assert_eq!(go(&now), 0, "nothing moved");
        for i in [5000 * 16 + 3, 5010 * 16] { now[i] ^= 255; }
        assert_eq!(go(&now), 11 * 16);
        // The first change in one row and in the next: both rows, whole.
        for i in [100 * 16, 2100 * 16] { now[i] ^= 255; }
        assert_eq!(go(&now), 2 * ROW);
    }
    /// What stands still is posed once, and still is what it was changed to in the lab.
    #[test]
    fn a_draft_that_changes_stands_as_it_is_now() {
        let mut rest = Rest::default();
        let mut stands = |text: Option<&str>| {
            sheet::show(text.map(|t| &*Box::leak(Box::new(sheet::Sheet::read(t).unwrap()))));
            let mut now = vec![];
            pose(Figure::Draft, Act::Idle, 0., &mut now);
            assert_eq!(rest.of(Figure::Draft), now);
            now
        };
        let nobody = stands(None);
        assert_ne!(stands(Some("like Bonehand\nsize 0.7")), stands(Some("like Bonehand\nsize 1.3")));
        assert_eq!(stands(None), nobody);
    }
    #[test]
    fn a_lens_has_a_row_for_what_was_never_hit() {
        let mut g = Grains::default();
        g.begin(0.1, Lens::Stuff);
        let at = g.whole(Figure::Barrel);
        let n = plan(Figure::Barrel).slots.len();
        assert!(g.skins[at as usize..at as usize + n].iter().all(|t| t[0] >> 31 == 1 && t[0] & 0xff_ffff != 0));
        assert_eq!(g.whole(Figure::Barrel), at);
        assert_ne!(g.whole(Figure::Crate), at);
        g.begin(0.1, Lens::Off);
        assert!(g.rows.is_empty());
    }
    /// "Same seed" on the card of a lost run goes straight into the same floor again. The renderer must not go on with the last run's.
    #[test]
    fn the_same_seed_again_is_not_the_same_run() {
        use gem_core::{Delver, Input, World, map::{SOLID, ThingKind}};
        // A barrel on the first floor, struck once at this height.
        let play = |pitch: f32| {
            let mut w = World::new(7, Delver::ALL[0]);
            w.mobs.clear();
            let i = w.floor.things.iter().position(|t| matches!(t.kind, ThingKind::Barrel | ThingKind::Crate)).unwrap();
            let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
            let side = [(0f32, 1.1f32), (1.1, 0.), (0., -1.1), (-1.1, 0.)].into_iter().find(|o| { let j = w.floor.idx(x + o.0, y + o.1); w.floor.tiles[j].open() && w.floor.flags[j] & SOLID == 0 }).unwrap();
            for _ in 0..300 {
                if w.prop(i).is_some() { break; }
                (w.player.x, w.player.y) = (x + side.0, y + side.1);
                w.step(&Input { aim: Some((-side.1).atan2(-side.0)), pitch, attack: true, ..Default::default() });
            }
            w.prop(i)?;
            Some((w, i))
        };
        let (mut level, mut g) = (crate::level::Level::default(), Grains::default());
        let mut wrong = |w: &World, i: usize| {
            // Drawn from its first frame, as every run is.
            level.at(0.);
            if level.build(&w.floor).0 { g.forget(); }
            level.at(w.time);
            g.begin(0.016, Lens::Off);
            let p = w.prop(i).unwrap();
            let f = gem_core::props::stance(&w.floor.things[i]).unwrap().0;
            let at = g.skin(1 << 30 | i as u32, f, &p.body);
            let to = &g.figs[f as usize].as_ref().unwrap().to;
            p.body.skin.iter().enumerate().filter(|(j, s)| (g.skins[(at + to[*j]) as usize][0] >> 31 == 1) != s.held).count()
        };
        let mut runs = [-0.5, -0.8, -0.3, -1., -0.1].into_iter().filter_map(play);
        let (a, i) = runs.next().expect("one of them lands");
        assert_eq!(wrong(&a, i), 0);
        let held = |w: &World| w.prop(i).unwrap().body.skin.iter().map(|s| s.held).collect::<Vec<_>>();
        let (b, _) = runs.find(|(w, _)| held(w) != held(&a)).expect("another lands elsewhere");
        assert_eq!(wrong(&b, i), 0, "grains of the last run's barrel in this one's");
    }

    /// What stands in the snow has it on top, as much as the rules say; what walks shakes it off. Both that and the wind go in one number.
    #[test]
    fn snow_lies_on_what_only_stands() {
        let snow = |x: f32, _: f32| if x < 5. { 0.6 } else { 0. };
        let bears = |f, stands| sways_and_bears(&Item { stands, ..item(&still(f, [3., 4., 0.], 0.), (0, 0)) }, &snow);
        assert_eq!([bears(Figure::Barrel, true), bears(Figure::Barrel, false)], [60., 0.]);
        for f in Figure::ALL.iter().copied() { let v = gem_matter::green::sways(f); assert!((0. ..0.5).contains(&v) && (bears(f, true).fract() - v).abs() < 1e-5, "{f:?}"); }
    }

    /// Damage changes the cap even if the pose stays the same. A loose piece takes only
    /// what travelled with it, even over ground still covered in snow.
    #[test]
    fn snow_on_a_struck_or_moving_piece_follows_its_own_load() {
        use gem_core::{World, glade::DELL, map::ThingKind};
        let mut w = World::lab_glade(3, gem_core::sky::Weather { warm: -5., hour: 12., ..Default::default() });
        let (x, y) = (DELL.0 - 5., DELL.1 - 3.);
        let i = w.floor.add_thing(ThingKind::Crate, x, y, 0).id;
        w.lab_snow(0., 0.6, 0.6);
        let mut g = Grains::default();
        g.items.push(Item { stands: true, ..item(&still(Figure::Crate, [x, y, 0.], 0.), (0, 0)) });
        let cap = |g: &Grains, w: &World| sways_and_bears(&g.items[0], &|x, y| w.snow_over(x, y)).floor();
        assert_eq!(cap(&g, &w), 60.);
        w.lab_chip(i);
        assert!(cap(&g, &w) < 60.);
        g.items[0].stands = false;
        g.items[0].mid.0 += 2.;
        assert!(w.snow_over(x + 2., y) > 0.);
        g.bears(0.42);
        assert_eq!(cap(&g, &w), 42.);
        g.bears(0.);
        assert_eq!(cap(&g, &w), 0.);
    }

    #[test]
    fn a_staff_keeps_its_fitted_head_in_either_hand() {
        use gem_core::{Input, Weapon, wield::Hand};
        let mut w = gem_core::World::lab(7);
        w.mobs.clear();
        w.player.weapons.push(Weapon::Staff);
        assert!(w.equip(Weapon::Staff).is_empty());
        w.lab_store(gem_matter::Stuff::Wood, 900);
        w.step(&Input { bench: 72, ..Input::default() });
        assert_eq!(crate::hands::staff_head(&w.player), Some(Figure::HollowShoe));
        let mut cam = crate::camera::Camera::default();
        cam.tan = (1., 0.56);
        cam.fwd = [1., 0., 0.];
        cam.right = [0., 1., 0.];
        cam.up = [0., 0., 1.];
        let mut g = Grains::default();
        let mut hands = crate::hands::Hands::default();
        for side in [Hand::Right, Hand::Left] {
            if side == Hand::Left {
                assert!(w.equip(Weapon::Sword).is_empty());
                assert!(w.equip_in(side, Weapon::Staff).is_empty());
            }
            for _ in 0..40 {
                g.begin(1. / 60., Lens::Off);
                g.wear_arms(&w);
                hands.hold(&w, &[], &cam, &mut g, (640., 360.), w.time, 1. / 60., false, false, None);
            }
            assert!(g.items.iter().any(|i| i.f == Figure::ArmStaff), "{side:?} missing haft");
            assert_eq!(g.items.iter().filter(|i| i.f == Figure::HollowShoe).count(), 1, "{side:?} fitting");
        }
    }

    #[test]
    fn a_long_gun_stays_in_the_lead_hand_when_the_lantern_comes_up() {
        use gem_core::Weapon;
        let mut w = gem_core::World::lab(7);
        w.mobs.clear();
        w.player.weapons.push(Weapon::Blunderbuss);
        assert!(w.equip(Weapon::Blunderbuss).is_empty());
        w.player.lamp_up = true;
        w.player.raise = 1.;
        assert!(w.player.rests_two_handed_weapon());
        let mut cam = crate::camera::Camera::default();
        cam.tan = (1., 0.56);
        cam.fwd = [1., 0., 0.];
        cam.right = [0., 1., 0.];
        cam.up = [0., 0., 1.];
        let mut g = Grains::default();
        let mut hands = crate::hands::Hands::default();
        for _ in 0..45 {
            g.begin(1. / 60., Lens::Off);
            g.wear_arms(&w);
            hands.hold(&w, &[], &cam, &mut g, (640., 360.), w.time, 1. / 60., false, false, None);
        }
        let gun = g.items.iter().find(|i| i.f == Figure::ArmBlunderbuss).expect("gun hangs from the firing hand");
        assert!(gun.covered > 0, "gun has solid geometry");
        let visible = plan(gun.f).slots.iter().filter(|s| {
            if s.part as u32 >= gun.covered { return false; }
            let V(x, y, z) = g.parts[(gun.parts.0 + u32::from(s.part)) as usize].put(s.at);
            cam.project([x, y, z]).is_some_and(|(x, y)| (0.05..0.96).contains(&x) && (-0.94..-0.18).contains(&y))
        }).count();
        assert!(visible > 40, "only {visible} places on the gun are still in view");
        assert!(g.items.iter().any(|i| i.f == Figure::ArmLantern));
    }

    #[test]
    fn a_crowd_never_takes_the_room_the_hands_need() {
        let mut g = Grains::default();
        g.begin(0.1, Lens::Off);
        let n = (1..2000).take_while(|i| g.row(*i, 3000).is_some()).count();
        assert!(n > 100, "{n}");
        for f in [Figure::ArmLantern, Figure::LegKick, Figure::ArmSword, Figure::ArmAxe] { assert!(g.row(HELD | f as u32, plan(f).slots.len() as u32).is_some(), "{f:?}"); }
    }
}
