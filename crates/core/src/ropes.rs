//! The rope a lamp hangs by, or a blade is held up by. It goes from the lamp along under the roof to the wall, and down that to a cleat, and it holds for as long
//! as it is whole from one end to the other: wherever it is cut, the lamp comes down. Somebody may also let it go at the cleat, by hand,
//! or a plate may, at the other end of a chain (`machines`). What rests on it is in `support`.
//!
//! Of a length of rope: `n` is its lamp, `t` how high over the ground it is, `v` 1 if it goes up and not along, and 2 if it is the short one before the wall. Of a cleat: `on` when
//! nothing is made fast to it any more.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::map::*;
use crate::state::*;
use crate::support::{Load, On, Rest};
use crate::tuning::{EYE_H, ropes::*};
use gem_matter::{Figure, GRAIN, V, plan};

pub fn figure(t: &Thing) -> Figure { match t.v { 1 => Figure::RopeUp, 2 => Figure::RopeShort, _ => Figure::Rope } }
/// Whether something is a length of rope.
pub(crate) fn is_rope(f: Figure) -> bool { matches!(f, Figure::Rope | Figure::RopeUp | Figure::RopeShort) }
/// Which row of the rope in it each place of a figure is in. None for what is no rope.
fn rows(f: Figure) -> &'static [Option<u8>] {
    static ALL: [std::sync::OnceLock<Vec<Option<u8>>>; 4] = [const { std::sync::OnceLock::new() }; 4];
    ALL[match f { Figure::Rope => 0, Figure::RopeUp => 1, Figure::RopeShort => 2, _ => 3 }].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        plan(f).slots.iter().map(|s| {
            let q = parts[s.part as usize].put(s.at);
            let along = match f { Figure::Rope | Figure::RopeShort => q.1 + 0.6, Figure::RopeUp => q.2 + 0.6, _ => q.2 - OVER_CLEAT };
            (along > 0.).then_some((along / GRAIN) as u8)
        }).collect()
    })
}
/// Whether the rope in this still goes from one end of it to the other.
pub(crate) fn whole(f: Figure, b: &Body) -> bool {
    let (mut left, mut all) = ([false; 256], [false; 256]);
    for (s, r) in b.skin.iter().zip(rows(f)) { if let Some(r) = r { all[*r as usize] = true; left[*r as usize] |= s.held; } }
    left == all
}

/// What a rope can hold, and still does.
fn held(t: &Thing) -> bool { !t.gone && (t.kind == ThingKind::Lamp || t.kind == ThingKind::Pendulum && t.state == crate::pendulums::UP || t.kind == ThingKind::Grate && t.state == 0) }

impl World {
    /// The rope of every lamp that hangs without one.
    pub(crate) fn ropes_lay(&mut self) { for c in 0..self.floor.things.len() { self.rope_lay(c, None); } }
    /// The rope from a cleat to a place high up in a wall, where it goes in to what it holds.
    pub(crate) fn rope_from(&mut self, cleat: usize, over: (f32, f32)) { self.rope_lay(cleat, Some(over)); }
    fn rope_lay(&mut self, c: usize, over: Option<(f32, f32)>) {
        let t = &self.floor.things[c];
        if t.kind != ThingKind::Cleat || t.gone || t.on { return; }
        let (lamp, foot, face) = (t.n as usize, (t.x, t.y), t.face);
        let f = &self.floor;
        let Some(l) = f.things.get(lamp).filter(|l| held(l)) else { return };
        if f.things.iter().any(|r| r.kind == ThingKind::Rope && r.n == lamp as i32) { return; }
        // A blade is held by its end, and that is lower than a lamp's ring.
        let blade = l.kind == ThingKind::Pendulum;
        let (from, room, roof) = (if let Some(p) = over { p } else if blade { let e = crate::pendulums::edge(l); (e.0, e.1) } else { (l.x, l.y) }, l.room, if over.is_some() { f.ceil_at(foot.0, foot.1) } else if blade { f.ceil_at(l.x, l.y) } else { l.t });
        // It comes down the wall as far out as the cleat has it.
        let to = (foot.0 + face.cosine() * OUT, foot.1 + face.sine() * OUT);
        // Over the middle of the tile before it, or it would go through the corner of a wall beside it.
        let knee = (foot.0.floor() + 0.5, foot.1.floor() + 0.5);
        let (dx, dy) = (knee.0 - from.0, knee.1 - from.1);
        let far = dx.hypotenuse(dy);
        let n = far.ceil().larger(1.);
        let at = |k: f32| (from.0 + dx * k, from.1 + dy * k);
        // Straight, and so as high as the lowest roof on its way lets it be.
        let floor = f.ground_at(to.0, to.1);
        let high = (0..=(n as i32 * 4)).map(|k| at(k as f32 / (n * 4.))).map(|p| f.ceil_at(p.0, p.1)).fold(roof, Alike::smaller) - UNDER_ROOF;
        let high = high.larger(floor + CLEAT_TOP);
        for k in 0..n as i32 {
            let p = at((k as f32 + 0.5) / n);
            let ground = self.floor.ground_at(p.0, p.1);
            let t = self.floor.add_thing(ThingKind::Rope, p.0, p.1, room);
            (t.n, t.t, t.face, t.v) = (lamp as i32, high - ground, dy.arctangent2(dx), 0);
        }
        let last = ((knee.0 + to.0) * 0.5, (knee.1 + to.1) * 0.5);
        let ground = self.floor.ground_at(last.0, last.1);
        let t = self.floor.add_thing(ThingKind::Rope, last.0, last.1, room);
        (t.n, t.t, t.face, t.v) = (lamp as i32, high - ground, face, 2);
        if blade { let ground = self.floor.ground_at(from.0, from.1); let t = self.floor.add_thing(ThingKind::Rope, from.0, from.1, room); (t.n, t.t, t.face, t.v) = (lamp as i32, high - ground - 0.5, 0., 1); }
        // From where the cleat's own rope ends, if the roof is higher than that.
        let up = high - floor - CLEAT_TOP;
        for k in 0..up.ceil() as i32 {
            let t = self.floor.add_thing(ThingKind::Rope, to.0, to.1, room);
            (t.n, t.t, t.face, t.v) = (lamp as i32, high - floor - 0.5 - k as f32 * ((up - 1.).larger(0.) / (up.ceil() - 1.).larger(1.)), face, 1);
        }
        for r in self.floor.things.iter().filter(|r| r.kind == ThingKind::Rope && r.n == lamp as i32) { self.building.rests.push(Rest { load: Load::Hangs(lamp), on: On::Thing(r.id) }); }
    }
    /// What is left of it, once the lamp is down.
    pub(crate) fn rope_falls(&mut self, lamp: usize) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.n != lamp as i32 || t.gone { continue; }
            match t.kind {
                ThingKind::Rope => { self.floor.things[i].gone = true; self.falls_apart(i, None); self.props.retain(|p| p.thing != i); }
                ThingKind::Cleat => self.cleat_bare(i),
                _ => {}
            }
        }
        self.sim.dirty = true;
    }
    fn cleat_bare(&mut self, i: usize) { if !std::mem::replace(&mut self.floor.things[i].on, true) { self.props.retain(|p| p.thing != i); self.sim.dirty = true; } }
    /// The lamp that is made fast here, if it still hangs and is not coming down.
    pub(crate) fn lamp_on(&self, cleat: usize) -> Option<usize> {
        let t = self.floor.things.get(cleat).filter(|t| t.kind == ThingKind::Cleat && !t.gone && !t.on)?;
        let l = self.floor.things.get(t.n as usize).filter(|l| held(l))?;
        (!self.building.falls.iter().any(|f| f.load == Load::Hangs(l.id))).then_some(l.id)
    }
    /// The rope runs off its cleat, whoever or whatever did it.
    pub(crate) fn rope_goes(&mut self, cleat: usize) {
        let Some(lamp) = self.lamp_on(cleat) else { return };
        self.cleat_bare(cleat);
        self.support_gives(Rest { load: Load::Hangs(lamp), on: On::Thing(cleat) });
    }
    /// The length of rope that somebody looks at along `face`, and how far off it is. It hangs over everybody's head: whoever does not look up
    /// never touches it.
    pub(crate) fn rope_ahead(&self, face: f32, reach: f32, near: f32) -> Option<(usize, f32)> {
        let (x, y) = (self.player.x, self.player.y);
        self.rope_along(V(x, y, self.floor.ground_at(x, y) + EYE_H - 0.1), face, reach, near)
    }
    pub(crate) fn rope_along(&self, eye: V, face: f32, reach: f32, near: f32) -> Option<(usize, f32)> {
        let ((s, c), (up, flat)) = (face.sine_cosine(), self.sim.pitch.sine_cosine());
        let dir = V(c * flat, s * flat, up);
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Rope && !t.gone).filter_map(|t| {
            let mid = V(t.x, t.y, self.floor.ground_at(t.x, t.y) + t.t);
            let way = if t.v == 1 { V(0., 0., 1.) } else { V(t.face.cosine(), t.face.sine(), 0.) };
            // Where the line of sight and the rope come nearest to one another.
            let (w, b) = (eye - mid, dir.dot(way));
            let (d, e, det) = (dir.dot(w), way.dot(w), (1. - b * b).larger(1e-4));
            let half = if t.v == 2 { SHORT } else { 0.5 };
            let k = ((e - b * d) / det).clamp(-half, half);
            let far = (way * k - w).dot(dir);
            (far > 0. && far < reach && (eye + dir * far - (mid + way * k)).len() < near).then_some((t.id, far))
        }).min_by(|a, b| a.1.against(&b.1))
    }
    /// What a blast tears.
    pub(crate) fn ropes_blown(&mut self, x: f32, y: f32, r: f32) {
        let h = self.floor.ground_at(x, y);
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.kind == ThingKind::Rope && !t.gone && V(t.x - x, t.y - y, self.floor.ground_at(t.x, t.y) + t.t - h).len() < r { self.smash(i); }
        }
    }
}
