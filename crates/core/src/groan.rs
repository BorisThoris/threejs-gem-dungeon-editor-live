//! What has not long to stand says so. Walls that have been struck, furniture and doors with too much gone from them, and ice
//! on its way to water all go by one rule: how much of what would bring it down has been done to it already. The more, the
//! more often it creaks, with a little of itself coming down each time.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Grain;
use crate::state::*;
use crate::tuning::{building::{DOOR_STANDS, WALL_STANDS}, senses::*};
use gem_matter::{Act, Figure, Stuff, V, plan, pose};
use std::sync::OnceLock;

/// Something under strain: who it is, for its own time to creak in; where, how high its dust comes from, what it is made of,
/// and how far gone it is, 0 to 1. What `stands` has much to bear and bears it: it gets used to that.
#[derive(Clone, Copy, Debug)]
pub struct Strain { pub who: u32, pub x: f32, pub y: f32, pub h: f32, pub stuff: Stuff, pub gone: f32, pub stands: bool }

/// What a pile of stuffs sounds and crumbles like: the most of it, but what is hard counts for more than what is hung on it.
pub(crate) fn loudest(of: impl Iterator<Item = Stuff>) -> Option<Stuff> {
    let mut n = [0f32; Stuff::ALL.len()];
    for s in of { n[s as usize] += 0.1 + s.ring().hard; }
    Stuff::ALL.into_iter().filter(|s| n[*s as usize] > 0.).max_by(|a, b| n[*a as usize].against(&n[*b as usize]))
}
/// What a figure is, for the ear, before anything has happened to it.
pub fn mostly(f: Figure) -> Stuff {
    static ALL: [OnceLock<Stuff>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || loudest(plan(f).slots.iter().map(|s| s.stuff)).unwrap_or(Stuff::Stone);
    match gem_matter::sheet::of(f) { Some(s) => *s.keep(3, make), None => *ALL[f as usize].get_or_init(make) }
}
/// Whether there is room inside: walls all the way round, and not hewn out of one piece.
pub fn hollow(f: Figure) -> bool {
    static ALL: [OnceLock<bool>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        if mostly(f) == Stuff::Stone { return false; }
        let (p, mut parts) = (plan(f), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        let at: Vec<V> = p.slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect();
        let top = at.iter().map(|v| v.2).fold(0., Alike::larger);
        // At a third, a half and two thirds of its height there is something every way round, well away from the middle.
        let walled = |h: f32| {
            let mut round = 0u32;
            for v in at.iter().filter(|v| (v.2 - top * h).abs() < 0.04 && v.0.hypotenuse(v.1) > 0.2) { round |= 1 << ((v.1.arctangent2(v.0) / std::f32::consts::TAU + 0.5) * 23.99) as u32; }
            round.count_ones() >= 22
        };
        top > 0.3 && [0.33, 0.5, 0.67].into_iter().all(walled)
    };
    match gem_matter::sheet::of(f) { Some(s) => *s.keep(4, make), None => *ALL[f as usize].get_or_init(make) }
}
/// How far something is on its way from whole to down, if it comes down with `stands` of it left.
fn gone(left: u32, of: usize, stands: f32) -> f32 { ((1. - left as f32 / of.max(1) as f32) / (1. - stands)).clamp(0., 1.) }

impl World {
    /// What a wall is faced with on the side the player is on.
    fn faced_with(&self, x: f32, y: f32) -> Stuff {
        let (dx, dy) = (self.player.x - x, self.player.y - y);
        let d = dx.hypotenuse(dy).larger(0.1);
        self.floor.faced(self.floor.idx(x + dx / d * 0.62, y + dy / d * 0.62))
    }
    /// Everything near the player that is under strain. Whatever new can be worn out goes in here.
    fn strains(&self) -> Vec<Strain> {
        let (px, py) = (self.player.x, self.player.y);
        let near = |x: f32, y: f32| (x - px).hypotenuse(y - py) < GROAN_HEARD;
        let mut out = vec![];
        for w in &self.building.weak { out.push(Strain { who: (w.y * 509 + w.x) as u32, x: w.x as f32 + 0.5, y: w.y as f32 + 0.5, h: 2.2, stuff: self.faced_with(w.x as f32 + 0.5, w.y as f32 + 0.5), gone: 1. - w.left / WALL_STANDS, stands: false }); }
        for p in &self.props {
            let t = &self.floor.things[p.thing];
            let Some((f, _)) = crate::props::stance(t).filter(|_| !t.gone) else { continue };
            out.push(Strain { who: 0x1000 + p.thing as u32, x: t.x, y: t.y, h: (plan(f).size.1 * 0.8 - p.sunk).larger(0.1), stuff: mostly(f), gone: p.strain.clamp(0., 1.), stands: false });
        }
        // A roof that has more to bear than it was built for, where that is most; and whatever else it has come to rest on.
        for f in self.building.frames.iter().filter(|f| !f.bays.is_empty()) {
            for p in &f.posts {
                let t = &self.floor.things[p.thing];
                if let Some((fig, _)) = crate::props::stance(t) { out.push(Strain { who: 0x1000 + p.thing as u32, x: t.x, y: t.y, h: plan(fig).size.1 * 0.8, stuff: mostly(fig), gone: f.asked(p).clamp(0., 1.), stands: f.asked(p) < 1. }); }
            }
            let Some(b) = f.bays.iter().max_by(|a, b| a.share().against(&b.share())) else { continue };
            let (x, y) = ((b.tile % self.floor.w as usize) as f32 + 0.5, (b.tile / self.floor.w as usize) as f32 + 0.5);
            out.push(Strain { who: 0x5000 + f.room as u32, x, y, h: self.floor.ceil[b.tile] - 0.1, stuff: self.floor.faced(b.tile), gone: b.share().clamp(0., 1.), stands: b.share() < 1. });
        }
        for (n, gone) in self.walls_strained() {
            let w = &self.floor.walls.of[n];
            out.push(Strain { who: 0x1_0000 + (w.y * 509 + w.x) as u32, x: w.x as f32 + 0.5, y: w.y as f32 + 0.5, h: 2.2, stuff: w.of, gone, stands: gone < 1. });
        }
        for l in &self.building.leaves {
            let d = &self.floor.doors[l.door];
            let (x, y) = d.center();
            if d.open == 0. { out.push(Strain { who: 0x2000 + l.door as u32, x, y, h: 1.8, stuff: mostly(crate::doors::figure(&self.floor, d)), gone: gone(l.body.left, l.body.skin.len(), DOOR_STANDS), stands: false }); }
        }
        // What stands and is not alive in the way of a beast, a machine or a thing of crystal, runs out of true.
        for m in self.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead && !m.legged() && !m.body.skin.is_empty()) {
            let of = mostly(m.figure());
            if of.ring().hard >= 0.9 { out.push(Strain { who: 0x4000 + m.id, x: m.x, y: m.y, h: m.h + plan(m.figure()).size.1 * 0.6, stuff: of, gone: gone(m.body.left, m.body.skin.len(), 0.3), stands: false }); }
        }
        // Of a sheet of ice only the piece nearest by, and only once it has begun to go.
        let thaws = |c: &&crate::wet::Cell| c.stuff.row().warmth.melts.is_some_and(|m| c.warm > m.0 - 8.);
        let far = |c: &crate::wet::Cell| { let p = self.pools.spot(c.at); (p.0 - px).hypotenuse(p.1 - py) };
        if let Some(c) = self.pools.cells.iter().filter(thaws).min_by(|a, b| far(a).against(&far(b)).then(a.at.cmp(&b.at))) {
            let (x, y) = self.pools.spot(c.at);
            let at = c.stuff.row().warmth.melts.map_or(0., |m| m.0);
            out.push(Strain { who: 0x3000, x, y, h: 0., stuff: c.stuff, gone: (1. + (c.warm - at) / 8.).clamp(0., 1.), stands: false });
        }
        out.retain(|s| s.gone >= GROANS_FROM && near(s.x, s.y));
        out
    }

    /// How far gone what stands here is, 0 to 1.
    pub fn worn_at(&self, x: f32, y: f32) -> f32 { self.strains().iter().filter(|s| (s.x - x).hypotenuse(s.y - y) < 1.).map(|s| s.gone).fold(0., Alike::larger) }

    pub(crate) fn groan_step(&mut self) {
        if !self.sim.beat.is_multiple_of(GROAN_EVERY) { return; }
        for s in self.strains() {
            // What bears its load complains once and then more and more slowly, gives a last crack, and is still until there is
            // more to bear. What is on its way down never is.
            let mut slower = 1.;
            if s.stands {
                let dt = GROAN_EVERY as f32 / 60.;
                let k = self.sim.used.iter().position(|u| u.0 == s.who).unwrap_or_else(|| { if self.sim.used.len() >= USED_MOST { self.sim.used.remove(0); } self.sim.used.push((s.who, 0., 0.)); self.sim.used.len() - 1 });
                let u = &mut self.sim.used[k];
                if s.gone > u.1 + STIRS { (u.1, u.2) = (s.gone, 0.); self.groans(&s, 0.); continue; }
                if u.2 >= QUIETS { continue; }
                u.2 += dt;
                if u.2 >= QUIETS { self.events.push(Event { kind: Ev::Chip, x: s.x, y: s.y, h: s.h, n: Figure::Block as usize as f32, cells: 40, mob: None }); self.rain(s.x, s.y, 0.4, s.h.larger(0.1), 3); continue; }
                slower += 2. * u.2 / QUIETS;
            }
            // Each has a time of its own, and it runs faster the further gone it is.
            let k = (s.gone - GROANS_FROM) / (1. - GROANS_FROM);
            let apart = GROAN_APART.0 + (GROAN_APART.1 - GROAN_APART.0) * k;
            let steps = ((apart * slower * 60.) as u32 / GROAN_EVERY).max(1);
            if !(self.sim.beat / GROAN_EVERY).wrapping_add(s.who.wrapping_mul(0x9e37_79b1) >> 20).is_multiple_of(steps) { continue; }
            self.groans(&s, k);
        }
    }
    /// Once, with a little of it coming down.
    fn groans(&mut self, s: &Strain, k: f32) {
        self.events.push(Event { kind: Ev::Groan, x: s.x, y: s.y, h: s.h, n: s.stuff as usize as f32 + s.gone.smaller(0.99), cells: 0, mob: None });
        if s.h <= 0. { return; }
        // Out of the side that can be seen.
        self.turns_to(s.x, s.y);
        let (dx, dy) = (self.player.x - s.x, self.player.y - s.y);
        let d = dx.hypotenuse(dy).larger(0.1);
        for i in 0..1 + (4. * k) as u32 {
            let a = (self.sim.beat.wrapping_add(i * 977 + s.who).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. - 0.5;
            let (x, y) = (s.x + dx / d * 0.62 - dy / d * a * 0.7, s.y + dy / d * 0.62 + dx / d * a * 0.7);
            if self.floor.tile(x, y).open() { self.free(Grain::dust(x, y, s.h * (0.8 + 0.3 * a), (dx / d * 0.2, dy / d * 0.2, 0.), s.stuff, crumb(s.stuff))); }
        }
    }
}
/// The colour of dust of a stuff.
pub fn crumb(s: Stuff) -> [u8; 3] { match s.ring().timbre { gem_matter::ring::Timbre::Wood => [122, 84, 48], gem_matter::ring::Timbre::Iron => [104, 72, 58], gem_matter::ring::Timbre::Bone => [168, 156, 128], _ => [118, 108, 100] } }

#[cfg(test)]
mod tests {
    use super::*;
    fn groans(w: &mut World, s: f32) -> Vec<Event> { let mut out = vec![]; for _ in 0..(s * 60.) as usize { w.events.clear(); w.step(&Input::default()); out.extend(w.events.iter().filter(|e| e.kind == Ev::Groan)); } out }

    #[test]
    fn a_wall_says_how_long_it_has() {
        let mut w = World::lab_weak(3);
        assert!(groans(&mut w, 20.).is_empty(), "one that nobody has touched keeps still");
        let hurt = |w: &mut World, left: f32| for k in &mut w.building.weak { k.left = left * WALL_STANDS; };
        hurt(&mut w, 0.6);
        let some = groans(&mut w, 30.);
        hurt(&mut w, 0.1);
        let many = groans(&mut w, 30.);
        assert!(!some.is_empty() && many.len() > some.len() * 2, "{} {}", some.len(), many.len());
        assert!(many.iter().all(|e| e.n.fract() > 0.8));
        // A board creaks, and stone or dressed brick grinds. Check the actual face of each wall.
        let mut both = [false; 2];
        let mut checked = Vec::new();
        for seed in gem_asked::seeds(40) {
            let mut w = World::lab_weak(seed);
            hurt(&mut w, 0.1);
            w.building.weak.truncate(1);
            let k = w.building.weak[0];
            let (x, y) = (k.x as f32 + 0.5, k.y as f32 + 0.5);
            let material = w.floor.faced(w.floor.idx(x + (w.player.x - x).clamp(-1., 1.), y + (w.player.y - y).clamp(-1., 1.)));
            both[(material == Stuff::Wood) as usize] = true;
            if checked.contains(&material) { continue; }
            checked.push(material);
            let said = groans(&mut w, 10.);
            assert!(!said.is_empty() && said.iter().all(|e| e.n as usize == material as usize), "seed {seed}: {material:?} at {x},{y}");
        }
        if gem_asked::all("how many there are of all the seeds") { assert_eq!(both, [true; 2], "wood and another wall material were heard"); }
    }

    #[test]
    fn furniture_creaks_as_it_goes_and_drops_a_little_of_itself() {
        let mut w = World::lab(5);
        let i = (0..w.floor.things.len()).find(|i| crate::props::stance(&w.floor.things[*i]).is_some_and(|s| s.0 == Figure::Barrel)).expect("a barrel in the lab");
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        (w.player.x, w.player.y) = (x, y + 1.5);
        w.props.push(crate::props::Prop::new(i, Figure::Barrel, None));
        assert!(groans(&mut w, 10.).is_empty() && w.worn_at(x, y) < 0.05);
        let p = w.props.iter_mut().find(|p| p.thing == i).unwrap();
        p.strain = 0.9;
        assert!(w.worn_at(x, y) > 0.8);
        let (n, said) = (w.grains.len(), groans(&mut w, 10.));
        assert!(said.len() > 2 && said.iter().all(|e| e.n as usize == Stuff::Wood as usize) && w.grains.len() > n);
    }

    #[test]
    fn what_a_thing_is_made_of_is_asked_of_its_blueprint() {
        assert!(hollow(Figure::Barrel) && hollow(Figure::Crate) && !hollow(Figure::Pillar) && !hollow(Figure::Table));
        assert_eq!((mostly(Figure::Barrel), mostly(Figure::Pillar), mostly(Figure::Grate)), (Stuff::Wood, Stuff::Stone, Stuff::Iron));
    }
}
