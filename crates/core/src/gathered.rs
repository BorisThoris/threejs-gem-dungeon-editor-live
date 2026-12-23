//! Sunlight, gathered. What is clear lets it through and draws it together, and what is bright and smooth throws it on; where
//! it comes together it is as warm as there is much of it. That is all the rule there is, for a crystal, a lump of ice and a
//! gold plate alike, and for whatever lies in the spot: `heat` and the fires do the rest. It is seen before it does
//! anything: the spot first, then smoke, then a flame. Under a roof there is no sun, and nothing is asked.

use crate::blame::Spark;
use crate::state::*;
use crate::tuning::{DT, gathered::*};
use gem_matter::{Figure, Part, V, plan, pose};

/// Light on its way from what gathers it to where it falls, both as high as the land is high.
#[derive(Clone, Copy, Debug)]
pub struct Beam { pub from: V, pub to: V, /// 0 to 1.
    pub much: f32, /// It falls on the ground, and not on a wall.
    pub down: bool }
/// Where it has lain, how high over the ground, and for how long: seconds, of as much as there can be.
#[derive(Clone, Copy, Debug)]
struct Spot { x: f32, y: f32, lay: f32, much: f32 }
#[derive(Clone, Default, Debug)]
pub struct Gathered { pub beams: Vec<Beam>, spots: Vec<Spot>, turn: u32 }

/// How much of a figure as it was made gathers light: most have nothing of the kind, and are not asked again.
fn can(f: Figure) -> bool {
    static ALL: [std::sync::OnceLock<bool>; Figure::ALL.len()] = [const { std::sync::OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| plan(f).slots.iter().filter(|s| s.stuff.gathers() != 0.).count() >= FEW)
}

impl World {
    /// Where a line first meets the land, no further off than `far`: the place, and whether that is the ground.
    fn meets_land(&self, from: V, way: V, far: f32) -> Option<(V, bool)> {
        const STEP: f32 = 0.08;
        let f = &self.floor;
        (1..(far / STEP) as i32).map(|k| from + way * (k as f32 * STEP)).find_map(|p| {
            if p.0 < 0. || p.1 < 0. || p.0 >= f.w as f32 || p.1 >= f.h as f32 { return None; }
            let i = f.idx(p.0, p.1);
            // A wall is as high as its ceiling says; and under a roof the sun does not come.
            if !f.tiles[i].open() { return (p.2 < f.ceil[i]).then_some((p, false)); }
            if p.2 <= f.ground[i] { return Some((V(p.0, p.1, f.ground[i]), true)); }
            (f.ceil[i] < crate::land::SKY && p.2 >= f.ceil[i]).then_some((p, false))
        })
    }
    /// What a body does with the light that comes `down` on it, and where. `g`: how high its ground is.
    fn gathers_light(&self, f: Figure, b: &crate::ether::Body, parts: &[Part], g: f32, sun: V, much: f32) -> Option<Beam> {
        let (mut n, mut mid, mut face) = ([0f32; 2], [V::default(); 2], V::default());
        for (s, o) in b.skin.iter().zip(&plan(f).slots).filter(|(s, o)| s.held && !o.core) {
            let k = s.stuff.gathers();
            if k == 0. { continue; }
            let part = &parts[o.part as usize];
            let at = part.put(o.at);
            if k > 0. { n[0] += k; mid[0] = mid[0] + at * k; continue; }
            // Only what the sun is on throws it back.
            let out = part.face(o.normal);
            let on = out.dot(sun);
            if on > 0.2 { n[1] += -k * on; mid[1] = mid[1] + at * (-k * on); face = face + out * (-k * on); }
        }
        let through = n[0] >= n[1];
        let (n, mid) = if through { (n[0], mid[0]) } else { (n[1], mid[1]) };
        if n < FEW as f32 { return None; }
        let from = mid * (1. / n) + V(0., 0., g);
        if self.meets_land(from, sun, SHADED).is_some() { return None; }
        // Straight on, or as from a mirror that lies as all of its faces do together. Faces every way are no mirror.
        let (way, true_) = if through { (-sun, 1.) } else { let e = face.norm(); (e * (2. * e.dot(sun)) - sun, (face.len() / n * 1.2 - 0.4).clamp(0., 1.)) };
        let (to, down) = self.meets_land(from, way, REACH)?;
        // It comes together at some way off, and before and after that it is spread out.
        let off = ((to - from).len() - FOCUS) / DEEP;
        let much = much * (n / ENOUGH).min(1.) * true_ / (1. + off * off);
        (much > FAINT).then_some(Beam { from, to, much, down })
    }

    pub(crate) fn gathered_step(&mut self) {
        // Only in the lab, for as long as nobody has decided that it is so everywhere.
        if !(LAW || self.sim.lab) || !self.sky.on { return; }
        self.gathered.turn += 1;
        if self.gathered.turn < EVERY { return; }
        self.gathered.turn = 0;
        let secs = EVERY as f32 * DT;
        let mut all = std::mem::take(&mut self.gathered);
        all.beams.clear();
        let sun = self.sky.sun();
        if sun.much > FAINT {
            let way = V(sun.to.0, sun.to.1, sun.to.2).norm();
            let far = |x: f32, y: f32| (x - self.player.x).hypot(y - self.player.y);
            // The nearest few of them, always in the same order.
            let mut near: Vec<(f32, bool, usize)> = self.lost.iter().enumerate().filter(|(_, l)| can(l.figure)).map(|(k, l)| (far(l.at.0, l.at.1), true, k))
                .chain(self.props.iter().enumerate().filter_map(|(k, p)| { let t = &self.floor.things[p.thing]; (!t.gone && can(crate::props::stance(t)?.0)).then(|| (far(t.x, t.y), false, k)) })).filter(|c| c.0 < NEAR).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
            let mut parts = vec![];
            for (_, loose, k) in near.into_iter().take(MOST) {
                let beam = if loose { let l = &self.lost[k]; self.gathers_light(l.figure, &l.body, &l.parts, self.floor.ground_at(l.at.0, l.at.1), way, sun.much) } else {
                    let (p, t) = (&self.props[k], &self.floor.things[self.props[k].thing]);
                    let Some((f, face)) = crate::props::stance(t) else { continue };
                    pose(f, gem_matter::Act::Idle, 0., &mut parts);
                    let turn = gem_matter::yaw(face);
                    for q in &mut parts { *q = Part { at: V(t.x, t.y, 0.) + turn.go(q.at), turn: turn.then(q.turn) }; }
                    self.gathers_light(f, &p.body, &parts, self.floor.ground_at(t.x, t.y), way, sun.much)
                };
                all.beams.extend(beam);
            }
        }
        // It has to lie where it is: what has moved on begins again.
        for s in &mut all.spots { s.much = 0.; }
        for b in all.beams.iter().filter(|b| b.down) {
            match all.spots.iter_mut().find(|s| (s.x - b.to.0).hypot(s.y - b.to.1) < WIDE) {
                Some(s) => { s.much = (s.much + b.much).min(1.); let k = 0.1; (s.x, s.y) = (s.x + (b.to.0 - s.x) * k, s.y + (b.to.1 - s.y) * k); }
                None => all.spots.push(Spot { x: b.to.0, y: b.to.1, lay: 0., much: b.much }),
            }
        }
        for s in &mut all.spots { s.lay = if s.much > 0. { (s.lay + s.much * secs).min(LIGHTS * 2.) } else { s.lay - COOLS * secs }; }
        all.spots.retain(|s| s.lay > 0.);
        let lit: Vec<Spot> = all.spots.iter().filter(|s| s.much > 0.).copied().collect();
        self.gathered = all;
        for s in lit {
            if s.lay > LIGHTS { self.touch_off(s.x, s.y, Spark::Stray); self.ignite_by(s.x, s.y, 0., Spark::Stray); }
            if s.lay > SMOULDERS { self.chars(s.x, s.y, WIDE, 12.); }
        }
    }
    /// How much warmer it is here for gathered light, in degrees.
    pub(crate) fn gathered_warms(&self, x: f32, y: f32) -> f32 {
        self.gathered.spots.iter().filter(|s| s.much > 0.).map(|s| { let d = (s.x - x).hypot(s.y - y) / WIDE; s.much * WARMS / (1. + d * d * d * d) }).fold(0., f32::max)
    }
    /// It has lain here long enough to be as good as a flame to whatever is in it.
    pub(crate) fn gathered_sears(&self, x: f32, y: f32) -> bool { self.gathered.spots.iter().any(|s| s.lay > LIGHTS && s.much > 0. && (s.x - x).hypot(s.y - y) < WIDE) }
    /// Where it smokes, and how much: on its way to a flame if there is anything there to burn.
    pub fn gathered_smokes(&self) -> impl Iterator<Item = (f32, f32, f32)> + '_ {
        self.gathered.spots.iter().filter(|s| s.much > 0. && s.lay > SMOULDERS && (self.fuel_on(s.x as i32, s.y as i32) > 0. || self.green_fuel(s.x as i32, s.y as i32) > 0. || self.growth_fuel(s.x as i32, s.y as i32) > 0.)).map(|s| (s.x, s.y, ((s.lay - SMOULDERS) / (LIGHTS - SMOULDERS)).min(1.)))
    }
}
