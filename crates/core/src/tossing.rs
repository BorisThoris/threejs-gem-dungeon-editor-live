//! Whatever is carried in the satchel or on the belt can be put down again. Looked at within arm's reach, a place has it laid
//! there; past that it is thrown, and comes down where the eyes are as far as an arm sends that much weight. From then on it is
//! what lies about loose, with its own body and its own weight, and anybody's to take: see `lying`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Item;
use crate::ether::Grain;
use crate::lying::{figure, heft_of, look, posed, side};
use crate::map::{OPAQUE, SOLID, Thing, ThingKind};
use crate::nav::clear;
use crate::shards::G;
use crate::state::*;
use crate::tuning::{BOMB_FUSE, DT, EYE_H, shards::FASTEST, tossing::*};
use gem_matter::{Figure, GRAIN, R, Stuff, V, plan};
use std::sync::OnceLock;

/// The bomb placed from the belt stands still. A deliberate throw gives it a loose body.
pub fn thrown_bomb(t: &Thing) -> bool { t.kind == ThingKind::Bomb && t.state == 1 }

pub(crate) fn armed_bomb(t: &Thing) -> bool { t.kind == ThingKind::Bomb && t.on && !t.gone }

impl World {
    /// The fuse travels with the airborne body. A planted or settled bomb is near the ground.
    pub(crate) fn bomb_height(&self, i: usize) -> f32 {
        if !thrown_bomb(&self.floor.things[i]) { return 0.3; }
        self.lost.iter().find(|l| l.goods() == Some(i)).map_or(0.3, |l| l.at.2 + 0.1)
    }

    pub fn throw_slot(&self, preferred: usize) -> usize {
        if self.player.at(preferred).is_some() { preferred }
        else { (0..crate::tuning::bags::BELT).find(|&j| self.player.at(j).is_some()).unwrap_or(preferred) }
    }

    /// What is in that place of the satchel leaves the hand. Says why not, if it does not.
    pub fn toss(&mut self, place: usize) -> String {
        self.throw_item(place, 0)
    }

    pub fn throw_item(&mut self, place: usize, force: u8) -> String {
        if self.phase != Phase::Play { return String::new(); }
        if force == 0 && let Some(said) = self.puts_in(place) { return said; }
        let Some(item) = self.player.take_from(place) else { return "There is nothing there to throw.".into() };
        let (x, y, room) = (self.player.x, self.player.y, self.player.room.max(0) as usize);
        let armed = item == Item::Bomb && force != 0;
        let i = self.set_down(if armed { ThingKind::Bomb } else { ThingKind::Drop }, x, y, room);
        let t = &mut self.floor.things[i];
        if armed {
            (t.n, t.on, t.t) = (0, true, BOMB_FUSE);
            self.emit(Ev::BombLit, x, y, 0.);
        } else { t.n = item as i32; }
        // The place in the list may have been that of one taken out of the air this very step.
        self.lost.retain(|l| l.goods() != Some(i));
        self.lying.retain(|l| l.thing != i);
        self.leaves_hand(i, force);
        String::new()
    }
    /// How far off the floor is that the eyes are on. Nothing where they are not on the floor.
    pub(crate) fn looked_at(&self) -> Option<f32> { let down = -self.sim.pitch.tangent(); (down > 0.).then(|| EYE_H / down) }
    /// Whether what leaves the hand now is laid down, and not thrown.
    pub fn lays_it(&self) -> bool { self.looked_at().is_some_and(|d| d < ARM) }
    /// The centre of a deliberate star cast before the first flight step, in world space.
    pub fn star_launch(&self, p: &Player) -> V {
        static REACH: OnceLock<f32> = OnceLock::new();
        let r = *REACH.get_or_init(|| reach(Figure::ThrowingStar));
        let z = p.z + p.eyes() - (EYE_H - HIGH);
        let (s, c) = p.face.sine_cosine();
        let start = (p.x, p.y, z);
        let room = |x: f32, y: f32| {
            let (left, top, right, bottom) = ((x - r).floor() as i32, (y - r).floor() as i32,
                (x + r).floor() as i32, (y + r).floor() as i32);
            (top..=bottom).all(|y| (left..=right).all(|x| {
                if !self.floor.inside(x, y) { return false; }
                let i = (y * self.floor.w + x) as usize;
                self.floor.tiles[i].open() && self.floor.flags[i] & (OPAQUE | SOLID) == 0
            }))
        };
        // The visibility walk passes the last tile. The star needs room across its whole face there.
        (1..=8).rev().find_map(|k| {
            let far = HAND * k as f32 / 8.;
            let (x, y) = (p.x + c * far, p.y + s * far);
            (room(x, y) && crate::nav::sees(&self.floor, start, (x, y, z), false)).then_some(V(x, y, z))
        }).unwrap_or(V(p.x, p.y, z))
    }

    /// How something made to `f` would leave the hand now.
    pub(crate) fn sends(&self, f: Figure, force: u8) -> Sent {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let (s, c) = face.sine_cosine();
        if f == Figure::ThrowingStar && force > 0 {
            let V(x, y, z) = self.star_launch(&self.player);
            let speed = STAR_SPEED[usize::from(force.min(3) - 1)];
            let (up, on) = (self.sim.pitch + STAR_LIFT).sine_cosine();
            // Loose goods take a height relative to the terrain under the launch point.
            return Sent { at: (x, y), h: z - self.floor.ground_at(x, y),
                v: V(c * on * speed, s * on * speed, up * speed), spin: V(0., 0., STAR_SPIN), laid: false };
        }
        let to = self.looked_at();
        let laid = force == 0 && self.lays_it();
        let hand = self.player.z + HIGH;
        // A throw extends the hand at its actual height, even where the ground falls away ahead.
        let open = |far: f32| (0..=8).rev().map(|k| far * k as f32 / 8.).find(|&r| {
            if laid { clear(&self.floor, x, y, x + c * r, y + s * r, false) }
            else { crate::nav::flight(&self.floor, (x, y, hand), face, 0., r) >= r }
        }).unwrap_or(0.);
        let out = open(if laid { to.unwrap_or(ARM).larger(FEET) } else { HAND });
        let at = (x + c * out, y + s * out);
        if laid { return Sent { at, h: LAID, v: V::default(), spin: V::default(), laid }; }
        let heft = heft_of(f);
        let v = if force > 0 {
            let fast = THROWS * heft * CAST_SPEED[(force.min(3) - 1) as usize];
            let (up, on) = (self.sim.pitch + LIFT).sine_cosine();
            V(c * on * fast, s * on * fast, up * fast)
        } else { match to {
            // It is up for as long as it takes to get there.
            Some(d) if d < FAR => {
                let far = (d - out) * SHORT;
                let most = ((2. * G * RISES).sqrt() + (2. * G * (RISES + HIGH)).sqrt()) / G;
                let t = (far / (LOBS * heft)).larger(UP).smaller(most);
                V(c * far / t, s * far / t, G * t * 0.5 - HIGH / t)
            }
            _ => { let fast = THROWS * heft; let (up, on) = (self.sim.pitch + LIFT).sine_cosine(); V(c * on * fast, s * on * fast, up * fast) }
        }};
        // It turns back on itself, and so stays about where it comes down.
        let h = HIGH + (self.player.z - self.floor.ground_at(at.0, at.1));
        Sent { at, h, v, spin: V(s, -c, 0.) * TURNS, laid }
    }
    /// From the player's hand to wherever they look.
    fn leaves_hand(&mut self, i: usize, force: u8) {
        let Some(f) = figure(&self.floor.things[i], &self.lore.tint) else { return };
        let l = self.sends(f, force);
        (self.floor.things[i].x, self.floor.things[i].y) = l.at;
        self.goods_sent(i, l.h, l.v, l.spin);
        if l.laid { return; }
        let thrower = self.party.feet();
        if let Some(l) = self.lost.iter_mut().find(|l| l.goods() == Some(i)) && let Some(s) = &mut l.shard {
            s.sent_by_you();
            if f == Figure::ThrowingStar { l.owner = thrower; }
        }
        self.emit(Ev::Thrown, self.player.x, self.player.y, 0.);
        if f == Figure::ThrowingStar { self.noise(self.player.x, self.player.y, STAR_NOISE, true); }
    }
    /// The way that what is in that place of the satchel would take if it were thrown now, as grains of dust that hang in the air, and
    /// a ring of them where it first touches something. It goes by the same steps as the thing itself. Nothing is changed.
    pub fn toss_shown(&self, place: usize) -> Vec<Grain> {
        self.throw_shown(place, 0)
    }

    pub fn throw_shown(&self, place: usize, force: u8) -> Vec<Grain> {
        let Some(item) = self.player.at(place) else { return vec![] };
        let f = look(item as usize, &self.lore.tint);
        let (l, low, any) = (self.sends(f, force), side(f).h, reach(f));
        let here = self.floor.place;
        let links = self.links();
        let lie = links.lie(here);
        let dust = |at: V| Grain::dust(at.0, at.1, at.2, (0., 0., 0.), Stuff::Ash, SHOWN);
        let ring = |at: V| (0..RING).filter_map(move |k| {
            let (s, c) = (k as f32 * std::f32::consts::TAU / RING as f32).sine_cosine();
            let (x, y) = (at.0 + c * ROUND, at.1 + s * ROUND);
            // At a rim, the part of the ground marker over the opening has no surface.
            (!links.hole_at(here, x, y)).then_some(V(x, y, GRAIN * 0.5))
        });
        let mut at = V(l.at.0, l.at.1, l.h.larger(low));
        let mut all = vec![];
        if force == 0 && let Some(to) = self.satchel_shown() { return to.map_or(vec![], |at| ring(V(at.0, at.1, 0.)).map(|p| dust(p + V(0., 0., crate::tuning::bags::BOTTOM))).collect()); }
        if l.laid { return ring(at).map(dust).collect(); }
        let (mut v, mut g) = (l.v, self.floor.ground_at(at.0, at.1));
        for k in 1..=LONGEST {
            let was = at;
            // Nothing loose goes faster than that, whoever threw it.
            for _ in 0..2 { v.2 -= G * DT * 0.5; v = v * (FASTEST / v.len().larger(FASTEST)); at = at + v * (DT * 0.5); }
            // A wall, met by whatever side of it is foremost: it drops from there, and where to nobody can tell beforehand.
            let front = any / v.0.hypotenuse(v.1).larger(1e-3);
            let shut = |x: f32, y: f32| { let i = self.floor.idx(x, y); !self.floor.tiles[i].open() || self.floor.flags[i] & SOLID != 0 };
            if shut(at.0, at.1) || shut(at.0 + v.0 * front, at.1 + v.1 * front) { return all; }
            let now = self.floor.ground_at(at.0, at.1);
            at.2 += g - now;
            g = now;
            // The preview stops when the item leaves this floor's geometry.
            let world = lie.world_of([at.0, at.1, at.2 + g]);
            if links.holes.iter().any(|h| h.fits_body(world[0], world[1], any) && h.leads(here, world, v.2).is_some()) { return all; }
            if at.2 <= low { all.extend(ring(was + (at - was) * ((was.2 - low) / (was.2 - at.2).larger(1e-4)).clamp(0., 1.)).map(dust)); return all; }
            // Right before the eyes a grain would hide what is thrown at. And it turns as it flies: so near the floor any side of it may touch.
            if k % EVERY == 0 && at.2 > any && (at.0 - self.player.x).hypotenuse(at.1 - self.player.y) > CLEAR { all.push(dust(at)); }
        }
        all
    }
}
/// How far its furthest grain is from its middle.
fn reach(f: Figure) -> f32 {
    let mut parts = vec![];
    posed(f, V::default(), R::ID, &mut parts);
    plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).len()).fold(0., Alike::larger) + plan(f).grain * 0.5
}
/// How something leaves a hand: from where, how high over the ground, how fast and turning how.
pub(crate) struct Sent { pub at: (f32, f32), pub h: f32, pub v: V, pub spin: V, laid: bool }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, tape::Given};

    #[test]
    fn charged_casts_leave_the_hand_progressively_faster() {
        let w = World::lab(7);
        let figure = look(Item::Bomb as usize, &w.lore.tint);
        let casts = [1, 2, 3].map(|force| w.sends(figure, force));
        assert!(casts.iter().all(|cast| !cast.laid));
        assert!(casts[0].v.2.abs() < casts[1].v.2.abs() && casts[1].v.2.abs() < casts[2].v.2.abs());
        for force in 0..=3 {
            let i = Given::from(&Input { slot: 4, toss: true, toss_force: force, ..Default::default() }).input();
            assert!(i.toss && i.slot == 4 && i.toss_force == force);
        }
    }

    #[test]
    fn the_belt_casts_one_recoverable_star_and_it_hits_once() {
        let mut w = World::lab(7);
        w.mobs.clear();
        w.lab_stand(9.5, 9.);
        w.player.items = vec![Item::ThrowingStar];
        w.player.gaps = 0;
        let north = Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -0.18, ..Input::default() };
        w.step(&Input { slot: 1, ..north });
        for _ in 1..crate::tuning::item_use::THROW.0 { w.step(&north); }
        assert_eq!(w.player.at(0), Some(Item::ThrowingStar));
        assert!(w.lost.iter().all(|l| l.figure != Figure::ThrowingStar));

        let target = w.lab_guard(9.5, 7.5, false);
        let guard = w.mobs.iter_mut().find(|m| m.id == target).unwrap();
        guard.set(Mode::Stagger);
        guard.timer = 9.;
        guard.face = std::f32::consts::FRAC_PI_2;
        let health = guard.hp;
        w.events.clear();
        w.step(&north);
        assert!(w.player.at(0).is_none());
        assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Thrown).count(), 1);
        let mut stars = w.lost.iter().filter(|l| l.figure == Figure::ThrowingStar);
        let star = stars.next().expect("the star leaves the hand");
        assert!(stars.next().is_none());
        assert!(star.v.1 < -STAR_HIT_MIN);
        let drop = star.goods().expect("the star still owns its inventory item");

        let mut hits = 0;
        for _ in 0..30 {
            w.events.clear();
            w.step(&north);
            for hit in w.events.iter().filter(|e| e.kind == Ev::Hit && e.n == STAR_HARM as f32) {
                assert_eq!(hit.impact_seat(), Some(0));
                hits += 1;
            }
        }
        assert_eq!(hits, 1, "one hit on guard {target}");
        assert!(w.mobs.iter().find(|m| m.id == target).is_none_or(|m| m.hp < health));
        assert!(!w.floor.things[drop].gone);
        assert_eq!(w.floor.things[drop].n, Item::ThrowingStar as i32);
    }

    #[test]
    fn a_star_leaves_the_hand_on_the_open_side_of_a_wall() {
        let mut w = World::lab(7);
        w.mobs.clear();
        let face = -std::f32::consts::FRAC_PI_2;
        for (y, room) in [(6.5, true), (2.24, false)] {
            w.lab_stand(9.5, y);
            w.player.face = face;
            let cast = w.sends(Figure::ThrowingStar, 2);
            let (_, at) = cast.at;
            assert!(at - reach(Figure::ThrowingStar) >= 2., "cast at {at} from {y}");
            if room { assert_eq!(at, y - HAND); }
            else { assert!(at < y, "the star still moves out of the hand"); }
        }

        w.player.items = vec![Item::ThrowingStar];
        let cast = w.sends(Figure::ThrowingStar, 2);
        w.events.clear();
        assert_eq!(w.throw_item(0, 2), "");
        let star = w.lost.iter().find(|l| l.figure == Figure::ThrowingStar).unwrap();
        let t = &w.floor.things[star.goods().unwrap()];
        assert_eq!((t.x, t.y), cast.at);
        assert!(w.floor.tile(t.x, t.y).open());
        assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Thrown).count(), 1);
    }

    #[test]
    fn a_closed_door_draws_the_star_back_from_its_open_launch() {
        let mut w = World::lab(7);
        w.lab_stand(9.5, 5.24);
        w.player.face = -std::f32::consts::FRAC_PI_2;
        let door = w.floor.idx(9.5, 4.99);
        let through = w.sends(Figure::ThrowingStar, 2);
        assert_eq!(through.at.1, w.player.y - HAND);
        w.floor.flags[door] |= crate::map::OPAQUE;
        let within = w.sends(Figure::ThrowingStar, 2);
        assert!(within.at.1 - reach(Figure::ThrowingStar) >= 5., "{:?}", within.at);
        assert!(within.at.1 < w.player.y);
        assert_eq!(within.v, through.v);
    }

    #[test]
    fn an_aimed_star_starts_above_the_deck_at_the_current_wrist_height() {
        let mut w = World::lab(7);
        w.lab_stand(9.5, 9.5);
        w.floor.lay_boards(9, 9, 1.8, 2);
        w.player.z = 1.8;
        let high = w.sends(Figure::ThrowingStar, 2);
        assert!(high.h > 1.8);
        assert!((high.h + w.floor.ground_at(high.at.0, high.at.1) - (1.8 + HIGH)).abs() < 0.001);

        w.player.motion.bend = 1.;
        let low = w.sends(Figure::ThrowingStar, 2);
        assert!((high.h - low.h - (EYE_H - w.player.eyes())).abs() < 0.001);
        assert!(low.h > 1.8);
    }
}
