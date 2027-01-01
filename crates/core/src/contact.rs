//! Where the edge in the player's hand meets a body. The arm is seen from the eye, and at every moment what it holds covers a line of
//! what one sees, from the hand to its end. What that line goes over, and what is no further off than the weapon is long there, is
//! touched, and nothing else is: the rules ask the same hold the picture is made from. See `gem_matter::hands`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::{Weapon, ether::Cut, wield::Hand};
use crate::state::{Mob, World};
use crate::tuning::contact::*;
use gem_matter::{Act, Figure, Part, R, Slot, Stuff, V, Zone, plan, pose};
use std::{f32::consts::TAU, sync::OnceLock};

/// What a blow of the player's own is doing, from the moment they begin it. `lean`: how far the arm goes out of its way to the right and up, to
/// what it is meant for. `hold`: how much longer it sticks in what it met. `back`: how much of it was stopped, 0 to 1.
/// `met`: when that was, in seconds of the blow; 0 as long as it has met nobody.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing { pub lean: (f32, f32), pub hold: f32, pub back: f32, pub met: f32 }
crate::pack::pack!(Swing { lean, hold, back, met });
impl Swing {
    /// Whether what it met throws it back, and it does not go on through.
    pub fn bounces(&self) -> bool { self.met > 0. && self.back > BOUNCES }

    /// The share of the recovery left after the edge was stopped.
    pub fn rebound_left(&self, age: f32, wind: f32, recover: f32) -> Option<f32> {
        if !self.bounces() || age <= self.met { return None; }
        Some(1. - ((age - self.met) / (wind + recover - self.met).larger(0.1)).clamp(0., 1.))
    }

    /// The displayed stroke runs back from the actual contact when the edge rebounds.
    pub fn rebound(&self, age: f32, wind: f32, recover: f32, lands: f32) -> Option<f32> {
        let left = self.rebound_left(age, wind, recover)?;
        let met = if self.met < wind { self.met / wind * lands }
            else { lands + (self.met - wind) / recover * (1. - lands) };
        Some(met * left.raised(3))
    }
}

/// The place where an edge met somebody, which way it was going there, how far off its end was, and what became of it: how much of the
/// blow was stopped, 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Touch { pub at: V, pub way: V, pub far: f32, pub stopped: f32, /// How far through the swing that was.
    pub when: f32 }

/// What the blow under way has met, for whoever draws it. No rule reads it, and it is in no save.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Struck {
    /// Where, in the world, if one place of it is known, and how far along the edge that is, 0 to 1.
    pub at: Option<V>, pub along: f32,
    /// The stuff that was met, and that of the edge.
    pub on: Stuff, pub by: Stuff,
    /// Whether it is somebody, who gives way, and not a part of the place.
    pub gives: bool,
}

/// What stopped the ordinary cut, before anything is wounded or broken.
pub(crate) enum EdgeStrike { Legacy, Clear, Body(u32, Touch), Prop(usize, Touch) }


/// The line a weapon covers at one moment of its swing: from the hand and to its end, so far to the right and up at one tile ahead.
#[derive(Clone, Copy)]
struct Line { hand: (f32, f32), tip: (f32, f32) }
/// From where it is drawn back to until it is through.
const FROM: f32 = gem_matter::hands::LIVE_SPAN.0;
const TO: f32 = gem_matter::hands::LIVE_SPAN.1;
/// Where the picture has the blow land.
pub(crate) const LANDS: f32 = gem_matter::hands::BLOW_LANDS;

fn stroke_span(act: Act) -> (f32, f32) { gem_matter::hands::live_span(act) }

struct Path { lines: [Line; STEPS + 1], grips: [(V, R); STEPS + 1], end: V }
fn seen(v: V) -> (f32, f32) { (v.1 / v.0.larger(0.1) * SEEN, v.2 / v.0.larger(0.1) * SEEN) }

fn tip((at, turn): (V, R), end: V, length: f32, width: f32) -> V {
    at + turn.go(V(end.0 * width, end.1 * width, end.2 * length))
}

/// The foot of an edge, a little before the hand, and its end.
fn ends(grip @ (at, turn): (V, R), end: V, length: f32, width: f32) -> [V; 2] {
    [at + turn.go(V(0., 0., GUARD * length * end.2.signum())), tip(grip, end, length, width)]
}
fn line(grip: (V, R), end: V, length: f32, width: f32) -> Line {
    let [hand, tip] = ends(grip, end, length, width).map(seen);
    Line { hand, tip }
}
/// Both ends of the edge at a moment of a stroke, before the eye as the figure has them. The line of the rules goes through them, and whoever
/// draws an arm of their own puts the weapon on it. The view widens what is held by `SEEN`, which is not in this.
pub fn edge(f: Figure, act: Act, u: f32, length: f32, width: f32) -> [V; 2] {
    ends(gem_matter::hands::grip(f, act, u), path(f, act).end, length, width)
}
fn path(f: Figure, act: Act) -> &'static Path {
    static ALL: [[OnceLock<Path>; 7]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 7] }; Figure::ALL.len()];
    let stroke = match act { Act::Open => 1, Act::Charge => 2, Act::Stir => 3, Act::Dive => 4, Act::Reap => 5, Act::Fell => 6, _ => 0 };
    ALL[f as usize][stroke].get_or_init(|| {
        let mut parts: Vec<Part> = vec![];
        // The end of it is the mean of what is furthest from the hand.
        pose(f, act, LANDS, &mut parts);
        let (at, turn) = gem_matter::hands::grip(f, act, LANDS);
        let held: Vec<V> = plan(f).slots.iter().filter(|s| s.zone == Zone::Held).map(|s| turn.back(parts[s.part as usize].put(s.at) - at)).collect();
        let rank = |v: &V| match (f, act) {
            (Figure::ArmSpear, Act::Stir) => -v.2,
            (Figure::ArmPick, Act::Attack) => v.0,
            _ => v.2,
        };
        let depth = if f == Figure::ArmPick && act == Act::Attack { END * 0.5 } else { END };
        let long = held.iter().map(rank).fold(0., Alike::larger);
        let end = held.iter().filter(|v| rank(v) > long - depth).fold((V::default(), 0.), |a, v| (a.0 + *v, a.1 + 1.));
        let end = end.0 * (1. / Alike::larger(end.1, 1.));
        let (from, to) = stroke_span(act);
        let grips = std::array::from_fn(|k| gem_matter::hands::grip(f, act, from + (to - from) * k as f32 / STEPS as f32));
        Path { lines: grips.map(|grip| line(grip, end, 1., 1.)), grips, end }
    })
}
/// The eye's own ways: ahead, to the right, up.
#[derive(Clone, Copy)]
struct Eye { at: V, ahead: V, right: V, up: V }

/// The line of a thrust at extension. Heights are relative to the object being tested.
#[derive(Clone, Copy)]
pub(crate) struct Point { eye: V, dir: V, far: f32 }

impl Point {
    pub(crate) fn segment(from: V, to: V) -> Self {
        let span = to - from;
        let far = span.len();
        Self { eye: from, dir: span * (1. / far.larger(1e-6)), far }
    }

    /// The fraction of the finite segment at which it first enters the sphere.
    pub(crate) fn enters(self, at: V, radius: f32) -> Option<f32> {
        let d = at - self.eye;
        let along = d.dot(self.dir);
        if along > self.far + radius || along < -radius { return None; }
        let off = d - self.dir * along;
        let inside = radius * radius - off.dot(off);
        if inside < 0. { return None; }
        let depth = inside.sqrt();
        let first = (along - depth).larger(0.);
        (along + depth >= 0. && first <= self.far).then(|| first / self.far.larger(1e-6))
    }

    pub(crate) fn on(self, ground: f32) -> Self { Self { eye: self.eye - V(0., 0., ground), ..self } }

    fn meets(self, spots: impl Iterator<Item = V>, radius: f32, mut clear: impl FnMut(V) -> bool) -> Option<Touch> {
        spots.filter_map(|at| {
            let d = at - self.eye;
            let along = d.dot(self.dir);
            if along < 0. { return None; }
            let off = (d - self.dir * along).len();
            if off > radius { return None; }
            let first = (along - (radius * radius - off * off).larger(0.).sqrt()).larger(0.);
            (first <= self.far && clear(at)).then_some(Touch { at, way: self.dir, far: first, stopped: 0., when: LANDS })
        }).min_by(|a, b| a.far.against(&b.far))
    }

    pub(crate) fn height(self) -> f32 { self.eye.2 }

    pub(crate) fn distance(self, touch: &Touch) -> f32 { touch.far * self.dir.0.hypotenuse(self.dir.1) }

    pub(crate) fn cut(self, ground: f32) -> Cut { Cut::Ball { eye: self.on(ground).eye, dir: self.dir } }
}
fn hand_side(hand: Hand) -> f32 { if hand == Hand::Left { -1. } else { 1. } }


impl Mob {
    /// Whose outline depends on the pose or the parts it has left at this moment.
    pub(crate) fn posed_contact(&self) -> bool {
        if !crate::ether::parts(self.kind) { return false; }
        if matches!(self.mode, crate::Mode::Sleep | crate::Mode::Down | crate::Mode::Rise | crate::Mode::Kneel)
            || !self.flies() && gem_matter::has(self.figure(), gem_matter::Can::Fly)
            || self.limp.as_ref().is_some_and(|l| l.holds < crate::tuning::footing::CONTROL) { return true; }
        !self.whole() && [Zone::Head, Zone::ArmL, Zone::ArmR, Zone::LegL, Zone::LegR].into_iter()
            .any(|z| self.body.share(z) < crate::tuning::footing::OUTLINE)
    }

    /// A fallen body can lie as far to the side as it stood high.
    pub(crate) fn contact_radius(&self) -> f32 {
        if self.posed_contact() {
            let (width, height) = plan(self.figure()).size;
            self.girth().larger(width.hypotenuse(height))
        } else { self.girth() }
    }

    pub(crate) fn contact_slots(&self) -> impl Iterator<Item = &Slot> { self.contact_grains().map(|(_, slot)| slot) }

    pub(crate) fn contact_grains(&self) -> impl Iterator<Item = (usize, &Slot)> { self.outline(self.posed_contact()) }

    /// The grains it has left without what it holds, and with what it wears if that is `clad`.
    fn outline(&self, clad: bool) -> impl Iterator<Item = (usize, &Slot)> {
        plan(self.figure()).slots.iter().enumerate().filter(move |&(i, s)|
            self.body.skin.get(i).is_none_or(|k| k.held) && s.zone != Zone::Held && (s.zone != Zone::Loose || clad && s.worn))
    }
}

fn off(l: &Line, p: (f32, f32)) -> f32 { (l.tip.0 - l.hand.0) * (p.1 - l.hand.1) - (l.tip.1 - l.hand.1) * (p.0 - l.hand.0) }
fn along(l: &Line, p: (f32, f32)) -> f32 {
    let (x, y) = (l.tip.0 - l.hand.0, l.tip.1 - l.hand.1);
    ((p.0 - l.hand.0) * x + (p.1 - l.hand.1) * y) / (x * x + y * y).larger(1e-4)
}

impl crate::Player {
    /// Keep a linked cut active until the modeled edge is through its path.
    pub(crate) fn attack_pose_time(&self) -> f32 {
        let (wind, back) = self.swing_times();
        if self.arms.hand_blow().is_some() { return wind + back; }
        // A staff that is worked gathers once its windup is over, and has its stroke still to come.
        if self.weapon == crate::data::Weapon::Staff && matches!(self.craft.spell.carrier, crate::powers::Carrier::Point | crate::powers::Carrier::Line) { return wind + back; }
        let through = || (stroke_span(self.blow_motion(self.weapon)).1 - LANDS) / (1. - LANDS) * back.larger(0.1) + crate::tuning::DT;
        if self.arms.beat >= 2 && !self.points_first() { return wind + through().larger(0.2); }
        // What the windup only draws back is over as much sooner after it, or the hands would be busy longer than they were. The edge still
        // gets to the end of its path.
        let drawn = self.drawn();
        wind + if drawn > 0. { through().clamp(0.2 - drawn, 0.2) } else { 0.2 }
    }

    /// The contact point travels with this weapon even after the other hand takes the lead.
    pub fn thrust_shape(&self) -> Option<Thrust> {
        let weapon = self.weapon;
        if self.arms.casting || !self.points_first() || self.gear.blades[weapon as usize].broke != crate::snaps::Broke::No { return None; }
        let act = self.blow_motion(weapon);
        match (weapon, act) {
            (Weapon::Spear, Act::Attack | Act::Open | Act::Charge)
            | (Weapon::Greatsword | Weapon::Knife, Act::Attack | Act::Charge)
            | (Weapon::Pick, Act::Attack) | (Weapon::Sword, Act::Open) | (Weapon::Found, Act::Attack | Act::Charge) => {}
            _ => return None,
        }
        let figure = self.gear.like(weapon).arm();
        let (length, width) = crate::make::proportions(weapon, self.shown(weapon));
        // What was taken up has an end of its own, and is thrust with that.
        let end = self.found().map_or_else(|| path(figure, act).end, |p| p.strikes);
        Some(Thrust { figure, act, end, length, width })
    }

    pub fn thrust_tip(&self, u: f32) -> Option<V> { Some(self.thrust_shape()?.tip(u)) }
}

#[derive(Clone, Copy)]
pub struct Thrust { figure: Figure, act: Act, end: V, length: f32, width: f32 }

impl Thrust {
    pub fn tip(self, u: f32) -> V {
        tip(gem_matter::hands::grip(self.figure, self.act, u), self.end, self.length, self.width)
    }
    /// From the hand to its end, as it is drawn: a length ahead, and to the right and up in the slopes of the view.
    fn shaft(self, u: f32) -> (V, V) {
        let of = |v: V| V(v.0, v.1 * SEEN, v.2 * SEEN);
        (of(gem_matter::hands::grip(self.figure, self.act, u).0), of(self.tip(u)))
    }
}

impl World {
    /// What stops the weapon at the height of its grip.
    fn arm_space(&self, face: f32, reach: f32) -> f32 {
        let p = &self.player;
        let h = p.z + p.eyes() - HAND_DROP;
        let rise = self.sim.pitch.tangent();
        let f = &self.floor;
        let (s, c) = face.sine_cosine();
        let mut far = crate::nav::shot(f, (p.x, p.y, h), (c, s, rise), reach).line();
        for t in f.things.iter().filter(|t| t.solid && !t.gone) {
            let (dx, dy) = (t.x - p.x, t.y - p.y);
            let (along, aside) = (dx * c + dy * s, dx * s - dy * c);
            if along < 0. || along - HAND_OBSTACLE > far || aside.abs() > HAND_OBSTACLE { continue; }
            let Some((figure, _)) = crate::props::stance(t) else { continue };
            let (width, height) = plan(figure).size;
            let r = (width * 0.5).smaller(HAND_OBSTACLE);
            let square = r * r - aside * aside;
            if square < 0. { continue; }
            let at = (along - square.sqrt()).larger(0.);
            let z = h + rise * at;
            let foot = f.foot_of(t) - self.prop(t.id).map_or(0., |p| p.sunk);
            if (foot..=foot + height).contains(&z) { far = far.smaller(at); }
        }
        self.shard_along(p.x, p.y, face, far, h).map_or(far, |hit| hit.along.smaller(far))
    }

    /// How far each weapon can be held out before the hands have to pull it in.
    pub fn weapon_clearance(&self, held: [bool; 2]) -> [f32; 2] {
        if !held.iter().any(|&out| out) { return [HAND_ROOM; 2]; }
        let face = self.player.face;
        let ahead = self.arm_space(face, HAND_ROOM);
        Hand::ALL.map(|hand| if held[hand.index()] && ahead > HAND_NEAR {
            self.arm_space(face + hand_side(hand) * HAND_SWEEP.to_radians(), ahead)
        } else if held[hand.index()] { ahead } else { HAND_ROOM })
    }

    /// A wide stroke needs room on the side it starts on. A blow straight into the wall can still strike it.
    pub(crate) fn catches_swing(&mut self, arc: f32) -> bool {
        if arc < ROOM_ARC || self.digs() > 0. { return false; }
        let (x, y, face, hand) = (self.player.x, self.player.y, self.player.face, self.player.weapon_hand());
        let sweep = hand_side(hand) * arc.smaller(ROOM_SWEEP).to_radians();
        let front = self.arm_space(face, SWING_ROOM);
        let caught = (1..=ROOM_TRACES).rev().find_map(|k| {
            let angle = face + sweep * k as f32 / ROOM_TRACES as f32;
            let far = self.arm_space(angle, front);
            (far < front).then_some((angle, far))
        });
        let Some((angle, far)) = caught else { return false; };
        let (x, y) = (x + (far + 0.01) * angle.cosine(), y + (far + 0.01) * angle.sine());
        self.checks_hand(SURFACE_HOLD.1, GUARD_REBUFF);
        let by = crate::blow::weighed(self.player.weapon).1;
        self.tells(Struck { at: None, along: MOSTLY_MEETS, on: gem_matter::Stuff::Stone, by, gives: false });
        self.player.arms.rings();
        self.emit(crate::Ev::Clang, x, y, GUARD_REBUFF);
        self.noise(x, y, crate::tuning::noise::HIT, true);
        self.say("There is no room for that swing.");
        true
    }

    /// The arm that is drawn, if it sweeps an edge.
    pub(crate) fn sweeps(&self) -> Option<(Figure, Act)> {
        let p = &self.player;
        let w = p.weapon;
        let motion = p.blow_motion(w);
        if p.thrusts() && !p.arms.charged() && motion != Act::Stir || p.points_first() || w.info().balls > 0 || p.arms.casting || w.uses_shafts() { return None; }
        Some((p.gear.like(w).arm(), motion))
    }
    /// The same point on the fitted weapon that draws its first-person thrust.
    pub(crate) fn thrust_point(&self, reach: f32) -> Option<Point> {
        let p = &self.player;
        let tip = seen(p.thrust_tip(LANDS)?);
        let e = self.eye_on(0., (0., 0.));
        let side = if p.weapon_hand() == crate::wield::Hand::Left { -tip.0 } else { tip.0 };
        let from = V(0., 0., COVER_SHOULDER + END);
        let to = (e.ahead + e.right * side + e.up * tip.1) * reach + from;
        Some(Point { eye: e.at - from, dir: to.norm(), far: to.len() + END })
    }

    /// Where the line actually met something, in the player's view. Keeps the pose
    /// on the line through the impact pause and carries that angle into recovery.
    pub(crate) fn follows_point(&mut self, point: Point, touch: &Touch) {
        if self.player.act != crate::Act::Attack { return; }
        let e = self.eye_on(0., (0., 0.));
        let at = point.eye + point.dir * touch.far - e.at;
        let ahead = at.dot(e.ahead).larger(ARM);
        let angle = |across: f32| (across / ahead).arctangent().clamp(-POINT_LEAN, POINT_LEAN);
        self.player.swing.lean = (angle(at.dot(e.right)), angle(at.dot(e.up)));
    }

    /// Up close, bring the point along the sight when there is a grain under it.
    pub(crate) fn sighted_thrust(&mut self, point: Point, reach: f32, mobs: &[Mob]) -> Point {
        let e = self.eye_on(0., (0., 0.));
        let sight = Point { eye: e.at, dir: e.ahead, far: point.far };
        let near = reach.smaller(POINT_SIGHT);
        let lined = mobs.iter().filter(|m| m.fightable() && Self::met_by_grain(m)).any(|m| {
            self.thrust_body(sight, m, near, 0.).is_some_and(|t| sight.distance(&t) <= near)
        });
        if lined { sight } else { self.passing_thrust(point, reach, mobs).unwrap_or(point) }
    }

    /// Where a thrust that lands beside everybody went through somebody on its way out or back: the line from the shoulder to the first
    /// grain that the drawn weapon met, and no further off than it lands. None if it lands on somebody or on something.
    fn passing_thrust(&mut self, point: Point, reach: f32, mobs: &[Mob]) -> Option<Point> {
        let shape = self.player.thrust_shape()?;
        let (x, y) = (self.player.x, self.player.y);
        let e = self.eye_on(0., (0., 0.));
        let side = hand_side(self.player.weapon_hand());
        let there = |v: V| e.at + e.ahead * v.0 + e.right * (v.1 * side) + e.up * v.2;
        let (from, to) = stroke_span(shape.act);
        let lines: [Point; PASSES + 1] = std::array::from_fn(|k| {
            let (hand, tip) = shape.shaft(from + (to - from) * k as f32 / PASSES as f32);
            Point::segment(there(hand), there(tip))
        });
        let mut pose = std::mem::take(&mut self.sim.pose);
        let stopped = self.floor.things.iter().filter(|t| t.solid && !t.gone && (t.x - x).hypotenuse(t.y - y) <= reach + crate::tuning::arms::WIDE)
            .any(|t| self.thrust_prop(point, t.id, &mut pose).flatten().is_some());
        self.sim.pose = pose;
        if stopped { return None; }
        let mut spots = std::mem::take(&mut self.sim.spots);
        let (mut first, mut lands): (Option<(usize, f32, V)>, bool) = (None, false);
        for m in mobs.iter().filter(|m| m.fightable() && Self::met_by_grain(m) && (m.x - x).hypotenuse(m.y - y) <= reach + m.contact_radius() + END) {
            // One pose for all the lines.
            self.bones_of(m, &mut spots);
            let ground = V(0., 0., if self.floor.tall { m.z } else { 0. });
            let near = plan(m.figure()).grain * COVER_GRAIN + END * 0.5;
            let meets = |line: Point| line.on(ground.2).meets(spots.iter().map(|(v, _)| *v), near, |at|
                (at.0 - x).hypotenuse(at.1 - y) <= reach && (at + ground - point.eye).len() <= point.far);
            lands = point.on(ground.2).meets(spots.iter().map(|(v, _)| *v), near, |_| true).is_some();
            if lands { break; }
            let Some((k, t)) = lines.iter().enumerate().find_map(|(k, line)| Some((k, meets(*line)?))) else { continue };
            if first.is_none_or(|(when, far, _)| k < when || k == when && t.far < far) { first = Some((k, t.far, t.at + ground)); }
        }
        self.sim.spots = spots;
        let (_, _, at) = first.filter(|_| !lands)?;
        let line = Point::segment(point.eye, at);
        Some(Point { far: (line.far + END).smaller(point.far), ..line })
    }

    pub(crate) fn thrust_body(&mut self, point: Point, m: &Mob, reach: f32, padding: f32) -> Option<Touch> {
        let (x, y) = (self.player.x, self.player.y);
        if (m.x - x).hypotenuse(m.y - y) > reach + m.contact_radius() + END { return None; }
        self.line_meets_body(point, m, padding, if self.floor.tall { m.z } else { 0. }, |_, _| true)
    }

    /// The first grain met in the pose that is seen, with room for the width of what strikes.
    pub(crate) fn line_meets_body(&mut self, point: Point, m: &Mob, padding: f32, ground: f32, mut clear: impl FnMut(&crate::map::Floor, V) -> bool) -> Option<Touch> {
        let mut spots = std::mem::take(&mut self.sim.spots);
        self.bones_of(m, &mut spots);
        let near = plan(m.figure()).grain * COVER_GRAIN + padding;
        let met = point.on(ground).meets(spots.iter().map(|(v, _)| *v), near, |at| clear(&self.floor, at + V(0., 0., ground)));
        self.sim.spots = spots;
        met
    }

    pub(crate) fn thrust_prop(&self, point: Point, i: usize, pose: &mut Vec<Part>) -> Option<Option<Touch>> {
        let t = &self.floor.things[i];
        let prop = self.prop(i);
        let f = crate::props::stand(t, prop.map_or(0., |p| p.sunk), pose)?;
        let plan = plan(f);
        let spots = plan.slots.iter().enumerate().filter(|(i, _)| prop.is_none_or(|p| p.body.skin[*i].held))
            .map(|(_, s)| pose[s.part as usize].put(s.at));
        let base = if self.floor.tall { self.floor.foot_of(t) } else { 0. };
        Some(point.on(base).meets(spots, plan.grain * COVER_GRAIN, |_| true))
    }

    /// The eye one sees by, which is where the camera stands. What the hand holds is aimed from there, bent low or not. Its height is told
    /// over ground that is so high.
    pub(crate) fn sight_eye(&self, ground: f32) -> V {
        let p = &self.player;
        V(p.x, p.y, p.eyes() + if self.floor.tall || p.moves_vertically() { p.z - ground } else { 0. })
    }

    fn eye_on(&self, ground: f32, lean: (f32, f32)) -> Eye {
        let ((s, c), (up, flat)) = ((self.player.face + lean.0).sine_cosine(), (self.sim.pitch + lean.1).sine_cosine());
        Eye { at: self.sight_eye(ground), ahead: V(c * flat, s * flat, up), right: V(-s, c, 0.), up: V(-c * up, -s * up, flat) }
    }
    /// Which places of it are to be met, in the world, and whether that is one of its limbs. What is worn is met before what is under it.
    fn bones_of(&mut self, m: &Mob, to: &mut Vec<(V, bool)>) {
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
        to.clear();
        to.extend(m.outline(true).map(|(_, s)| (self.sim.pose[s.part as usize].put(s.at), matches!(s.zone, Zone::ArmL | Zone::ArmR | Zone::LegL | Zone::LegR))));
    }
    /// How far the arm goes out of its way for `m`: not at all if one looks at some of it already.
    pub(crate) fn leans_to(&mut self, m: &Mob) -> (f32, f32) {
        let mut spots = std::mem::take(&mut self.sim.spots);
        self.bones_of(m, &mut spots);
        let e = self.eye_on(m.z, (0., 0.));
        let far = (m.x - e.at.0).hypotenuse(m.y - e.at.1).larger(0.3);
        let (low, high) = spots.iter().fold((f32::MAX, f32::MIN), |a, (v, _)| (a.0.smaller(v.2), a.1.larger(v.2)));
        self.sim.spots = spots;
        if low > high { return (0., 0.); }
        // The middle of what the blade goes through lies a little under where one looks.
        let looks = self.sim.pitch - UNDER;
        let (low, high) = (((low + (high - low) * SHINS) - e.at.2).arctangent2(far), ((high - (high - low) * CROWN) - e.at.2).arctangent2(far));
        let gap = ((m.y - e.at.1).arctangent2(m.x - e.at.0) - self.player.face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let wide = WIDE / far;
        (gap - gap.clamp(-wide, wide), (looks.clamp(low.smaller(high), high) - looks).clamp(-LEANS, LEANS))
    }
    /// The same, and past what is already gone of it: a hand finds something to strike, a little higher or lower.
    pub(crate) fn arm_finds(&mut self, m: &Mob, reach: f32) -> (f32, f32) {
        let lean = self.leans_to(m);
        // It stands as it did when the arm leant: its spots are still there.
        let spots = &self.sim.spots;
        ASTRAY.iter().map(|up| (lean.0, lean.1 + up)).find(|l| self.swept_spots(spots, self.eye_on(m.z, *l), reach, (FROM, TO)).is_some()).unwrap_or(lean)
    }
    /// Whoever was thrown out of their own stance before the arm chose its line straightens up while the weapon comes down, and the line goes with
    /// them for what is left of its way, as fast as an arm turns it and no faster. Nobody else is followed: whoever steps or leans aside of their
    /// own accord is missed.
    fn follows_thrown(&mut self, m: &Mob, reach: f32, (from, to): (f32, f32)) {
        if !Self::met_by_grain(m) || gem_matter::bulky(m.figure()) { return; }
        let (wind, back) = self.player.swing_times();
        let at = |u: f32| if u < LANDS { u / LANDS * wind } else { wind + (u - LANDS) / (1. - LANDS) * back.larger(0.1) };
        if !m.thrown_for(self.player.act_t - at(from)) { return; }
        let (was, left) = (self.player.swing.lean, (self.swung((self.player.act_t - crate::tuning::DT).larger(0.)).larger(from), to));
        let to_them = self.leans_to(m);
        // Whoever is through with staggering may take a step already, and that is their own.
        let to_them = (if m.mode == crate::Mode::Stagger { to_them.0 } else { was.0 }, to_them.1);
        let spots = &self.sim.spots;
        let meets = |lean: (f32, f32)| self.swept_spots(spots, self.eye_on(m.z, lean), reach, left).is_some();
        let Some(wants) = ASTRAY.iter().map(|up| (to_them.0, to_them.1 + up)).find(|l| meets(*l)) else { return };
        let (across, up) = (wants.0 - was.0, wants.1 - was.1);
        let ticks = ((at(to) - self.player.act_t) / crate::tuning::DT).larger(1.);
        let k = (1. / ticks).smaller(LINE_TURNS * crate::tuning::DT / across.hypotenuse(up).larger(1e-6));
        let lean = (was.0 + across * k, was.1 + up * k);
        if meets(lean) || !meets(was) { self.player.swing.lean = lean; }
    }
    /// Where the blow meets `m`, between two moments of it: the first place it goes over that it is long enough for.
    pub(crate) fn touches(&mut self, m: &Mob, reach: f32, lean: (f32, f32), span: (f32, f32)) -> Option<Touch> {
        let mut spots = std::mem::take(&mut self.sim.spots);
        self.bones_of(m, &mut spots);
        let met = self.swept_spots(&spots, self.eye_on(m.z, lean), reach, span);
        self.sim.spots = spots;
        met
    }

    fn swept_spots(&self, spots: &[(V, bool)], mut e: Eye, reach: f32, (from, to): (f32, f32)) -> Option<Touch> {
        let (figure, motion) = self.sweeps()?;
        let path = path(figure, motion);
        let w = self.player.weapon;
        let (length, width) = crate::make::proportions(w, self.player.shown(w));
        if self.player.weapon_hand() == crate::wield::Hand::Left { e.right = e.right * -1.; }
        if motion == Act::Dive { return turned_spots(spots, e, (reach, length, width), (from, to), path); }
        let shaped;
        let found = self.player.found().map(|p| p.strikes);
        let line = if (length, width) == (1., 1.) && found.is_none() { &path.lines } else {
            shaped = path.grips.map(|grip| line(grip, found.unwrap_or(path.end), length, width));
            &shaped
        };
        let k = |u: f32| ((u - FROM) / (TO - FROM) * STEPS as f32).clamp(0., STEPS as f32);
        let (a, b) = (k(from).floor() as usize, k(to).ceil() as usize);
        let long = |v: f32| ARM + (reach + GIVES - ARM) * v.clamp(0., 1.);
        let seen = |v: &V| { let d = *v - e.at; let x = d.dot(e.ahead); (x > 0.1).then(|| ((d.dot(e.right) / x, d.dot(e.up) / x), d.len())) };
        // An arm in its way does not take a blow that is meant for the rest: it goes through that as well.
        let between = |a: (f32, f32), b: (f32, f32), u: f32| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
        // Where each of them is seen is the same all the way along the blow.
        let seen: [Vec<_>; 2] = [false, true].map(|limbs| spots.iter().filter(|v| v.1 == limbs).filter_map(|(at, _)| seen(at).map(|s| (at, s))).collect());
        seen.iter().find_map(|seen| (a..b).find_map(|k| {
            let (l, n) = (&line[k], &line[k + 1]);
            let mut first: Option<(Touch, f32)> = None;
            for &(at, (p, d)) in seen {
                let (was, is) = (off(l, p), off(n, p));
                if was * is > 0. { continue; }
                let part = if was != is { was / (was - is) } else { 1. };
                let when = FROM + (TO - FROM) * (k as f32 + part) / STEPS as f32;
                if !(from..=to).contains(&when) { continue; }
                let crossing = Line { hand: between(l.hand, n.hand, part), tip: between(l.tip, n.tip, part) };
                let on = along(&crossing, p);
                if !(0. ..=1.).contains(&on) || d > long(on) { continue; }
                if first.is_some_and(|(t, far)| when > t.when || when == t.when && d >= far) { continue; }
                let (p, q) = (between(l.hand, l.tip, on), between(n.hand, n.tip, on));
                let way = e.right * (q.0 - p.0) + e.up * (q.1 - p.1);
                // The arm goes forward as well as across.
                let way = (way * (1. / way.len().larger(1e-4)) + e.ahead * INTO).norm();
                first = Some((Touch { at: *at, way, far: long(1.), stopped: 0., when }, d));
            }
            first.map(|(t, _)| t)
        }))
    }

    /// The solid furniture whose standing grains take the same sweep as a body does.
    pub(crate) fn edge_prop(&self, t: &crate::map::Thing) -> bool {
        use crate::map::{ThingKind, in_stone, is_alight, takes_blows};
        // Bars have their own rules for breaking and opening.
        t.kind != ThingKind::Bars && t.solid && !t.gone && takes_blows(t.kind) && !in_stone(t.kind) && !is_alight(t)
            && !crate::elder::is_elder(t.kind) && crate::props::stance(t).is_some() && self.level_with_thing(t)
    }

    /// Find a single place for the pause. The grain nearest the hand wins if two are met together.
    fn first_edge(&mut self, mobs: &[Mob], there: &[usize], (reach, arc): (f32, f32), lean: (f32, f32), (from, now): (f32, f32)) -> (Option<(f32, EdgeStrike)>, bool) {
        let mut first: Option<(f32, EdgeStrike, f32)> = None;
        let eye = self.eye_on(0., lean);
        let mut take = |t: Touch, ground: f32, hit: EdgeStrike| {
            let far = (t.at + V(0., 0., ground) - eye.at).len();
            if first.as_ref().is_none_or(|(when, _, d)| t.when < *when || t.when == *when && far < *d) {
                first = Some((t.when, hit, far));
            }
        };
        for &i in there {
            let m = &mobs[i];
            if !Self::met_by_grain(m) { continue; }
            if let Some(t) = self.touches(m, reach, lean, (from, now))
                && !self.behind_cover(m, Some(&t)) {
                take(t, if self.floor.tall { m.z } else { 0. }, EdgeStrike::Body(m.id, t));
            }
        }
        let props = self.swept_props(reach, arc, (from, TO));
        for &(i, hit) in &props {
            let ground = if self.floor.tall { self.floor.foot_of(&self.floor.things[i]) } else { 0. };
            if hit.when <= now { take(hit, ground, EdgeStrike::Prop(i, hit)); }
        }
        (first.map(|(t, hit, _)| (t, hit)), !props.is_empty())
    }

    /// The standing grains the blade passes through in this part of its swing.
    pub(crate) fn sweep_furniture(&mut self, reach: f32, arc: f32) -> Vec<(usize, Touch)> {
        let Some((_, motion)) = self.sweeps() else { return Vec::new(); };
        self.swept_props(reach, arc, stroke_span(motion))
    }

    fn swept_props(&mut self, reach: f32, arc: f32, span: (f32, f32)) -> Vec<(usize, Touch)> {
        let lean = self.player.swing.lean;
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spots = std::mem::take(&mut self.sim.spots);
        let mut hits = Vec::new();
        for t in self.floor.things.iter().filter(|t| self.edge_prop(t)) {
            let (dx, dy) = (t.x - self.player.x, t.y - self.player.y);
            if dx.hypotenuse(dy) > reach + COVER_WIDTH
                || arc < std::f32::consts::PI && crate::sim::angle_gap(dy.arctangent2(dx), self.player.face) >= arc
                || !crate::nav::clear(&self.floor, self.player.x, self.player.y, t.x, t.y, false) { continue; }
            let prop = self.prop(t.id);
            let Some(f) = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut pose) else { continue; };
            spots.clear();
            spots.extend(plan(f).slots.iter().enumerate().filter(|(i, _)| prop.is_none_or(|p| p.body.skin[*i].held))
                .map(|(_, s)| (pose[s.part as usize].put(s.at), false)));
            let ground = self.floor.foot_of(t);
            if let Some(hit) = self.swept_spots(&spots, self.eye_on(ground, lean), reach, span) { hits.push((t.id, hit)); }
        }
        self.sim.pose = pose;
        self.sim.spots = spots;
        hits
    }

    /// The cut that goes on from there: through the eye, the place, and along the way of the blade.
    pub(crate) fn cuts_from(&self, m: &Mob, t: &Touch) -> Cut {
        self.edge_cut(m.z, t)
    }
    pub(crate) fn edge_cut(&self, ground: f32, t: &Touch) -> Cut {
        let eye = self.eye_on(ground, (0., 0.)).at;
        let n = t.way.cross(t.at - eye);
        Cut::Blade { eye, normal: if n.len() > 1e-4 { n.norm() } else { V(0., 0., 1.) } }
    }
    /// How far through its swing the weapon is, as it is drawn.
    fn swung(&self, t: f32) -> f32 {
        let (wind, back) = self.player.swing_times();
        if t < wind { t / wind * LANDS } else { LANDS + (t - wind) / back.larger(0.1) * (1. - LANDS) }
    }
    /// Whether the weapon comes down already, before the moment it lands in if there is nobody in its way.
    pub(crate) fn blade_comes(&self) -> bool { self.sweeps().is_some_and(|(_, motion)| self.swung(self.player.act_t) >= stroke_span(motion).0) }
    /// Whether anybody is near enough for the blow at all.
    /// Whether the weapon by itself comes as far as that one, without the arm going along.
    pub(crate) fn long_enough(&self, m: &Mob, reach: f32) -> bool { (m.x - self.player.x).hypotenuse(m.y - self.player.y) - m.girth() <= reach }
    pub(crate) fn in_reach(&self, m: &Mob, reach: f32, arc: f32) -> bool {
        if !m.fightable() { return false; }
        let (dx, dy) = (m.x - self.player.x, m.y - self.player.y);
        if Self::met_by_grain(m) && m.posed_contact() && self.sweeps().is_some() {
            let d = dx.hypotenuse(dy);
            let r = m.contact_radius();
            return d.hypotenuse(self.mob_above(m) + m.h - self.player.eyes()) <= reach + r + GIVES
                && (d <= r || crate::sim::angle_gap(dy.arctangent2(dx), self.player.face) <= arc.to_radians() + (r / d).arcsine());
        }
        let near = crate::tuning::falls::STRIKES;
        if m.h > 1.2 || !(near.0..=near.1).contains(&(self.mob_above(m) + if self.floor.tall { m.h } else { 0. })) { return false; }
        let d = dx.hypotenuse(dy) - m.girth();
        // The arm goes along with an edge, and the grains say what it is long enough for. This only leaves out who is well away.
        let far = if self.sweeps().is_some() && Self::met_by_grain(m) { reach + GIVES } else { reach };
        d <= far && (arc >= 180. || d <= 0.3 || crate::sim::angle_gap(dy.arctangent2(dx), self.player.face) <= arc.to_radians() + m.girth() - 0.35) && crate::nav::clear(&self.floor, self.player.x, self.player.y, m.x, m.y, false)
    }
    /// A step of a blow that has begun: the arm goes to whoever it is meant for. Says whether it is time: when it touches somebody, when it is
    /// through, or when there is nobody to touch.
    pub(crate) fn swing_step(&mut self, landing: bool) -> Option<EdgeStrike> {
        let Some((_, motion)) = self.sweeps() else {
            self.player.swing.lean = (0., 0.);
            return landing.then_some(EdgeStrike::Legacy);
        };
        let span = stroke_span(motion);
        let committed = self.special_stroke();
        let light = matches!(self.player.weapon, Weapon::Sword | Weapon::Axe) && !committed;
        let (reach, arc, damage) = self.player.stroke_span();
        let (reach, _) = self.with_what_is_left(reach, damage + self.cuts());
        let mobs = std::mem::take(&mut self.mobs);
        let mut there: Vec<usize> = (0..mobs.len()).filter(|i| self.in_reach(&mobs[*i], reach, arc)).collect();
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        // Whoever is within the weapon's own length comes before whoever only the arm reaches.
        let meant = there.iter().copied().min_by(|a, b| { let v = |i: &usize| (!self.long_enough(&mobs[*i], reach), crate::sim::angle_gap((mobs[*i].y - y).arctangent2(mobs[*i].x - x), face)); let (a, b) = (v(a), v(b)); a.0.cmp(&b.0).then(a.1.against(&b.1)) });
        let now = self.swung(self.player.act_t).smaller(span.1);
        // Once it lands it goes where it goes.
        if motion == Act::Dive { self.player.swing.lean = (0., 0.); }
        else if now <= FROM + 0.02 || !landing { self.player.swing.lean = meant.map_or((0., 0.), |i| if gem_matter::bulky(mobs[i].figure()) { (0., 0.) } else { self.arm_finds(&mobs[i], reach) }); }
        if landing && motion != Act::Dive && let Some(i) = meant { self.follows_thrown(&mobs[i], reach, span); }
        let lean = self.player.swing.lean;
        if there.iter().any(|i| !self.long_enough(&mobs[*i], reach)) {
            let near: Vec<usize> = there.iter().copied().filter(|i| self.long_enough(&mobs[*i], reach)).collect();
            if near.iter().any(|i| !Self::met_by_grain(&mobs[*i]) || self.touches(&mobs[*i], reach, lean, span).is_some()) { there = near; }
        }
        let (wind, back) = self.player.swing_times();
        let landed = self.player.act_t >= wind;
        let (first, hit, prop) = if landing && light {
            let from = self.swung((self.player.act_t - crate::tuning::DT).larger(0.)).larger(FROM);
            let (met, prop) = self.first_edge(&mobs, &there, (reach, arc.to_radians()), lean, (from, now));
            let whole = landed && there.iter().any(|i| !Self::met_by_grain(&mobs[*i]));
            let (when, hit) = met.map_or((whole.then_some(now), EdgeStrike::Clear), |(when, hit)| (Some(when), hit));
            (when, hit, prop)
        } else {
            let when = if landing { there.iter().filter_map(|i| {
                let m = &mobs[*i];
                if !Self::met_by_grain(m) { return landed.then_some(now); }
                self.touches(m, reach, lean, (span.0, now)).filter(|t| !committed || !self.behind_cover(m, Some(t))).map(|t| t.when)
            }).reduce(Alike::smaller) } else { None };
            let props = if landing && committed { self.swept_props(reach, arc.to_radians(), span) } else { vec![] };
            let when = props.iter().map(|(_, t)| t.when).filter(|t| *t <= now).chain(when).reduce(Alike::smaller);
            (when, EdgeStrike::Legacy, !props.is_empty())
        };
        // It is there where it touched, and not wherever this step would have brought it.
        if let Some(when) = first.filter(|w| *w < now) {
            self.player.act_t = if when < LANDS { when / LANDS * wind } else { wind + (when - LANDS) / (1. - LANDS) * back };
        }
        let due = first.is_some() || landed && (there.is_empty() && !prop || now >= span.1);
        self.mobs = mobs;
        due.then_some(hit)
    }
    /// Whether it has grains an edge can be asked about. What does not come apart, and what no blow goes through, is struck as a whole.
    pub(crate) fn met_by_grain(m: &Mob) -> bool { crate::ether::parts(m.kind) && (!gem_matter::bulky(m.figure()) || m.posed_contact()) && !gem_matter::anatomy(m.figure()).sets }
    /// Everybody the blow touches on its whole way, and where. None: it is not that kind of blow, or not that kind of body.
    pub(crate) fn touch_of(&mut self, m: &Mob, reach: f32) -> Option<Option<Touch>> {
        let (_, motion) = self.sweeps()?;
        if !Self::met_by_grain(m) { return None; }
        let lean = if self.player.act == crate::state::Act::Attack { self.player.swing.lean } else { self.arm_finds(m, reach) };
        let touch = self.touches(m, reach, lean, stroke_span(motion));
        // A cut that crosses several turns the shoulders with it, as far as its arc goes, and not only to the first of them.
        let turns = motion != Act::Dive && crate::tuning::arms::follow(self.player.weapon, self.player.arms.beat).is_some_and(|q| q.6 > 1);
        if touch.is_some() || !turns { return Some(touch); }
        let aside = self.leans_to(m).0;
        Some(self.touches(m, reach, (aside, lean.1), stroke_span(motion)))
    }
    /// The solid grains between the hand and the place the blow would go through.
    pub(crate) fn behind_cover(&mut self, m: &Mob, touch: Option<&Touch>) -> bool {
        let p = &self.player;
        let ground = if self.floor.tall { m.z } else { 0. };
        let eye = self.eye_on(m.z, (0., 0.)).at + V(0., 0., ground);
        let at = touch.map_or_else(|| {
            let far = (m.x - p.x).hypotenuse(m.y - p.y);
            let high = (eye.2 + far * self.sim.pitch.tangent() - ground - m.h).clamp(COVER_HEIGHT.0, COVER_HEIGHT.1);
            V(m.x, m.y, ground + m.h + high)
        }, |t| t.at + V(0., 0., ground));
        let shoulder = eye - V(0., 0., COVER_SHOULDER);
        let way = at - shoulder;
        let width = V(way.0, way.1, 0.);
        let far = way.len();
        if far < ARM { return false; }
        if touch.is_some() && m.posed_contact() && !crate::nav::sees(&self.floor, (shoulder.0, shoulder.1, shoulder.2), (at.0, at.1, at.2), false) { return true; }
        let dir = way * (1. / far);
        let mut pose = std::mem::take(&mut self.sim.pose);
        let blocked = self.floor.things.iter().filter(|t| t.solid && !t.gone).any(|t| {
            let to = V(t.x - shoulder.0, t.y - shoulder.1, 0.);
            let along = to.dot(width) / width.dot(width).larger(1e-4);
            if !(0. ..=1.).contains(&along) || (to - width * along).len() > COVER_WIDTH { return false; }
            let prop = self.prop(t.id);
            let Some(f) = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut pose) else { return false };
            let plan = plan(f);
            let floor = if self.floor.tall { self.floor.foot_of(t) } else { 0. };
            let near = plan.grain * COVER_GRAIN;
            plan.slots.iter().enumerate().any(|(i, s)| {
                if prop.is_some_and(|p| !p.body.skin[i].held) { return false; }
                let d = pose[s.part as usize].put(s.at) + V(0., 0., floor) - shoulder;
                let k = d.dot(dir);
                (ARM..far).contains(&k) && (d - dir * k).len() <= near
            })
        });
        self.sim.pose = pose;
        blocked
    }

    /// What still stands after a blow catches the hand. Its grains say how much it gives back.
    pub(crate) fn meets_surface(&mut self, of: gem_matter::Stuff) {
        use gem_matter::Stuff::{Flesh, Iron};
        if self.player.act != crate::Act::Attack || self.player.swing.met > 0. { return; }
        let by = crate::blow::weighed(self.player.weapon).1;
        self.tells(Struck { at: None, along: MOSTLY_MEETS, on: of, by, gives: false });
        let force = ((of.row().edge - Flesh.row().edge) / (Iron.row().edge - Flesh.row().edge)).clamp(0., 1.);
        self.checks_hand(SURFACE_HOLD.0 + (SURFACE_HOLD.1 - SURFACE_HOLD.0) * force, SURFACE_BACK.0 + (SURFACE_BACK.1 - SURFACE_BACK.0) * force);
    }

    fn checks_hand(&mut self, hold: f32, stopped: f32) {
        let s = &mut self.player.swing;
        (s.hold, s.back, s.met) = (s.hold.larger(hold), s.back.larger(stopped), self.player.act_t.larger(1e-3));
    }

    /// What the blow under way has met so far, the first of them first. For the picture alone.
    pub fn blow_met(&self) -> &[Struck] { &self.sim.struck_by_blow }
    /// Keeps what a blow met in somebody: the grain that is nearest to the place, or the boards of a shield.
    pub(crate) fn tells_body(&mut self, m: &Mob, touch: Option<Touch>, met: crate::blow::Met, shielded: bool) {
        let on = if shielded { crate::groan::mostly(Figure::Shield) } else {
            touch.and_then(|t| {
                m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
                let pose = &self.sim.pose;
                m.outline(true).map(|(i, s)| (m.body.skin.get(i).map_or(s.stuff, |g| g.stuff), (pose[s.part as usize].put(s.at) - t.at).len())).min_by(|a, b| a.1.against(&b.1)).map(|g| g.0)
            }).unwrap_or(met.on)
        };
        let up = if self.floor.tall { m.z } else { 0. };
        let along = touch.map_or(MOSTLY_MEETS, |t| self.along_edge(t.at + V(0., 0., up)));
        self.tells(Struck { at: touch.map(|t| t.at + V(0., 0., up)), along, on, by: met.by, gives: true });
        if let Some(t) = touch {
            let kilos = self.player.gear.like(self.player.weapon).carry_kg() + crate::tuning::felt::ARM;
            self.feels(crate::felt::Felt::thrown(m.id, t.at + V(0., 0., up), t.way, (kilos, crate::tuning::felt::EDGE, crate::tuning::felt::DRAGS), on, met.by));
        }
    }
    fn tells(&mut self, s: Struck) { if self.sim.struck_by_blow.len() < KEEPS_STRUCK { self.sim.struck_by_blow.push(s); } }
    /// How far along its edge a weapon has to reach to touch that place.
    fn along_edge(&self, at: V) -> f32 {
        let far = (at - self.eye_on(0., (0., 0.)).at).len();
        ((far - ARM) / (self.player.stroke_span().0 + GIVES - ARM).larger(0.1)).clamp(0., 1.)
    }

    /// The hand feels what it met: the weapon stands still in it for a moment, and so does whoever was struck. The world goes on.
    pub(crate) fn sticks(&mut self, m: &mut Mob, force: f32, stopped: f32) {
        let hold = HOLDS.0 + (HOLDS.1 - HOLDS.0) * force.clamp(0., 1.);
        self.checks_hand(hold, stopped);
        m.stuck = m.stuck.larger(hold);
        if let Some(l) = self.lost.iter_mut().rev().find(|l| l.owner == m.id && l.t == 0.) && let Some(l) = &mut l.limp { l.waits = hold; }
    }
}

// During a full turn the point leaves the view, so measure it around the eye
// rather than projecting it onto the plane in front of the player.
fn turned_spots(spots: &[(V, bool)], e: Eye, (reach, length, width): (f32, f32, f32), (from, to): (f32, f32), path: &Path) -> Option<Touch> {
    let (begin, end) = gem_matter::hands::TURN_SPAN;
    let step = (end - begin) / STEPS as f32;
    let angle = gem_matter::hands::turn_angle;
    // The end is never nearer than the hand. Behind, it is drawn close under the eye, and the slope from there would bring the head down to
    // the floor.
    let heights = path.grips.map(|grip| {
        let end = tip(grip, path.end, length, width);
        let hand = grip.0.0.hypotenuse(grip.0.1).larger(ARM);
        (grip.0.2 / hand * SEEN, end.2 / end.0.hypotenuse(end.1).larger(hand) * SEEN)
    });
    let far = reach + GIVES;
    [false, true].into_iter().find_map(|limbs| {
        (0..STEPS).find_map(|i| {
            let at = begin + i as f32 * step;
            if at + step < from || at > to { return None; }
            let a = angle(at);
            let across = a - angle(at + step);
            let [h, n] = [heights[i], heights[i + 1]];
            let mut first: Option<(Touch, f32)> = None;
            for (p, _) in spots.iter().filter(|p| p.1 == limbs) {
                let d = *p - e.at;
                let (x, y) = (d.dot(e.ahead), d.dot(e.right));
                let dist = x.hypotenuse(y);
                if !(ARM..=far).contains(&dist) { continue; }
                let yaw = y.arctangent2(x);
                let travel = (a - yaw).rem_euclid(TAU);
                if travel > across { continue; }
                let part = travel / across.larger(1e-4);
                let when = at + step * part;
                if !(from..=to).contains(&when) { continue; }
                let along = (dist - ARM) / (far - ARM);
                let slope = |(grip, point): (f32, f32)| grip + (point - grip) * along;
                let z = (slope(h) + (slope(n) - slope(h)) * part) * dist;
                if (d.dot(e.up) - z).abs() > TURN_DEPTH { continue; }
                if first.is_some_and(|(t, d)| when > t.when || when == t.when && dist >= d) { continue; }
                let (s, c) = yaw.sine_cosine();
                let way = (e.ahead * (s + INTO * c) + e.right * (-c + INTO * s)).norm();
                first = Some((Touch { at: *p, way, far, stopped: 0., when }, dist));
            }
            first.map(|(t, _)| t)
        })
    })
}

#[test]
fn a_wall_catches_a_wide_swing_from_the_side() {
    let mut w = World::lab_walls(5, crate::map::Biome::Stone, 1);
    w.lab_stand(6.70, 8.5);
    w.equip(Weapon::Maul);
    w.player.face = 0.;
    assert!(w.weapon_clearance([true, false])[0] < HAND_ROOM * 0.5, "a weapon held toward the wall needs to pull in");
    let aim = Some(-std::f32::consts::FRAC_PI_2);
    let swing = |w: &mut World| {
        w.player.ready_at = 0.;
        w.step(&crate::Input { aim, attack: true, ..Default::default() });
        for _ in 0..65 {
            if w.events.iter().any(|e| e.kind == crate::Ev::Clang) { break; }
            w.step(&crate::Input { aim, ..Default::default() });
        }
    };
    let mut wide = w.clone();
    wide.lab_stand(5.5, 8.5);
    swing(&mut w);
    swing(&mut wide);
    assert!(w.events.iter().any(|e| e.kind == crate::Ev::Clang), "the shaft catches in the cramped stance");
    assert!(wide.events.iter().any(|e| e.kind == crate::Ev::Swing));
    assert!(wide.events.iter().all(|e| e.kind != crate::Ev::Clang), "a step away leaves room for the same swing");
}

#[test]
fn the_hand_next_to_the_wall_tucks_first() {
    let mut w = World::lab_walls(5, crate::map::Biome::Stone, 1);
    w.lab_stand(6.7, 8.5);
    w.player.face = -std::f32::consts::FRAC_PI_2;
    let [right, left] = w.weapon_clearance([true; 2]);
    assert!(right < left && left == HAND_ROOM, "right {right}, left {left}");
    w.player.face = std::f32::consts::FRAC_PI_2;
    let [right, left] = w.weapon_clearance([true; 2]);
    assert!(left < right && right == HAND_ROOM, "right {right}, left {left}");
}

/// How far from where the edge met a body a place in it counts as being: a gash is long the way the blade goes, shallow, and thin, and no deeper
/// than the blade is long.
pub(crate) fn wedge(t: &Touch, eye: V, normal: V, v: V) -> f32 {
    let d = v - t.at;
    let (long, thin) = (d.dot(t.way), d.dot(normal));
    let deep = d.dot(t.way.cross(normal));
    (long * long * LONG + deep * deep * DEEP + thin * thin * THIN).sqrt() + ((v - eye).len() - t.far).larger(0.) * 6.
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far through the swing the middle of the weapon's line first goes over a place in the view, if it does.
    fn passes(f: Figure, act: Act, p: (f32, f32)) -> Option<f32> {
        path(f, act).lines.windows(2).enumerate().find_map(|(k, l)| {
            let (a, b) = (off(&l[0], p), off(&l[1], p));
            if a * b > 0. || a == b { return None; }
            let u = a / (a - b);
            let mix = |a: (f32, f32), b: (f32, f32)| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            let at = along(&Line { hand: mix(l[0].hand, l[1].hand), tip: mix(l[0].tip, l[1].tip) }, p);
            (0. ..=1.).contains(&at).then_some(k as f32 + u)
        })
    }

    #[test]
    fn a_cut_from_above_meets_the_head_first_and_one_from_the_side_the_arm() {
        // Somebody as tall as the player and one tile ahead: their brow is level with the eye.
        const HEAD: (f32, f32) = (0., 0.);
        const CHEST: (f32, f32) = (0., -0.25);
        const RIGHT: (f32, f32) = (0.2, -0.25);
        const LEFT: (f32, f32) = (-0.2, -0.25);
        for (f, across) in [(Figure::ArmSword, Act::Charge), (Figure::ArmMaul, Act::Stir)] {
            let when = |act, p| passes(f, act, p).unwrap_or_else(|| panic!("{f:?} {act:?} never goes over {p:?}"));
            assert!(when(Act::Fell, HEAD) < when(Act::Fell, CHEST), "{f:?} comes down on the head");
            for arm in [LEFT, RIGHT] { assert_eq!(passes(f, Act::Fell, arm), None, "{f:?} comes down between the arms"); }
            assert!(when(Act::Reap, RIGHT) < when(Act::Reap, CHEST), "{f:?} from the right");
            assert!(when(across, LEFT) < when(across, CHEST), "{f:?} from the left");
            for act in [Act::Reap, across] { assert_eq!(passes(f, act, HEAD), None, "{f:?} {act:?} goes below the head"); }
        }
    }
}
