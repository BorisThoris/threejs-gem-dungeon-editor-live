//! Walls of flesh, and what keeps them alive. They are bodies of grains like furniture (`crate::props`), and one door is
//! (`crate::doors`). While the heart beats, what is cut bleeds and closes, the door shuts behind whoever has come in and holds,
//! and whoever goes on cutting is spat at. What is burnt stays burnt. When the heart stops, all of that does.
//!
//! Nothing here is told of a blow: it looks at what is left of each of them, and less than there was is a wound.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::appetite::{APPETITES, Does, Food};
use crate::doors::Leaf;
use crate::ether::{Body, Cut, Grain, Mind, lean};
use crate::made::Made;
use crate::map::*;
use crate::nav::clear;
use crate::props::stance;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::gullet::*;
use gem_matter::{Act, Figure, NONE, Stuff, plan};
use std::f32::consts::TAU;

#[derive(Clone, Default)]
pub struct Flesh {
    /// The walls of it and the heart, and how many things there were when they were last looked for.
    of: Vec<Wound>, known: usize,
    /// How much it has been vexed, 0 to 1. The beat goes by it.
    pub vexed: f32,
    door: Lips, spit: Option<Spit>, again_at: f32, wary_until: f32, felt_at: f32, told: [bool; 3],
}
crate::pack::pack!(Flesh { of, known, vexed, door, spit, again_at, wary_until, felt_at, told });
impl Flesh {
    pub(crate) fn sane(&self, rooms: usize, kind: impl Fn(usize) -> Option<ThingKind>) -> bool {
        let d = &self.door;
        [self.vexed, self.again_at, self.wary_until, self.felt_at, d.hurt_at, d.until, d.leant, d.open_until].iter().all(|v| v.is_finite())
            && (0. ..=1.).contains(&self.vexed) && d.maw.len() < 10_000
            && self.of.iter().all(|o| matches!(kind(o.thing), Some(ThingKind::Rind | ThingKind::Gland)) && (0. ..=BLEEDS_MOST).contains(&o.leak) && o.hurt_at.is_finite() && o.bare_since.is_none_or(f32::is_finite))
            && self.spit.is_none_or(|s| s.room < rooms && [s.from.0, s.from.1, s.from.2, s.to.0, s.to.1, s.goes_at, s.lands_at].iter().all(|v| v.is_finite()))
    }
}
/// One of them, and what it was when it was last looked at.
#[derive(Clone)]
struct Wound { thing: usize, left: u32, /// The last `Body::rev`, so that the next body it has is news to whoever draws it.
    rev: u32, /// Drops still to come out of it.
    leak: f32, hurt_at: f32, seared: bool, /// Cut right through, and when.
    bare_since: Option<f32> }
crate::pack::pack!(Wound { thing, left, leak, hurt_at, seared, bare_since } anew { rev: 0 });
/// The door that is alive.
#[derive(Clone, Default)]
struct Lips { /// The same as `Wound`'s: what was left of its body, if it has one.
    left: Option<u32>, hurt_at: f32, seared: bool,
    /// Holding, and until when at the latest; where that door is.
    holds: bool, until: f32, at: (i32, i32), /// How long somebody has leant on it.
    leant: f32, open_until: f32, /// Seat masks for who approached this door from outside and crossed it.
    out: u8, near: u8, came: u8, /// It has been awake before. Until then nobody has seen who came in, or by what.
    woken: u8, /// What it has eaten, and keeps until it is made to give it back.
    maw: Vec<Grain>, slack: bool }
crate::pack::pack!(Lips { left, hurt_at, seared, holds, until, at, leant, open_until, out, near, came, woken, maw, slack });
#[derive(Clone, Copy)]
struct Spit { room: usize, from: (f32, f32, f32), to: (f32, f32), goes_at: f32, lands_at: f32, gone: bool }
crate::pack::pack!(Spit { room, from, to, goes_at, lands_at, gone });

impl Flesh {
    pub(crate) fn told(&self) -> Vec<f32> {
        if self.of.is_empty() { return vec![]; }
        let b = |b: bool| b as u8 as f32;
        let d = &self.door;
        let mut all = vec![self.vexed, self.again_at, self.wary_until, d.left.map_or(-1., |n| n as f32), b(d.seared), b(d.holds), d.until, d.leant, d.open_until, d.out as f32, d.near as f32, d.came as f32, d.woken as f32, d.maw.len() as f32, b(d.slack)];
        for k in &self.of { all.extend([k.thing as f32, k.left as f32, k.leak, b(k.seared), k.bare_since.unwrap_or(-1.)]); }
        if let Some(s) = &self.spit { all.extend([s.to.0, s.to.1, s.goes_at, s.lands_at, b(s.gone)]); }
        all
    }
    /// Whether this door is held shut now, against all feet.
    pub(crate) fn grips(&self, d: &Door) -> bool { self.door.holds && (d.x, d.y) == self.door.at }
    /// Whether its door is holding somebody in.
    pub fn holds(&self) -> bool { self.door.holds }
    /// Where bile is about to come down, and how soon it does, 0 to 1. For whoever draws it.
    pub fn aims(&self, time: f32) -> Option<(f32, f32, f32)> { self.spit.map(|s| (s.to.0, s.to.1, (1. - (s.lands_at - time) / (DRAWS + FLIES)).clamp(0., 1.))) }
}

/// Whether this door is made of flesh. The heart of the room says which it is, and goes on saying it when it is dead.
pub fn living(f: &Floor, d: &Door) -> bool { f.made_of(d.room) == Some(Made::Gullet) && d.kind == DoorKind::Door && f.things.iter().any(|t| t.kind == ThingKind::Gland && t.room == d.room && t.n > 0 && f.doors.get(t.n as usize - 1).is_some_and(|o| (o.x, o.y) == (d.x, d.y))) }
/// How they stand now: the walls breathe, drawn up (`state` 1) or not, or hang (2), or are burnt stiff (3); the heart beats.
pub fn pulse(t: &Thing) -> Option<(Act, f32)> {
    Some(match t.kind {
        // Burnt: stiff, for good.
        ThingKind::Rind if t.state == 3 => return None,
        ThingKind::Rind if t.state == 2 => (Act::Stir, 1.),
        ThingKind::Rind if t.state > 0 => (Act::Open, 0.5 + 0.5 * (t.t * TAU).sine()),
        ThingKind::Rind => (Act::Idle, 0.5 - 0.5 * (t.t * TAU + t.id as f32).cosine()),
        // Up at once, and slowly back.
        ThingKind::Gland if t.on => (Act::Idle, (t.t / 0.07).smaller(1.) * (1. - (t.t - 0.07) / 0.4).clamp(0., 1.)),
        _ => return None,
    })
}
fn food(f: Food) -> bool { APPETITES.iter().any(|a| a.does == Does::Eats && a.food == f) }
/// A place somewhere on a thing of flesh, out from the wall it is on.
fn before(t: &Thing) -> (f32, f32) { if is_hung(t.kind) { let o = t.out(); (t.x + o.0 * 0.3, t.y + o.1 * 0.3) } else { (t.x, t.y) } }

pub(crate) fn lay(w: &mut World) { w.flesh = Flesh::default(); w.flesh_known(); }
pub(crate) fn step(w: &mut World) {
    if w.floor.things.len() != w.flesh.known { w.flesh_known(); }
    let Some(t) = w.flesh.of.first().map(|o| &w.floor.things[o.thing]) else { return };
    // The room advances once per beat. Every local seat can wake it, lean on its door or be hit.
    let room = t.room;
    let o = &w.floor.rooms[room];
    let past = |p: f32, a: i32, n: i32| (a as f32 - p).larger(p - (a + n) as f32).larger(0.);
    if !o.visited || !w.anybody(|p| w.floor.room_of(p.x, p.y) == room as i32 || past(p.x, o.x, o.w).hypotenuse(past(p.y, o.y, o.h)) <= LIVES) { return; }
    let mut f = std::mem::take(&mut w.flesh);
    f.vexed = (f.vexed - DT / FORGIVES).larger(0.);
    for i in 0..f.of.len() { w.flesh_wound(&mut f, i); }
    w.flesh_door(&mut f);
    w.flesh_spits(&mut f);
    w.flesh = f;
}

impl World {
    /// Whether what lives in this room has a heart that beats.
    fn flesh_lives(&self, f: &Flesh, room: usize) -> bool { f.of.iter().any(|o| { let t = &self.floor.things[o.thing]; t.kind == ThingKind::Gland && t.room == room && t.on && !t.gone }) }
    /// Looks for all there is of it, and keeps what it knew.
    fn flesh_known(&mut self) {
        let mut had = std::mem::take(&mut self.flesh.of);
        had.retain(|o| self.floor.things.get(o.thing).is_some_and(|t| matches!(t.kind, ThingKind::Rind | ThingKind::Gland)));
        for (i, t) in self.floor.things.iter_mut().enumerate() {
            if !matches!(t.kind, ThingKind::Rind | ThingKind::Gland) || had.iter().any(|o| o.thing == i) { continue; }
            // One that was set down by hand has never been told that it is alive.
            if t.kind == ThingKind::Gland && !t.gone { t.on = true; }
            had.push(Wound { thing: i, left: if t.gone { 0 } else { u32::MAX }, rev: 0, leak: 0., hurt_at: -99., seared: t.kind == ThingKind::Rind && t.state == 3, bare_since: t.gone.then_some(self.time) });
        }
        (self.flesh.of, self.flesh.known) = (had, self.floor.things.len());
    }
    /// How many cells of it lie in a room, and as far out of it from there as it can be sent.
    fn flesh_lies(&self, room: usize, s: Stuff, (hx, hy): (f32, f32)) -> usize { self.pools.cells.iter().filter(|c| c.stuff == s && { let (x, y) = self.pools.spot(c.at); self.floor.room_of(x, y) == room as i32 || (x - hx).hypotenuse(y - hy) < FAR + WIDE }).count() }
    /// Drops of it fall from somewhere, as many as there may be. Each wets one cell at the most.
    fn flesh_drops(&mut self, room: usize, s: Stuff, (x, y, h): (f32, f32, f32), n: usize, v: impl Fn(f32, f32) -> (f32, f32, f32)) {
        // Those in the air will lie there too.
        let most = if s == Stuff::Bile { BILE_MOST } else { BLOOD_MOST };
        let n = n.smaller(most.saturating_sub(self.flesh_lies(room, s, (x, y)) + self.grains.iter().filter(|g| g.stuff == s && g.worth <= 0.).count()));
        let rgb = s.row().flow.map_or([0; 3], |f| f.rgb);
        for _ in 0..n { let (a, b) = { let r = self.rng(); (r.unit() - 0.5, r.unit() - 0.5) }; self.free(Grain::dust(x, y, h, v(a, b), s, rgb)); }
    }

    /// One wall of it, or the heart: whether it has been hurt since the last look, what comes out, and whether it closes.
    fn flesh_wound(&mut self, f: &mut Flesh, k: usize) {
        let o = &f.of[k];
        let i = o.thing;
        let (kind, room, gone) = { let t = &self.floor.things[i]; (t.kind, t.room, t.gone) };
        let (heart, lives) = (kind == ThingKind::Gland, self.flesh_lives(f, room));
        let time = self.time;
        let at = before(&self.floor.things[i]);
        let whole = lean(stance(&self.floor.things[i]).expect("it has a body").0).skin.len() as u32;
        let body = self.props.iter().position(|p| p.thing == i);
        let left = if gone { 0 } else { body.map_or(whole, |b| self.props[b].body.left) };
        let burns = !gone && (self.hot(at.0, at.1) || self.hot(self.floor.things[i].x, self.floor.things[i].y) || body.is_some_and(|b| self.props[b].body.hot > 0));
        let o = &mut f.of[k];
        if let Some(b) = body { o.rev = self.props[b].body.rev; }
        let hurt = left < o.left.smaller(whole);
        o.left = left;
        // What fire has been at does not close again.
        if burns && !o.seared {
            (o.seared, o.leak) = (true, 0.);
            f.vexed = (f.vexed + VEXED).smaller(1.);
            self.emit(Ev::Flinch, at.0, at.1, 1.);
        }
        if heart && gone {
            if self.floor.things[i].on { self.floor.things[i].on = false; self.flesh_dies(f, room, at); }
            return;
        }
        if hurt {
            o.hurt_at = time;
            if gone { o.bare_since = Some(time); }
            if !o.seared {
                o.leak = (o.leak + BLEEDS).smaller(BLEEDS_MOST);
                if lives { self.flesh_hurt(f, room, (at.0, at.1, if heart { 0.8 } else { 1.3 }), heart); }
            }
            if gone { self.flesh_yields(i); }
        }
        let o = &mut f.of[k];
        if o.leak >= 1. && lives && self.sim.beat.is_multiple_of(DRIPS_EVERY) {
            let drops = DRIPS.smaller(o.leak as usize);
            o.leak -= drops as f32;
            let out = if heart { (0., 0.) } else { self.floor.things[i].out() };
            let to = self.home(at.0, at.1, 0.9, self.within(at.0, at.1));
            self.flesh_drops(room, Stuff::Blood, (to.0, to.1, 0.9), drops, |a, b| (out.0 * 0.5 + a * 1.4, out.1 * 0.5 + b * 1.4, 0.3));
        }
        let (o, t) = (&mut f.of[k], &mut self.floor.things[i]);
        let long = BEAT.0 + (BEAT.1 - BEAT.0) * f.vexed;
        if heart {
            t.t += DT;
            if t.t >= long { t.t = 0.; self.emit(Ev::Throb, at.0, at.1, f.vexed); }
        } else if lives {
            t.t = (t.t + DT * if t.state > 0 { 1.6 } else { 0.22 + 0.4 * f.vexed }).fract();
            t.state = if o.seared { 3 } else { (time < f.wary_until) as u8 };
        } else if t.state != 3 { t.state = 2; }
        if let Some(b) = body {
            // It hangs by all of its back: whatever goes from its foot, the rest stays up.
            self.props[b].sunk = 0.;
        }
        if !lives || o.seared { return; }
        // Cut right through, it begins again from what is left in the wall.
        if let Some(since) = o.bare_since {
            if time - since < BARE { return; }
            (o.bare_since, o.rev) = (None, o.rev + whole);
            self.floor.things[i].gone = false;
            let mut p = self.unprop(i);
            let of = stance(&self.floor.things[i]).expect("it has a body").0;
            p.body = Body::of(of, false, o.rev);
            for n in (k % STRANDS..whole as usize).step_by(STRANDS) { p.body.put(plan(of), n, lean(of).skin[n]); }
            o.left = p.body.left;
            self.props.push(p);
            return;
        }
        if time - o.hurt_at < if heart { MENDS_AFTER } else { CLOSES_AFTER } || !self.sim.beat.wrapping_add(k as u32 * 3).is_multiple_of(RING_EVERY) { return; }
        if let Some(b) = body.filter(|b| self.props[*b].body.left < whole) {
            let of = stance(&self.floor.things[i]).expect("it has a body").0;
            let n = close(of, &mut self.props[b].body);
            f.of[k].left = self.props[b].body.left;
            self.flesh_gathers(at, n);
        }
    }
    /// What closes takes back what lies before it, as far as there is any.
    fn flesh_gathers(&mut self, at: (f32, f32), mut n: usize) {
        let mut k = 0;
        while k < self.grains.len() && n > 0 {
            let g = &self.grains[k];
            if g.stuff == Stuff::Flesh && g.worth <= 0. && g.mind == Mind::Lie && (g.x - at.0).hypotenuse(g.y - at.1) < 1.4 { self.grain_out(k); n -= 1; } else { k += 1; }
        }
    }
    /// It feels that, and so do the rest. The first time it only draws itself up; after that it knows what to do.
    fn flesh_hurt(&mut self, f: &mut Flesh, room: usize, from: (f32, f32, f32), dear: bool) {
        let time = self.time;
        f.vexed = (f.vexed + VEXED * if dear { 1.5 } else { 1. }).smaller(1.);
        self.emit(Ev::Flinch, from.0, from.1, 1. + dear as u8 as f32);
        // One swing across two walls of it is one wound.
        let wary = time < f.wary_until && time - f.felt_at > ONE_BLOW || dear;
        (f.wary_until, f.felt_at) = (time + WARY, time);
        if !std::mem::replace(&mut f.told[0], true) { self.say("It felt that. The walls draw themselves up."); }
        if !wary || f.spit.is_some() || time < f.again_at { return; }
        // It has no eyes: whoever is nearest to the wound, and up, did it.
        let far = |x: f32, y: f32| (x - from.0).hypotenuse(y - from.1);
        let (x, y) = self.everybody().map(|p| (p.1.x, p.1.y)).chain(self.mobs.iter().filter(|m| m.fightable() && m.grounded() && !crate::appetite::small(m.kind)).map(|m| (m.x, m.y))).reduce(|a, b| if far(b.0, b.1) < far(a.0, a.1) { b } else { a }).unwrap_or((from.0, from.1));
        let from = { let (a, b) = self.home(from.0, from.1, from.2, self.within(from.0, from.1)); (a, b, from.2) };
        if (x - from.0).hypotenuse(y - from.1) > FAR || !clear(&self.floor, from.0, from.1, x, y, false) { return; }
        f.spit = Some(Spit { room, from, to: (x, y), goes_at: time + DRAWS, lands_at: time + DRAWS + FLIES, gone: false });
        f.again_at = time + DRAWS + FLIES + AGAIN;
        // Even a wound across the room makes the heart thump in its cage.
        if let Some(t) = f.of.iter().map(|o| &self.floor.things[o.thing]).find(|t| t.kind == ThingKind::Gland && t.room == room) { self.noise(t.x, t.y, HEARD, false); }
        self.emit(Ev::Swell, x, y, WIDE);
    }
    /// Bile, on its way and coming down. It does not care who is under it.
    fn flesh_spits(&mut self, f: &mut Flesh) {
        let Some(mut s) = f.spit else { return };
        let room = s.room;
        if !s.gone && self.time >= s.goes_at {
            // A heart that has stopped sends nothing more.
            if !self.flesh_lives(f, room) { f.spit = None; return; }
            s.gone = true;
            f.spit = Some(s);
            let (vx, vy, vh) = ((s.to.0 - s.from.0) / FLIES, (s.to.1 - s.from.1) / FLIES, (7. * FLIES * FLIES - s.from.2) / FLIES);
            self.flesh_drops(room, Stuff::Bile, s.from, DROPS, |a, b| (vx + a * 1.8, vy + b * 1.8, vh + (a + b) * 0.5));
            self.noise(s.from.0, s.from.1, HEARD, false);
        }
        if self.time < s.lands_at { return; }
        f.spit = None;
        let (x, y) = s.to;
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && m.h < 1.2 && (m.x - x).hypotenuse(m.y - y) < WIDE) { self.wound(m, EATS, (y - s.from.1).arctangent2(x - s.from.0), 0.2, Cut::None); }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.each(|w| if (w.player.x - x).hypotenuse(w.player.y - y) < WIDE { w.hurt("bile, out of a wall that was cut", s.from.0, s.from.1); });
    }
    /// What was in a wall of it is on the floor before it.
    fn flesh_yields(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        if t.kind != ThingKind::Rind || t.n == 0 { return; }
        t.n = 0;
        let (o, room) = (t.out(), t.room);
        let (x, y) = (t.x + o.0 * 0.5, t.y + o.1 * 0.5);
        self.floor.add_thing(ThingKind::Charges, x, y, room).n = HELD;
    }
    /// The last beat.
    fn flesh_dies(&mut self, f: &mut Flesh, room: usize, at: (f32, f32)) {
        self.emit(Ev::Slack, at.0, at.1, 0.);
        self.say("The beating has stopped. All of it hangs, and the door with it.");
        self.flesh_drops(room, Stuff::Blood, (at.0, at.1, 0.7), DROPS, |a, b| (a * 4., b * 4., 1.));
        (f.vexed, f.wary_until) = (0., 0.);
        for k in 0..f.of.len() {
            let i = f.of[k].thing;
            if self.floor.things[i].room != room { continue; }
            f.of[k].leak = 0.;
            if self.floor.things[i].kind == ThingKind::Rind && !self.floor.things[i].gone {
                if !f.of[k].seared { self.floor.things[i].state = 2; }
                let mut p = self.unprop(i);
                p.body.pales();
                f.of[k].rev = p.body.rev;
                self.props.push(p);
            }
            self.flesh_yields(i);
        }
    }

    // ------------------------------------------------------------ the door
    /// Whether it opens, when somebody at it or nobody `wants` it to. For any other door that is all there is to it.
    pub(crate) fn gullet_door(&self, i: usize, wants: bool) -> bool {
        let (d, lips) = (&self.floor.doors[i], &self.flesh.door);
        if d.barred || lips.at != (d.x, d.y) { return wants; }
        lips.slack || self.time < lips.open_until || wants && !lips.holds
    }
    fn flesh_door(&mut self, f: &mut Flesh) {
        let Some((room, i)) = f.of.iter().map(|o| &self.floor.things[o.thing]).find(|t| t.kind == ThingKind::Gland && t.n > 0).map(|t| (t.room, t.n as usize - 1)) else { return };
        let Some(d) = self.floor.doors.get(i).filter(|d| living(&self.floor, d)) else { return };
        let ((x, y), across, broken, shut, tiles) = (d.center(), d.across, d.broken, d.open == 0., d.tiles().collect::<Vec<_>>());
        let (time, lives) = (self.time, self.flesh_lives(f, room));
        f.door.at = (d.x, d.y);
        // The side that is towards the middle of the room: the passage may be counted to the room as well.
        let mid = { let r = &self.floor.rooms[room]; (r.x as f32 + r.w as f32 * 0.5, r.y as f32 + r.h as f32 * 0.5) };
        let along = |p: (f32, f32)| if across { p.0 - x } else { p.1 - y };
        let k = along(mid).signum();
        let side = if across { (x + k, y) } else { (x, y + k) };
        // What has been done to it.
        let burns = !broken && tiles.iter().any(|t| self.hot(t.0 as f32 + 0.5, t.1 as f32 + 0.5));
        let leaf = self.building.leaves.iter().position(|l| l.door == i);
        let left = leaf.map(|l| self.building.leaves[l].body.left);
        let whole = lean(Figure::DoorFlesh).skin.len() as u32;
        let cut = !burns && !f.door.seared && (broken && f.door.left != Some(0) || left.unwrap_or(whole) < f.door.left.unwrap_or(whole));
        f.door.left = if broken { Some(0) } else { left };
        if burns && !f.door.seared { f.door.seared = true; f.vexed = (f.vexed + VEXED).smaller(1.); self.emit(Ev::Flinch, x, y, 1.); }
        let gives = |f: &mut Flesh, s: f32| { f.door.open_until = time + s; f.door.came = 0; };
        if cut && lives {
            f.door.hurt_at = time;
            gives(f, GIVES);
            self.flesh_drops(room, Stuff::Blood, (side.0, side.1, 0.9), DRIPS * 4, |a, b| (a * 1.6, b * 1.6, 0.3));
            self.flesh_hurt(f, room, (side.0, side.1, 1.4), false);
        } else if burns { gives(f, GIVES); }
        if !lives || broken || f.door.seared {
            if !lives && !broken && !std::mem::replace(&mut f.door.slack, true) { let mut l = self.leaf(i); l.body.pales(); self.building.leaves.push(l); }
            self.flesh_lets_go(f);
            if !f.door.maw.is_empty() { self.flesh_gives_back(f, side); }
            return;
        }
        if cut && !f.door.maw.is_empty() { self.flesh_gives_back(f, side); }
        if let Some(l) = leaf && time - f.door.hurt_at > CLOSES_AFTER && self.sim.beat.is_multiple_of(RING_EVERY) && left.is_some_and(|n| n < whole) {
            let Leaf { body, .. } = &mut self.building.leaves[l];
            let n = close(Figure::DoorFlesh, body);
            f.door.left = Some(body.left);
            self.flesh_gathers(side, n);
        }

        // A change of the closest player is not a crossing. Never close on someone in the doorway.
        let mut present = 0u8;
        let mut clear = true;
        let mut leaning = false;
        for (seat, p) in self.everybody() {
            let bit = 1u8 << seat;
            present |= bit;
            let far = (p.x - x).hypotenuse(p.y - y);
            let inside = self.floor.room_of(p.x, p.y) == room as i32 && along((p.x, p.y)) * k > 0.;
            clear &= far > 1.3;
            leaning |= far < LEANS_FROM;
            if !inside || f.door.woken & bit == 0 {
                f.door.out |= bit;
                f.door.near = (f.door.near & !bit) | if far < 1.8 { bit } else { 0 };
                f.door.came &= !bit;
            }
            if inside && f.door.out & bit != 0 {
                f.door.out &= !bit;
                if time >= f.door.open_until { f.door.came |= f.door.near & bit; }
            }
        }
        f.door.woken = present;
        f.door.came &= present;
        if !f.door.holds && f.door.came != 0 && shut && clear && time >= f.door.open_until {
            (f.door.came, f.door.holds, f.door.until, f.door.leant) = (0, true, time + HOLDS, 0.);
            self.sim.dirty = true;
            self.emit(Ev::Flinch, x, y, 0.);
            if !std::mem::replace(&mut f.told[1], true) { self.say("The door has closed behind you, and it is holding. It might tire of being leant on."); }
        }
        if !f.door.holds { return; }
        if leaning { f.door.leant += DT; }
        let fed = self.sim.beat.is_multiple_of(30) && self.flesh_feeds(f, side, &tiles);
        if fed {
            gives(f, CONTENT);
            (f.vexed, f.wary_until) = (0., 0.);
            if !std::mem::replace(&mut f.told[2], true) { self.say("The door has had something to eat, and has forgotten about you."); }
        } else if f.door.leant >= LEANS { gives(f, GIVES); }
        if time < f.door.open_until || time >= f.door.until { self.flesh_lets_go(f); self.emit(Ev::Flinch, x, y, 0.); }
    }
    fn flesh_lets_go(&mut self, f: &mut Flesh) { if std::mem::take(&mut f.door.holds) { self.sim.dirty = true; } }
    fn flesh_gives_back(&mut self, f: &mut Flesh, (x, y): (f32, f32)) {
        for (k, g) in std::mem::take(&mut f.door.maw).into_iter().enumerate() { let a = k as f32 * 2.4; self.free(Grain::new(x, y, 0.5, (a.cosine() * 0.7, a.sine() * 0.7, 0.6), g.rgb, g.stuff, Mind::Fly).worthy(g.worth)); }
    }
    /// It takes what lies before it, if that is what anything down here eats, and says whether it was enough.
    fn flesh_feeds(&mut self, f: &mut Flesh, side: (f32, f32), tiles: &[(i32, i32)]) -> bool {
        let near = |x: f32, y: f32| tiles.iter().any(|t| (t.0 as f32 + 0.5 - x).hypotenuse(t.1 as f32 + 0.5 - y) < TASTES);
        let room = self.floor.room_of(side.0, side.1);
        let pool: Vec<(u32, f32)> = self.pools.cells.iter().filter(|c| food(Food::Pooled(c.stuff))).filter(|c| { let (x, y) = self.pools.spot(c.at); near(x, y) && self.floor.room_of(x, y) == room }).map(|c| (c.at, c.deep)).collect();
        if pool.iter().map(|c| c.1).sum::<f32>() >= MEAL {
            let mut want = MEAL;
            for (at, deep) in pool { if want <= 0. { break; } self.pools.lift(at, deep.smaller(want)); want -= deep; }
            return true;
        }
        let dead = |g: &Grain| food(Food::Lying(g.stuff)) && g.worth > 0. && !g.iron && !g.pinned && g.heat < 0.5 && matches!(g.mind, Mind::Lie | Mind::Creep) && near(g.x, g.y);
        if self.grains.iter().filter(|g| dead(g)).take(MOUTHFUL).count() < MOUTHFUL {
            // A fresh corpse still holds its grains together. Take a mouthful out of it where it fell,
            // without making the rest crumble early or taking anything from someone merely knocked down.
            for l in &mut self.lost {
                if l.limp.is_none() || l.figure == Figure::Warden || !near(l.at.0, l.at.1) || self.mobs.iter().any(|m| m.id == l.owner && m.mode != Mode::Dead) { continue; }
                let p = plan(l.figure);
                let mut meal = Vec::new();
                for (j, s) in l.body.skin.iter().enumerate() {
                    if !s.held || s.worth <= 0. || s.heat >= 128 || !food(Food::Lying(s.stuff)) { continue; }
                    let slot = &p.slots[j];
                    let at = l.parts[slot.part as usize].put(slot.at);
                    if near(at.0, at.1) { meal.push((j, at)); }
                    if meal.len() == MOUTHFUL { break; }
                }
                if meal.len() < MOUTHFUL { continue; }
                for (j, at) in meal {
                    let s = l.body.drop(&p.slots[j], j);
                    f.door.maw.push(s.loose(at.0, at.1, at.2, (0., 0., 0.), false));
                }
                return true;
            }
            return false;
        }
        let (mut k, had) = (0, f.door.maw.len());
        while k < self.grains.len() && f.door.maw.len() < had + MOUTHFUL { if dead(&self.grains[k]) { f.door.maw.push(self.grains[k]); self.grain_out(k); } else { k += 1; } }
        true
    }
}

/// One ring of grains further in from the edge of every gap. Says how many.
fn close(f: Figure, b: &mut Body) -> usize {
    let (p, skin) = (plan(f), &lean(f).skin);
    let gaps: Vec<usize> = (0..skin.len()).filter(|&i| !b.skin[i].held && p.near[i].iter().any(|j| *j != NONE && b.skin[*j as usize].held)).collect();
    for &i in &gaps { b.put(p, i, skin[i]); }
    // Some of it may hang on nothing that is left: then it comes of itself.
    if gaps.is_empty() && let Some(i) = (0..skin.len()).find(|i| !b.skin[*i].held) { b.put(p, i, skin[i]); return 1; }
    gaps.len()
}
