//! Whatever is carried in the satchel or on the belt can be put down again. Looked at within arm's reach, a place has it laid
//! there; past that it is thrown, and comes down where the eyes are as far as an arm sends that much weight. From then on it is
//! what lies about loose, with its own body and its own weight, and anybody's to take: see `lying`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Grain;
use crate::lying::{figure, heft_of, look, posed, side};
use crate::map::{SOLID, ThingKind};
use crate::nav::clear;
use crate::shards::G;
use crate::state::*;
use crate::tuning::{DT, EYE_H, shards::FASTEST, tossing::*};
use gem_matter::{Figure, GRAIN, R, Stuff, V, plan};

impl World {
    /// What is in that place of the satchel leaves the hand. Says why not, if it does not.
    pub fn toss(&mut self, place: usize) -> String {
        if self.phase != Phase::Play { return String::new(); }
        if let Some(said) = self.puts_in(place) { return said; }
        let Some(item) = self.player.take_from(place) else { return "There is nothing there to throw.".into() };
        let (x, y, room) = (self.player.x, self.player.y, self.player.room.max(0) as usize);
        let i = self.set_down(ThingKind::Drop, x, y, room);
        self.floor.things[i].n = item as i32;
        // The place in the list may have been that of one taken out of the air this very step.
        self.lost.retain(|l| l.goods() != Some(i));
        self.lying.retain(|l| l.thing != i);
        self.leaves_hand(i);
        String::new()
    }
    /// How far off the floor is that the eyes are on. Nothing where they are not on the floor.
    pub(crate) fn looked_at(&self) -> Option<f32> { let down = -self.sim.pitch.tangent(); (down > 0.).then(|| EYE_H / down) }
    /// Whether what leaves the hand now is laid down, and not thrown.
    pub fn lays_it(&self) -> bool { self.looked_at().is_some_and(|d| d < ARM) }
    /// How something made to `f` would leave the hand now.
    fn sends(&self, f: Figure) -> Sent {
        let (x, y) = (self.player.x, self.player.y);
        let (s, c) = self.player.face.sine_cosine();
        // No further than there is room for a hand.
        let open = |far: f32| (0..=8).rev().map(|k| far * k as f32 / 8.).find(|r| clear(&self.floor, x, y, x + c * r, y + s * r, false)).unwrap_or(0.);
        let to = self.looked_at();
        let laid = self.lays_it();
        let out = open(if laid { to.unwrap_or(ARM).larger(FEET) } else { HAND });
        let at = (x + c * out, y + s * out);
        if laid { return Sent { at, h: LAID, v: V::default(), spin: V::default(), laid }; }
        let heft = heft_of(f);
        let v = match to {
            // It is up for as long as it takes to get there.
            Some(d) if d < FAR => {
                let far = (d - out) * SHORT;
                let most = ((2. * G * RISES).sqrt() + (2. * G * (RISES + HIGH)).sqrt()) / G;
                let t = (far / (LOBS * heft)).larger(UP).smaller(most);
                V(c * far / t, s * far / t, G * t * 0.5 - HIGH / t)
            }
            _ => { let fast = THROWS * heft; let (up, on) = (self.sim.pitch + LIFT).sine_cosine(); V(c * on * fast, s * on * fast, up * fast) }
        };
        // It turns back on itself, and so stays about where it comes down.
        Sent { at, h: HIGH, v, spin: V(s, -c, 0.) * TURNS, laid }
    }
    /// From the player's hand to wherever they look.
    fn leaves_hand(&mut self, i: usize) {
        let Some(f) = figure(&self.floor.things[i], &self.lore.tint) else { return };
        let l = self.sends(f);
        (self.floor.things[i].x, self.floor.things[i].y) = l.at;
        self.goods_sent(i, l.h, l.v, l.spin);
        if l.laid { return; }
        if let Some(l) = self.lost.iter_mut().find(|l| l.goods() == Some(i)).and_then(|l| l.shard.as_mut()) { l.sent_by_you(); }
        self.emit(Ev::Thrown, self.player.x, self.player.y, 0.);
    }
    /// The way that what is in that place of the satchel would take if it were thrown now, as grains of dust that hang in the air, and
    /// a ring of them where it first touches something. It goes by the same steps as the thing itself. Nothing is changed.
    pub fn toss_shown(&self, place: usize) -> Vec<Grain> {
        let Some(item) = self.player.at(place) else { return vec![] };
        let f = look(item as usize, &self.lore.tint);
        let (l, low, any) = (self.sends(f), side(f).h, reach(f));
        let dust = |at: V| Grain::dust(at.0, at.1, at.2, (0., 0., 0.), Stuff::Ash, SHOWN);
        let ring = |at: V| (0..RING).map(move |k| { let (s, c) = (k as f32 * std::f32::consts::TAU / RING as f32).sine_cosine(); V(at.0 + c * ROUND, at.1 + s * ROUND, GRAIN * 0.5) });
        let mut at = V(l.at.0, l.at.1, l.h.larger(low));
        let mut all = vec![];
        if let Some(to) = self.satchel_shown() { return to.map_or(vec![], |at| ring(V(at.0, at.1, 0.)).map(|p| dust(p + V(0., 0., crate::tuning::bags::BOTTOM))).collect()); }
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
struct Sent { at: (f32, f32), h: f32, v: V, spin: V, laid: bool }
