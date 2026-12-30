//! What somebody has thrown, for as long as it is in the air: how fast it leaves the hand, how it turns on its way, who is met first and
//! what that does to them. All of it follows from its weight, its shape (`gem_matter::arms`) and its stuff, and a throwing star asks here
//! too who is in its way. What it does once it lies there is with `lost`, and how a hand lets go of it with `takes`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::{Lost, stands_on};
use crate::contact::Point;
use crate::ether::Cut;
use crate::map::Floor;
use crate::shards::{G, held, weight};
use crate::state::*;
use crate::takes::{Piece, Wear};
use crate::tuning::{DT, hurled::*, takes::{POINTED, POLE, WRIST}};
use gem_matter::arms::{Force, Shape, force};
use gem_matter::{Act, GRAIN, V, lerp, plan, pose};

/// Somebody in the way: which of them, on which of the ways, and how much of that was behind it by then, 0 to 1.
pub(crate) struct Met { pub who: usize, pub way: usize, pub share: f32 }
/// Something in the air before a step: its middle over the ground, the grains at both ends, and where in the world all three were.
pub(super) struct Before { mid: V, ends: [usize; 2], at: [V; 3] }

/// Whose throw it is, by the number that is kept for a player's feet.
pub(crate) fn thrower(owner: u32) -> Option<usize> {
    match owner { 0 => Some(0), u32::MAX => None, who => crate::party::walks(who).then(|| (u32::MAX - who) as usize) }
}
/// The same for a weapon, which a player let go of whole. What a creature drops and what breaks off is nobody's throw.
fn sent_by(l: &Lost) -> Option<usize> { if l.wear.as_ref().is_some_and(|w| w.laid) { thrower(l.owner) } else { None } }
/// Nobody is thanked for what it does from now on.
pub(super) fn spent(l: &mut Lost) { if sent_by(l).is_some() { l.owner = u32::MAX; } }

fn spot(l: &Lost, i: usize) -> V { let s = &plan(l.figure).slots[i]; l.parts[s.part as usize].put(s.at) }

/// Whether nothing stands between two places.
pub(crate) fn nothing_between(floor: &Floor, from: V, at: V) -> bool {
    let V(x, y, z) = at - from;
    let ray = crate::nav::shot(floor, (from.0, from.1, from.2), (x, y, z), 1.);
    ray.line() >= 1. && ray.stone.is_none()
}

/// How fast it leaves a hand that throws it that way, and how it turns. An arm has about the same to give to whatever it throws, and
/// spends some of it on itself. A long thing with a point and the most of its weight behind that goes point first, and bows as its way
/// does. Whatever else it is goes over forwards about its middle, the slower the harder it is to swing.
pub(crate) fn leaves(piece: &Piece, way: V) -> (V, V) {
    let (p, mut parts) = (plan(piece.figure), vec![]);
    pose(piece.figure, Act::Idle, 0., &mut parts);
    let stuff = |i: usize| piece.body.skin.get(i).filter(|s| s.held).map(|s| s.stuff);
    let fast = SPEED * (EASY / (weight(piece.figure, &piece.body) + ARM_WEIGHS)).sqrt();
    let v = way.norm() * fast;
    let level = v.0.hypotenuse(v.1);
    let over = V(-v.1, v.0, 0.).norm();
    let shape = Shape::of(p, &parts, stuff, piece.grip, WRIST);
    let point = piece.edged() && force(p, stuff, true).is_some_and(|f| f.point > POINTED);
    let turns = match shape {
        Some(s) if point && s.far > LEADS && !s.hook && s.long > POLE => G * level / (fast * fast),
        Some(s) => fast * (TURNS / s.swings.larger(1.)).smaller(TURNS_MOST),
        None => fast * TURNS_MOST,
    };
    (v, over * turns)
}

/// What it strikes with, going that way: the end that leads, the side that is thin, or the flat and the butt of it.
fn leads(l: &Lost, piece: &Piece, way: V, runs: bool) -> Force {
    let (p, mut idle) = (plan(l.figure), vec![]);
    pose(l.figure, Act::Idle, 0., &mut idle);
    let (Some(now), Some(was)) = (l.parts.first(), idle.first()) else { return Force::BLUNT };
    // The way it goes, for whoever has it by the grip: along its flat, through its thickness, along its length.
    let V(flat, _, long) = piece.grip.1.back(was.turn.go(now.turn.back(way)));
    // What sits on a haft has its edge on one side only. A blade has two.
    let side = if piece.hafted() { flat.larger(0.) } else { flat.abs() };
    let (tip, side) = (long.larger(0.).raised(2), side.raised(2));
    // A head of ice is lighter than its haft and is the head all the same: what runs is asked for its shape, as it is in the hand.
    let stuff = |i: usize| l.body.skin.get(i).filter(|s| s.held).map(|s| if runs { p.slots[i].stuff } else { s.stuff });
    let (end, swung) = (force(p, stuff, true).unwrap_or(Force::BLUNT), force(p, stuff, false).unwrap_or(Force::BLUNT));
    let (edge, point) = (end.edge * tip + swung.edge * side, end.point * tip + swung.point * side);
    Force { edge, point, blunt: (1. - edge - point).larger(0.), weight: end.weight }
}

/// Which way something long goes over that does not lie yet: its middle is not over what it touches the ground with, or too high over
/// that to stay there.
pub(super) fn tips(l: &Lost) -> Option<V> {
    let on = stands_on(l, GRAIN * FLAT);
    if on[0] > on[1] || on[2] > on[3] { return None; }
    let (x, y) = (l.at.0 - l.at.0.clamp(on[0], on[1]), l.at.1 - l.at.1.clamp(on[2], on[3]));
    let half = (on[1] - on[0]).hypotenuse(on[3] - on[2]) * 0.5;
    if x.hypotenuse(y) <= GRAIN && l.at.2 <= half + GRAIN { return None; }
    let lean = V(l.at.0 - (on[0] + on[1]) * 0.5, l.at.1 - (on[2] + on[3]) * 0.5, 0.);
    // Nearer to flat than one step turns it, it would only rock from one end to the other.
    let under = stands_on(l, GRAIN * FLAT + lean.len() * TIPS * DT);
    if (l.at.0 - l.at.0.clamp(under[0], under[1])).hypotenuse(l.at.1 - l.at.1.clamp(under[2], under[3])) <= GRAIN
        && l.at.2 <= (under[1] - under[0]).hypotenuse(under[3] - under[2]) * 0.5 + GRAIN { return None; }
    let to = if lean.len() > 1e-3 { lean.norm() } else { V(1., 0., 0.) };
    Some(V(-to.1, to.0, 0.) * TIPS)
}

impl World {
    /// The first of `mobs` that is met on any of these ways, by something that reaches so far about them. `fits`: whom it asks about at
    /// all. `clear`: whether it could get to that place of them.
    pub(crate) fn first_met(&mut self, mobs: &[Mob], ways: &[(V, V)], reach: f32, fits: impl Fn(&Mob) -> bool, clear: impl Fn(&Floor, V) -> bool) -> Option<Met> {
        let mut first: Option<(Met, u32)> = None;
        for (who, m) in mobs.iter().enumerate().filter(|(_, m)| m.fightable() && fits(m)) {
            let (wide, tall) = plan(m.figure()).size;
            for (way, &(from, to)) in ways.iter().enumerate() {
                let span = (to - from).len();
                if span <= 1e-4 || (m.x - from.0).hypotenuse(m.y - from.1) > wide.larger(tall) + span + reach { continue; }
                let Some(touch) = self.line_meets_body(Point::segment(from, to), m, reach, m.z, &clear) else { continue };
                let share = touch.far / span;
                if first.as_ref().is_none_or(|(f, id)| share.against(&f.share).then(m.id.cmp(id)).is_lt()) { first = Some((Met { who, way, share }, m.id)); }
            }
        }
        first.map(|(met, _)| met)
    }

    /// Its middle and both of its ends, in the world.
    fn hurled_at(&self, l: &Lost, ends: [usize; 2]) -> [V; 3] {
        let up = V(0., 0., self.floor.ground_at(l.at.0, l.at.1));
        [l.at + up, spot(l, ends[0]) + up, spot(l, ends[1]) + up]
    }
    /// Where something is that somebody threw, before it goes on. A bag of something bursts by itself: see `glands`.
    pub(super) fn hurled_from(&self, l: &Lost) -> Option<Before> {
        sent_by(l).filter(|_| crate::glands::full_of(&l.body).is_none())?;
        let far = |from: V| held(&l.body).max_by(|a, b| (spot(l, *a) - from).len().against(&(spot(l, *b) - from).len()));
        let one = far(l.at)?;
        let ends = [one, far(spot(l, one))?];
        Some(Before { mid: l.at, ends, at: self.hurled_at(l, ends) })
    }
    /// It has gone on from there. Whoever stood in the way of either end or of the middle stops it.
    pub(super) fn hurled_meets(&mut self, l: &mut Lost, was: &Before) {
        let Some(seat) = sent_by(l).filter(|&seat| seat < self.seats()) else { return };
        if l.v.len() < HARMLESS { return; }
        let now = self.hurled_at(l, was.ends);
        let ways: [(V, V); 3] = std::array::from_fn(|k| (was.at[k], now[k]));
        let (from, v) = (was.at[0], l.v);
        let mut mobs = std::mem::take(&mut self.mobs);
        // The far end of a long one is still behind whoever throws it.
        let ahead = |m: &Mob| (m.x - from.0) * v.0 + (m.y - from.1) * v.1 > 0.;
        if let Some(met) = self.first_met(&mobs, &ways, THICK, ahead, |floor, at| nothing_between(floor, from, at)) {
            let (a, b) = ways[met.way];
            l.goes_by((l.at - was.mid) * (met.share - 1.));
            self.hurled_strikes(l, &mut mobs[met.who], a + (b - a) * met.share, seat);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// What it does to somebody, there: by its weight and its speed, and by what of it leads. It does that once.
    fn hurled_strikes(&mut self, l: &mut Lost, m: &mut Mob, at: V, seat: usize) {
        let (v, mass) = (l.v, weight(l.figure, &l.body));
        let dir = v.norm();
        let mut wear = l.wear.take();
        // A gun that is not fired is a club, whatever its barrel looks like. See `wields`.
        let club = wear.as_ref().and_then(|w| w.arm).is_some_and(|(w, _)| w.info().balls > 0);
        // Ice has an edge too, and what a blade of something that runs is let into is iron.
        let runs = wear.as_ref().and_then(|w| w.made).is_some_and(crate::uniques::fills_itself);
        let piece = Piece::of(l.figure, l.body.clone()).filter(|p| (p.edged() || runs) && !club);
        if let Some(w) = wear.as_deref_mut() { self.lends(w); }
        let bites = self.bites();
        let hammer = self.player.gear.bound.hone(self.player.weapon).is_some_and(|h| h.blunt);
        let force = piece.map_or(Force { weight: mass / BLADE, ..Force::BLUNT }, |p| leads(l, &p, dir, runs)).dulled(if hammer { 0. } else { bites });
        let much = mass * v.dot(v) / HARMS;
        let share = force.edge + force.point + force.blunt * lerp(CLUBS.0, CLUBS.1, (force.weight / HEAD).smaller(1.));
        let harm = ((much * share).round() as i32).clamp(1, MOST);
        let first = self.events.len();
        let was = (self.sim.force.replace(force), self.sim.edge.replace((bites, 0.)));
        self.wound_from_seat(m, harm, dir.1.arctangent2(dir.0), mass * v.len() / SHOVES, Cut::Ball { eye: at - V(0., 0., m.z) - dir * EYE, dir }, seat);
        (self.sim.force, self.sim.edge) = was;
        let stopped = self.events[first..].iter().any(|e| matches!(e.kind, Ev::Blocked | Ev::Splits));
        // What a blade was dipped in goes in with the blade, and not with the flat or the butt of it.
        if force.edge + force.point > force.blunt && !stopped { self.coat_lands(m, false); }
        if let Some(w) = wear.as_deref_mut() { self.lends(w); }
        l.wear = wear;
        // A point that goes in where nothing is hard is hardly heard.
        let soft = if stopped || m.armour() > 0. { 0. } else { force.point };
        self.noise(at.0, at.1, much * RINGS * (1. - HUSHED * soft), true);
        // What went in drops there. What did not comes back off them.
        let back = force.blunt * REBOUNDS;
        (l.v, l.spin) = (V(-v.0 * back, -v.1 * back, 0.), l.spin * back);
        spent(l);
    }
    /// The work on a loose weapon stands in for that on the one in hand while somebody asks after it. The same once more puts both back.
    fn lends(&mut self, wear: &mut Wear) {
        let k = self.player.weapon as usize;
        self.player.loot.lends(self.player.weapon, &mut wear.made);
        let g = &mut self.player.gear;
        std::mem::swap(&mut g.dull[k], &mut wear.dull);
        std::mem::swap(&mut g.blades[k], &mut wear.blade);
        std::mem::swap(&mut g.irons.temper[k], &mut wear.temper);
        std::mem::swap(&mut g.bound.edges[k], &mut wear.edge);
        std::mem::swap(&mut g.bound.coats[k], &mut wear.coat);
    }
}
