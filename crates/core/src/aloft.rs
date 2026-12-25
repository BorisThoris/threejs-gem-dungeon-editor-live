//! What falls upwards. There is one stuff that does (`Stuff::rises`), and it goes by the rules for any other with the sign turned
//! round: a grain of it lies under the roof, a piece with enough of it in it goes up, what it hangs on is pulled, and in the
//! bag it takes weight off whoever carries it. Nothing here asks what a thing is, only what is in it.
//!
//! And chains, which hold down what would go up as they hold up what would come down. A chain is a piece of iron like any
//! other, made fast to a grain of what it holds; it bears what its thinnest place bears (`Stuff::holds`), hot or cold.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Grain, Mind};
use crate::lost::Lost;
use crate::state::*;
use crate::tuning::{DT, aloft::*};
use gem_matter::aloft::CHAIN;
use gem_matter::{Act, Figure, GRAIN, Part, Plan, Stuff, V, plan, pose};

/// What a chain is made fast to, both ends of it.
#[derive(Clone, Copy, Debug)]
pub struct Tie { /// The bolt in the ground.
    pub at: V, /// The piece it holds, and the grain of that it goes round.
    pub on: u32, pub hook: u32, /// Where that was last.
    pub end: V, /// How hard it is pulled, in what a grain of stone weighs.
    pub pull: f32, /// How much of what it bears lies on it, 0 to 1.
    pub asked: f32 }
crate::pack::pack!(Tie { at, on, hook, end, pull, asked });

impl Tie { pub(crate) fn from(at: V, end: V) -> Tie { Tie { at, on: u32::MAX, hook: 0, end, pull: 0., asked: 0. } } }

/// The air takes hold of what weighs next to nothing, and whatever is lightest in it comes up. `off`: how far off its middle it
/// is pulled.
pub(crate) fn drifts(l: &mut Lost, off: &V, yields: impl Fn(V) -> V, falls: f32, g: f32, dt: f32) {
    l.spin = l.spin + yields(off.cross(V(0., 0., -g * dt)));
    let k = 1. - AIR_HOLDS * (1. - falls) * 0.5 * dt;
    (l.v, l.spin) = (l.v * k, l.spin * k);
}

/// How high a grain of a chain is in its blueprint: 0 at the bolt.
fn heights(p: &Plan) -> Vec<f32> {
    let mut parts = vec![];
    pose(Figure::Mooring, Act::Idle, 0., &mut parts);
    p.slots.iter().map(|s| parts[s.part as usize].put(s.at).2).collect()
}
/// The places of a chain, by how high they are, in rows two grains high.
fn rows() -> &'static (Vec<u8>, usize) {
    static ROWS: std::sync::OnceLock<(Vec<u8>, usize)> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        let of: Vec<u8> = heights(plan(Figure::Mooring)).iter().map(|z| (z.larger(0.) / (GRAIN * 2.)) as u8).collect();
        let n = of.iter().copied().max().unwrap_or(0) as usize + 1;
        (of, n)
    })
}
/// Whether these places of a chain still go from one end of it to the other.
pub(crate) fn whole(p: &Plan, heap: &[usize]) -> bool {
    let (of, n) = rows();
    std::ptr::eq(p, plan(Figure::Mooring)) && heap.iter().any(|i| of[*i] == 0) && heap.iter().any(|i| of[*i] as usize + 2 >= *n)
}
/// What a chain bears when it is pulled, in grains of stone, and the row where that is.
pub(crate) fn bears(b: &Body) -> (f32, u8) {
    let (of, n) = rows();
    let mut row = vec![0f32; *n];
    for (s, k) in b.skin.iter().zip(of).filter(|(s, _)| s.held) { row[*k as usize] += s.stuff.holds(s.heat, s.frail).1; }
    // The last of it goes round what it holds.
    row[..n - 1].iter().enumerate().map(|(k, r)| (*r, k as u8)).min_by(|a, b| a.0.against(&b.0)).unwrap_or((0., 0))
}

impl World {
    /// How much room there is between the ground and the roof.
    pub(crate) fn head_room(&self, x: f32, y: f32) -> f32 { self.floor.ceil_at(x, y) - self.floor.ground_at(x, y) }
    /// A loose grain that falls upwards, a step on. Under a roof it lies as others do on the floor. Says whether it is gone.
    pub(crate) fn grain_rises(&self, g: &mut Grain, floor: f32, whim: f32) -> bool {
        g.vh = g.vh.smaller(GRAIN_RISES);
        if g.h < floor { (g.h, g.vh) = (floor, g.vh.larger(0.)); }
        let top = self.head_room(g.x, g.y) - GRAIN * 0.5;
        if g.h < top { let k = 1. - 0.8 * DT; (g.vx, g.vy) = (g.vx * k, g.vy * k); return g.h > GONE; }
        g.h = top;
        if g.vh > 1.8 { g.vh *= -0.2 - 0.15 * whim; (g.vx, g.vy) = (g.vx * 0.55, g.vy * 0.55); }
        else if g.vx.abs() + g.vy.abs() > 0.5 { (g.vh, g.vx, g.vy) = (0., g.vx * 0.8, g.vy * 0.8); }
        else { (g.mind, g.t, g.vx, g.vy, g.vh) = (Mind::Lie, 0., 0., 0., 0.); }
        false
    }

    /// What is in the bag weighs so much, in grains of stone. It may be less than nothing.
    pub fn bag_weighs(&self) -> f32 { self.player.craft.store.all().map(|(s, n)| s.weighs() * n as f32).sum() }
    /// How heavily the player steps: 1 as ever, and less with something in the bag that pulls upwards. What is heavy there takes
    /// from that first, and beyond it is a load one is used to.
    pub fn step_weighs(&self) -> f32 { if self.player.craft.store.of(Stuff::Lightstone) == 0 { return 1.; } (1. + self.bag_weighs() / PERSON).clamp(LEAST_STEP, 1.) }

    /// Sets a boulder of it down, held by two chains, and says which piece it is.
    pub fn moor(&mut self, x: f32, y: f32, face: f32) -> u32 {
        const HIGH: f32 = 0.85;
        let turn = gem_matter::yaw(face);
        let on = self.lay_piece(Figure::Boulder, V(x, y, HIGH), turn);
        for s in gem_matter::aloft::STAPLES {
            let l = self.lost.iter().find(|l| l.id == on).expect("just laid");
            let hook = nearest(l, turn.go(s) + V(x, y, HIGH), f32::MAX).expect("it is whole").0;
            let to = place(l, hook);
            // Bolted down a step further out, so that they lean against each other.
            let far = (CHAIN * CHAIN - to.2 * to.2).larger(0.).sqrt();
            let at = V(to.0, to.1, 0.) + turn.go(V(s.0.signum(), 0., 0.)) * far;
            self.lay_piece(Figure::Mooring, at, gem_matter::yaw(0.));
            let l = self.lost.last_mut().expect("just laid");
            l.rests = true;
            if let Some(q) = &mut l.shard { q.tie = Some(Tie { on, hook, ..Tie::from(at, to) }); }
            l.links(at, to);
        }
        on
    }
    /// All of a figure as a piece, with the foot of its blueprint at a place.
    pub(crate) fn lay_piece(&mut self, f: Figure, foot: V, turn: gem_matter::R) -> u32 {
        let (mut parts, mut b) = (vec![], Body::of(f, true, 0));
        pose(f, Act::Idle, 0., &mut parts);
        for q in &mut parts { *q = Part { at: foot + turn.go(q.at), turn: turn.then(q.turn) }; }
        let all: Vec<usize> = (0..b.skin.len()).filter(|i| b.skin[*i].held).collect();
        let k = self.cast(f, &mut b, &parts, turn, &all, V::default(), V::default(), 0).expect("more than a crumb");
        self.lost[k].id
    }
    /// What held it holds it no longer.
    pub(crate) fn unmoored(&mut self, id: u32) { for l in self.lost.iter_mut().filter(|l| l.id == id) { sets_off(l); } }

    /// Every chain pulls at what it holds, and gives if that is more than it bears.
    pub(crate) fn chains_step(&mut self, lost: &mut Vec<Lost>) {
        // Nearly always there is nothing of the kind.
        if !lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| s.tie.is_some() || s.moored > 0 || s.falls < 1.)) { return; }
        self.shards_laden(lost);
        for s in lost.iter_mut().filter_map(|l| l.shard.as_mut()) { s.moored = 0; }
        // Which gives, and in which row if it is of itself.
        let mut snap: Vec<(u32, Option<u8>)> = vec![];
        for c in 0..lost.len() {
            let Some(mut tie) = lost[c].shard.as_ref().and_then(|s| s.tie) else { continue };
            let Some((k, hook)) = holds_on(lost, &tie, c) else { snap.push((lost[c].id, None)); continue };
            // Asked at once when it is made fast to something else, and else now and then: iron takes its time to get hot.
            let new = (tie.on, tie.hook) != (lost[k].id, hook);
            (tie.on, tie.hook) = (lost[k].id, hook);
            let l = &mut lost[k];
            if new { sets_off(l); }
            // Both heights are over the ground under each of them: they are brought together here.
            let up = V(0., 0., self.floor.ground_at(l.at.0, l.at.1) - self.floor.ground_at(tie.at.0, tie.at.1));
            let (p, id) = (place(l, hook), l.id);
            let far = p + up - tie.at;
            let (n, over) = (far.norm(), far.len() - CHAIN);
            let still = l.rests;
            if let Some(s) = &mut l.shard {
                s.moored += 1;
                if !still {
                    let mut pull = 0.;
                    if over > 0. {
                        let r = p - l.at;
                        let give = 1. / (1. + n.dot(s.turns(r.cross(n)).cross(r)));
                        // It stands against what will pull at it in this step too, or it would lie a little further out each time.
                        let v = l.v + l.spin.cross(r) + V(0., 0., -crate::shards::G * s.falls * DT);
                        let j = (v.dot(n) + over * TAUT / DT).clamp(0., JERK) * give;
                        (l.v, l.spin) = (l.v - n * j, l.spin - s.turns(r.cross(n * j)));
                        pull = j * s.mass / (crate::shards::G * DT);
                    }
                    let k = SWAYS.power_of(DT);
                    (l.v, l.spin) = (l.v * k, l.spin * k);
                    tie.pull += (pull - tie.pull) * SOON;
                }
            }
            tie.end = tie.at + n * far.len().smaller(CHAIN);
            if self.sim.beat % 8 == c as u32 % 8 {
                let (most, row) = bears(&lost[c].body);
                tie.asked = tie.pull / most.larger(1.);
                if tie.asked > 1. { snap.push((lost[c].id, Some(row))); }
            }
            let l = &mut lost[c];
            (l.t, l.rests) = (0., true);
            if !still || new { l.links(tie.at, tie.end); }
            if let Some(s) = &mut l.shard { s.tie = Some(tie); }
            debug_assert_ne!(id, l.id);
        }
        for (id, row) in snap {
            let Some(k) = lost.iter().position(|l| l.id == id) else { continue };
            let mut l = lost.swap_remove(k);
            let Some(tie) = l.shard.as_mut().and_then(|s| s.tie.take()) else { continue };
            for l in lost.iter_mut().filter(|l| l.id == tie.on) { sets_off(l); }
            // Where it is thinnest it goes.
            if row.is_some() { self.events.push(Event { kind: Ev::Chip, x: l.at.0, y: l.at.1, h: l.at.2, n: l.figure as usize as f32, cells: 260, mob: None }); self.noise(l.at.0, l.at.1, crate::tuning::noise::HIT, false); }
            self.shard_gives(l, |i| Some(rows().0[i]) == row);
        }
    }
}

/// What lay still does not any more.
fn sets_off(l: &mut Lost) { (l.rests, l.t) = (false, 0.); if let Some(s) = &mut l.shard { s.wakes(); } }
/// Where a grain of a piece is.
fn place(l: &Lost, i: u32) -> V { let s = &plan(l.figure).slots[i as usize]; l.parts[s.part as usize].put(s.at) }
/// The held grain of a piece nearest to a place, if there is one so near.
fn nearest(l: &Lost, at: V, most: f32) -> Option<(u32, f32)> {
    let p = plan(l.figure);
    l.body.skin.iter().zip(&p.slots).enumerate().filter(|(_, (s, o))| s.held && !o.core).map(|(i, (_, o))| (i as u32, (l.parts[o.part as usize].put(o.at) - at).len())).filter(|d| d.1 < most).min_by(|a, b| a.1.against(&b.1))
}
/// Which piece a chain holds now, and by which grain: the one it did, or whatever is left hard by it.
fn holds_on(lost: &[Lost], t: &Tie, chain: usize) -> Option<(usize, u32)> {
    if let Some(k) = lost.iter().position(|l| l.id == t.on && l.body.skin.get(t.hook as usize).is_some_and(|s| s.held)) { return Some((k, t.hook)); }
    // It may be part of another piece now, or gone.
    let end = t.end;
    lost.iter().enumerate().filter(|(k, l)| *k != chain && l.shard.as_ref().is_some_and(|s| s.tie.is_none()) && (l.at - end).len() < 1.6).filter_map(|(k, l)| nearest(l, end, HOLDS_ON).map(|n| (k, n))).min_by(|a, b| a.1.1.against(&b.1.1)).map(|(k, n)| (k, n.0))
}

impl World {
    /// Hang a whole load from an overhead bolt. Keeping the tie on a real grain lets cutting the load itself release it.
    pub(crate) fn suspend(&mut self, f: Figure, x: f32, y: f32) {
        let roof = self.floor.ceil_at(x, y) - self.floor.ground_at(x, y);
        let turn = gem_matter::yaw(0.);
        let top = plan(f).slots.iter().map(|s| s.at.2).fold(0., Alike::larger);
        let on = self.lay_piece(f, V(x, y, (roof - CHAIN - top).larger(GRAIN)), turn);
        let l = self.lost.last().expect("the load");
        let at = V(x, y, roof);
        let Some((hook, _)) = nearest(l, at, f32::MAX) else { return };
        let end = place(l, hook);
        if let Some(s) = self.lost.last_mut().and_then(|l| l.shard.as_mut()) { s.moored = 1; }
        self.lay_piece(Figure::Mooring, at, turn);
        let l = self.lost.last_mut().expect("the chain");
        l.rests = true;
        if let Some(q) = &mut l.shard { q.tie = Some(Tie { on, hook, ..Tie::from(at, end) }); }
        l.links(at, end);
    }
}
