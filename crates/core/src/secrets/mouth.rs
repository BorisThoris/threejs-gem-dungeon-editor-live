//! A crack that drinks. What lies before it is swallowed grain for grain if the wall likes it, and pushed back whole if not;
//! for what it keeps it lets fall ether, until it has no more to give. It likes a quality and never a name, so whoever has
//! understood what one wants knows what else will do. It hums as that would ring, and what it refused lies at its foot.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::building::Chip;
use crate::ether::Mind;
use crate::tuning::mouth::*;

fn some(is: impl Fn(Stuff) -> bool) -> Vec<Stuff> { Stuff::ALL.into_iter().filter(|s| is(*s)).collect() }
/// What it is about a stuff that one likes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Likes { Burns, Hard, Rings }
impl Likes {
    pub const ALL: [Likes; 3] = [Likes::Burns, Likes::Hard, Likes::Rings];
    /// Read off the stuff's own rows. What runs is for hollows, and ether is what it pays in.
    pub fn takes(self, s: Stuff) -> bool {
        let r = s.row();
        r.flow.is_none() && s != Stuff::Ether && match self { Likes::Burns => r.tinder >= BURNS, Likes::Hard => r.edge >= HARD, Likes::Rings => s.ring().decay >= RINGS }
    }
    /// What it hums like: something that can be gathered and that it takes.
    fn like(self, rng: &mut Rng) -> Stuff { *rng.pick(&some(|s| s.hone().is_some() && self.takes(s))) }
    /// What lies before it: cheap dead stuff that it does not take, and that nobody gathers on the way there.
    fn refused(self, rng: &mut Rng) -> Stuff { *rng.pick(&some(|s| { let r = s.row(); !self.takes(s) && s.hone().is_none() && r.flow.is_none() && r.grows.is_none() && r.glow == 0 && r.edge <= 1. && r.warmth.comes <= gem_matter::bank::AIR })) }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mouth {
    pub seam: (i32, i32), pub out: (i32, i32), pub room: usize, pub likes: Likes, /// What it hums like: something it would take.
    pub like: Stuff,
    /// The ether it can still give; and how many grains it has had towards the next of it.
    pub purse: f32, pub had: u32,
    hums: f32, spat: f32,
}
crate::pack::pack_all!(Likes);
crate::pack::pack!(Mouth { seam, out, room, likes, like, purse, had, hums, spat });
impl Mouth {
    pub fn lip(&self) -> (f32, f32) { (self.seam.0 as f32 + 0.5 + self.out.0 as f32 * 0.6, self.seam.1 as f32 + 0.5 + self.out.1 as f32 * 0.6) }
}

impl World {
    /// After the hollows, by dice of its own: not every floor has one.
    pub(super) fn lay_mouth(&mut self, busy: &[usize]) {
        self.secrets.mouth = None;
        let mut rng = Rng::named(self.floor.seed, &format!("mouth{}", self.floor.depth));
        if !rng.chance(CHANCE) { return; }
        let mut all = faces(&self.floor, &self.building.weak, |k| matches!(k, RoomKind::Normal | RoomKind::Treasure));
        rng.shuffle(&mut all);
        let s = &self.secrets;
        let far = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().larger((a.1 - b.1).abs());
        // Where a stone turns weight aside nothing would stay lying before it.
        let aside = |room: usize| self.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Lode && t.room == room);
        let Some(a) = all.into_iter().find(|a| !busy.contains(&a.room) && !self.wondrous(a.room) && !aside(a.room) && s.hollows.iter().all(|h| far(h.seam, a.wall) >= APART)
            && s.seams.iter().all(|t| { let t = &self.floor.things[t.thing]; far((t.x.floor() as i32, t.y.floor() as i32), a.wall) > 2 })) else { return };
        let likes = *rng.pick(&Likes::ALL);
        let m = Mouth { seam: a.wall, out: a.out, room: a.room, likes, like: likes.like(&mut rng), purse: PURSE, had: 0, hums: -99., spat: -99. };
        // The lips of it are worn, and before them lies what it would not have.
        let side = SIDES.iter().position(|s| *s == a.out).unwrap_or(0) as u8;
        let (c, g) = (m.lip(), self.floor.bare_at(a.front.0 as f32 + 0.5, a.front.1 as f32 + 0.5));
        for k in 0..6 { self.building.mark(a.wall.0, a.wall.1, Chip { side, along: 0.5 + 0.03 * (k % 2) as f32, h: g + 0.12 + 0.09 * k as f32, r: 0.10 - 0.008 * k as f32 }); }
        let stuff = likes.refused(&mut rng);
        for _ in 0..LITTER {
            let (d, b) = (rng.between(REACH + 0.1, REACH + 0.5), rng.between(-0.5, 0.5));
            let (x, y) = (c.0 + a.out.0 as f32 * d + a.out.1 as f32 * b, c.1 + a.out.1 as f32 * d + a.out.0 as f32 * b);
            if self.shut(x, y, 0.) { continue; }
            let v = rng.int(-14, 14);
            let rgb = DULL.map(|c| (c as i32 + v).clamp(0, 255) as u8);
            self.free(Grain::dust(x, y, 0.1, (0., 0., 0.), stuff, rgb));
        }
        self.secrets.mouth = Some(m);
    }

    pub(super) fn mouth_step(&mut self) {
        let Some(mut m) = self.secrets.mouth else { return };
        // It gives nothing for nothing, and once it has nothing it is a crack.
        if m.purse <= 0. { return; }
        let (c, o) = (m.lip(), (m.out.0 as f32, m.out.1 as f32));
        self.turns_to(c.0, c.1);
        let near = (self.player.x - c.0).hypotenuse(self.player.y - c.1);
        if near < HEARD && self.time - m.hums > HUMS_EVERY {
            m.hums = self.time;
            self.events.push(Event { kind: Ev::Hum, x: c.0, y: c.1, h: 0.5, n: m.like as usize as f32, ..Default::default() });
        }
        let (mut ate, mut spat, mut k) = (0, 0, 0);
        while k < self.grains.len() && ate < GULP {
            let g = &self.grains[k];
            // What is worth something is on its way to somebody already.
            if g.mind != Mind::Lie || g.worth > 0. || g.iron || g.pinned || (g.x - c.0).hypotenuse(g.y - c.1) > REACH { k += 1; continue; }
            if m.likes.takes(g.stuff) { self.grain_out(k); ate += 1; continue; }
            let (u, v) = (gem_matter::sdf::hash2(k as i32, m.seam.0, 5), gem_matter::sdf::hash2(k as i32, m.seam.1, 6));
            self.lift(k);
            let g = &mut self.grains[k];
            (g.mind, g.t) = (Mind::Fly, 0.);
            (g.vx, g.vy, g.vh) = (o.0 * (1.4 + u) + o.1 * (v - 0.5), o.1 * (1.4 + u) + o.0 * (v - 0.5), 1. + u);
            spat += 1;
            k += 1;
        }
        m.had += ate as u32;
        while m.had >= PER && m.purse > 0. {
            m.had -= PER;
            let pays = PAYS.smaller(m.purse);
            m.purse -= pays;
            let mut g = Grain::dust(c.0 + o.0 * 0.2, c.1 + o.1 * 0.2, 0.5, (o.0 * 1.2, o.1 * 1.2, 1.4), Stuff::Ether, [0x78, 0xf0, 0xdc]);
            g.worth = pays;
            self.free(g);
        }
        if ate + spat > 0 && self.time - m.spat > 0.5 { m.spat = self.time; self.emit(Ev::Gulp, c.0, c.1, (ate > 0) as u8 as f32); }
        self.secrets.mouth = Some(m);
    }
}
