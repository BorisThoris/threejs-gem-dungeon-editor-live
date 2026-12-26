//! Where the edge in the player's hand meets a body. The arm is seen from the eye, and at every moment what it holds covers a line of
//! what one sees, from the hand to its end. What that line goes over, and what is no further off than the weapon is long there, is
//! touched, and nothing else is: the rules ask the same hold the picture is made from. See `gem_matter::hands`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::{Weapon, ether::Cut, wield::Hand};
use crate::state::{Mob, World};
use crate::tuning::{EYE_H, contact::*};
use gem_matter::{Act, Figure, Part, R, V, Zone, plan, pose};
use std::sync::OnceLock;

/// What a blow of the player's own is doing, from the moment they begin it. `lean`: how far the arm goes out of its way to the right and up, to
/// what it is meant for. `hold`: how much longer it sticks in what it met. `back`: how much of it was stopped, 0 to 1.
/// `met`: when that was, in seconds of the blow; 0 as long as it has met nobody.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing { pub lean: (f32, f32), pub hold: f32, pub back: f32, pub met: f32 }
crate::pack::pack!(Swing { lean, hold, back, met });
impl Swing {
    /// Whether what it met throws it back, and it does not go on through.
    pub fn bounces(&self) -> bool { self.met > 0. && self.back > BOUNCES }
}

/// The place where an edge met somebody, which way it was going there, how far off its end was, and what became of it: how much of the
/// blow was stopped, 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Touch { pub at: V, pub way: V, pub far: f32, pub stopped: f32, /// How far through the swing that was.
    pub when: f32 }

/// The line a weapon covers at one moment of its swing: from the hand and to its end, so far to the right and up at one tile ahead.
#[derive(Clone, Copy)]
struct Line { hand: (f32, f32), tip: (f32, f32) }
/// From where it is drawn back to until it is through.
const FROM: f32 = 2. / 7.;
const TO: f32 = 4. / 7.;
/// Where the picture has the blow land.
const LANDS: f32 = 3. / 7.;

struct Path { lines: [Line; STEPS + 1], grips: [(V, R); STEPS + 1], end: V }
fn line((at, turn): (V, R), end: V, length: f32, width: f32) -> Line {
    let on = |v: V| (v.1 / v.0.larger(0.1) * SEEN, v.2 / v.0.larger(0.1) * SEEN);
    Line {
        hand: on(at + turn.go(V(0., 0., GUARD * length))),
        tip: on(at + turn.go(V(end.0 * width, end.1 * width, end.2 * length))),
    }
}
fn path(f: Figure, act: Act) -> &'static Path {
    static ALL: [[OnceLock<Path>; 2]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 2] }; Figure::ALL.len()];
    ALL[f as usize][usize::from(act == Act::Open)].get_or_init(|| {
        let mut parts: Vec<Part> = vec![];
        // The end of it is the mean of what is furthest from the hand.
        pose(f, act, LANDS, &mut parts);
        let (at, turn) = gem_matter::hands::grip(f, act, LANDS);
        let held: Vec<V> = plan(f).slots.iter().filter(|s| s.zone == Zone::Held).map(|s| turn.back(parts[s.part as usize].put(s.at) - at)).collect();
        let long = held.iter().map(|v| v.2).fold(0., Alike::larger);
        let end = held.iter().filter(|v| v.2 > long - END).fold((V::default(), 0.), |a, v| (a.0 + *v, a.1 + 1.));
        let end = end.0 * (1. / Alike::larger(end.1, 1.));
        let grips = std::array::from_fn(|k| gem_matter::hands::grip(f, act, FROM + (TO - FROM) * k as f32 / STEPS as f32));
        Path { lines: grips.map(|grip| line(grip, end, 1., 1.)), grips, end }
    })
}
/// The eye's own ways: ahead, to the right, up.
#[derive(Clone, Copy)]
struct Eye { at: V, ahead: V, right: V, up: V }

fn hand_side(hand: Hand) -> f32 { if hand == Hand::Left { -1. } else { 1. } }

fn off(l: &Line, p: (f32, f32)) -> f32 { (l.tip.0 - l.hand.0) * (p.1 - l.hand.1) - (l.tip.1 - l.hand.1) * (p.0 - l.hand.0) }
fn along(l: &Line, p: (f32, f32)) -> f32 {
    let (x, y) = (l.tip.0 - l.hand.0, l.tip.1 - l.hand.1);
    ((p.0 - l.hand.0) * x + (p.1 - l.hand.1) * y) / (x * x + y * y).larger(1e-4)
}

impl World {
    /// What stops the weapon at the height of its grip.
    fn arm_space(&self, face: f32, reach: f32) -> f32 {
        let p = &self.player;
        let h = p.z + EYE_H - HAND_DROP;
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
        self.shard_along(p.x, p.y, face, far, h - f.ground_at(p.x, p.y) - (EYE_H - 0.1)).map_or(far, |(_, at)| at.smaller(far))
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
        self.player.arms.rings();
        self.emit(crate::Ev::Clang, x, y, GUARD_REBUFF);
        self.noise(x, y, crate::tuning::noise::HIT, true);
        self.say("There is no room for that swing.");
        true
    }

    /// The arm that is drawn, if it sweeps an edge.
    fn sweeps(&self) -> Option<(Figure, Act)> {
        let p = &self.player;
        let w = p.weapon;
        if p.thrusts() || p.points_first() || w.info().balls > 0 || p.arms.casting || p.arms.beat >= 2 || w == Weapon::Bow { return None; }
        Some((p.gear.like(w).arm(), p.blow_motion(w)))
    }
    fn eye_on(&self, ground: f32, lean: (f32, f32)) -> Eye {
        let ((s, c), (up, flat)) = ((self.player.face + lean.0).sine_cosine(), (self.sim.pitch + lean.1).sine_cosine());
        Eye { at: V(self.player.x, self.player.y, EYE_H - 0.1 + if self.floor.tall { self.player.z - ground } else { 0. }), ahead: V(c * flat, s * flat, up), right: V(-s, c, 0.), up: V(-c * up, -s * up, flat) }
    }
    /// Which places of it are to be met, in the world, and whether that is one of its limbs.
    fn bones_of(&mut self, m: &Mob, to: &mut Vec<(V, bool)>) {
        let f = m.figure();
        m.stand(1., &mut self.sim.pose, &mut self.sim.spare);
        let p = plan(f);
        to.clear();
        to.extend(p.slots.iter().enumerate().filter(|(i, s)| m.body.skin.get(*i).is_none_or(|k| k.held) && !matches!(s.zone, Zone::Held | Zone::Loose)).map(|(_, s)| (self.sim.pose[s.part as usize].put(s.at), matches!(s.zone, Zone::ArmL | Zone::ArmR | Zone::LegL | Zone::LegR))));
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
        ASTRAY.iter().map(|up| (lean.0, lean.1 + up)).find(|l| self.touches(m, reach, *l, (FROM, TO)).is_some()).unwrap_or(lean)
    }
    /// Where the blow meets `m`, between two moments of it: the first place it goes over that it is long enough for.
    pub(crate) fn touches(&mut self, m: &Mob, reach: f32, lean: (f32, f32), (from, to): (f32, f32)) -> Option<Touch> {
        let (figure, motion) = self.sweeps()?;
        let path = path(figure, motion);
        let w = self.player.weapon;
        let (length, width) = crate::make::proportions(w, self.player.loot.get(w));
        let shaped;
        let line = if (length, width) == (1., 1.) { &path.lines } else {
            shaped = path.grips.map(|grip| line(grip, path.end, length, width));
            &shaped
        };
        let mut spots = std::mem::take(&mut self.sim.spots);
        self.bones_of(m, &mut spots);
        let mut e = self.eye_on(m.z, lean);
        if self.player.weapon_hand() == crate::wield::Hand::Left { e.right = e.right * -1.; }
        let k = |u: f32| ((u - FROM) / (TO - FROM) * STEPS as f32).clamp(0., STEPS as f32);
        let (a, b) = (k(from).floor() as usize, k(to).ceil() as usize);
        let long = |v: f32| ARM + (reach + GIVES - ARM) * v.clamp(0., 1.);
        let seen = |v: &V| { let d = *v - e.at; let x = d.dot(e.ahead); (x > 0.1).then(|| ((d.dot(e.right) / x, d.dot(e.up) / x), d.len())) };
        // An arm in its way does not take a blow that is meant for the rest: it goes through that as well.
        let met = [false, true].into_iter().find_map(|limbs| (a..b).find_map(|k| {
            let (l, n) = (&line[k], &line[k + 1]);
            let mut first: Option<(V, f32)> = None;
            for (v, _) in spots.iter().filter(|v| v.1 == limbs) {
                let Some((p, d)) = seen(v) else { continue };
                if off(l, p) * off(n, p) > 0. { continue; }
                let on = along(n, p);
                if !(0. ..=1.).contains(&on) || d > long(on) { continue; }
                // Of what it goes over in that moment, the nearest is met: one place, for between a helmet and a shoulder there is only the throat.
                if first.is_none_or(|f| d < f.1) { first = Some((*v, d)); }
            }
            let at = first?.0;
            let on = along(n, seen(&at)?.0).clamp(0., 1.);
            // When it is over that place, and not the middle of that moment: it is at its fastest there.
            let (was, is) = (off(l, seen(&at)?.0), off(n, seen(&at)?.0));
            let part = if was * is < 0. { was / (was - is) } else { 1. };
            let place = |l: &Line| (l.hand.0 + (l.tip.0 - l.hand.0) * on, l.hand.1 + (l.tip.1 - l.hand.1) * on);
            let (p, q) = (place(l), place(n));
            let way = e.right * (q.0 - p.0) + e.up * (q.1 - p.1);
            // It goes into it as well as across: the arm is thrown forward.
            let way = (way * (1. / way.len().larger(1e-4)) + e.ahead * INTO).norm();
            Some(Touch { at, way, far: long(1.), stopped: 0., when: FROM + (TO - FROM) * (k as f32 + part) / STEPS as f32 })
        }));
        self.sim.spots = spots;
        met
    }
    /// The cut that goes on from there: through the eye, the place, and along the way of the blade.
    pub(crate) fn cuts_from(&self, m: &Mob, t: &Touch) -> Cut {
        let eye = self.eye_on(m.z, (0., 0.)).at;
        let n = t.way.cross(t.at - eye);
        Cut::Blade { eye, normal: if n.len() > 1e-4 { n.norm() } else { V(0., 0., 1.) } }
    }
    /// How far through its swing the weapon is, as it is drawn.
    fn swung(&self) -> f32 {
        let ((wind, back), t) = (self.player.swing_times(), self.player.act_t);
        (if t < wind { t / wind * LANDS } else { LANDS + (t - wind) / back.larger(0.1) * (1. - LANDS) }).smaller(TO)
    }
    /// Whether the weapon comes down already, before the moment it lands in if there is nobody in its way.
    pub(crate) fn blade_comes(&self) -> bool { self.sweeps().is_some() && self.player.act_t >= self.player.swing_times().0 * FROM / LANDS }
    /// Whether anybody is near enough for the blow at all.
    fn in_reach(&self, m: &Mob, reach: f32, arc: f32) -> bool {
        let near = crate::tuning::falls::STRIKES;
        if !m.fightable() || m.h > 1.2 || !(near.0..=near.1).contains(&(self.mob_above(m) + if self.floor.tall { m.h } else { 0. })) { return false; }
        let (dx, dy) = (m.x - self.player.x, m.y - self.player.y);
        let d = dx.hypotenuse(dy) - m.girth();
        d <= reach && (d <= 0.3 || crate::sim::angle_gap(dy.arctangent2(dx), self.player.face) <= arc.to_radians() + m.girth() - 0.35) && crate::nav::clear(&self.floor, self.player.x, self.player.y, m.x, m.y, false)
    }
    /// A step of a blow that has begun: the arm goes to whoever it is meant for. Says whether it is time: when it touches somebody, when it is
    /// through, or when there is nobody to touch.
    pub(crate) fn swing_step(&mut self, landing: bool) -> bool {
        if self.sweeps().is_none() { self.player.swing.lean = (0., 0.); return landing; }
        let (reach, arc, damage) = self.player.stroke_span();
        let (reach, _) = self.with_what_is_left(reach, damage + self.cuts());
        let mobs = std::mem::take(&mut self.mobs);
        let there: Vec<usize> = (0..mobs.len()).filter(|i| self.in_reach(&mobs[*i], reach, arc)).collect();
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let meant = there.iter().copied().min_by(|a, b| { let v = |i: &usize| crate::sim::angle_gap((mobs[*i].y - y).arctangent2(mobs[*i].x - x), face); v(a).against(&v(b)) });
        let now = self.swung();
        // Once it lands it goes where it goes.
        if now <= FROM + 0.02 || !landing { self.player.swing.lean = meant.map_or((0., 0.), |i| if gem_matter::bulky(mobs[i].figure()) { (0., 0.) } else { self.arm_finds(&mobs[i], reach) }); }
        let lean = self.player.swing.lean;
        let (wind, back) = self.player.swing_times();
        let landed = self.player.act_t >= wind;
        let first = if landing { there.iter().filter_map(|i| if Self::met_by_grain(&mobs[*i]) { self.touches(&mobs[*i], reach, lean, (FROM, now)).map(|t| t.when) } else { landed.then_some(now) }).reduce(Alike::smaller) } else { None };
        // It is there where it touched, and not wherever this step would have brought it.
        if let Some(when) = first.filter(|w| *w < now) {
            self.player.act_t = if when < LANDS { when / LANDS * wind } else { wind + (when - LANDS) / (1. - LANDS) * back };
        }
        let due = first.is_some() || landed && (there.is_empty() || now >= TO - 1e-3);
        self.mobs = mobs;
        due
    }
    /// Whether it has grains an edge can be asked about. What does not come apart, and what no blow goes through, is struck as a whole.
    pub(crate) fn met_by_grain(m: &Mob) -> bool { crate::ether::parts(m.kind) && !gem_matter::bulky(m.figure()) && !gem_matter::anatomy(m.figure()).sets }
    /// Everybody the blow touches on its whole way, and where. None: it is not that kind of blow, or not that kind of body.
    pub(crate) fn touch_of(&mut self, m: &Mob, reach: f32) -> Option<Option<Touch>> {
        if self.sweeps().is_none() || !Self::met_by_grain(m) { return None; }
        let lean = if self.player.act == crate::state::Act::Attack { self.player.swing.lean } else { self.arm_finds(m, reach) };
        Some(self.touches(m, reach, lean, (FROM, TO)))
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
        let force = ((of.row().edge - Flesh.row().edge) / (Iron.row().edge - Flesh.row().edge)).clamp(0., 1.);
        self.checks_hand(SURFACE_HOLD.0 + (SURFACE_HOLD.1 - SURFACE_HOLD.0) * force, SURFACE_BACK.0 + (SURFACE_BACK.1 - SURFACE_BACK.0) * force);
    }

    fn checks_hand(&mut self, hold: f32, stopped: f32) {
        let s = &mut self.player.swing;
        (s.hold, s.back, s.met) = (s.hold.larger(hold), s.back.larger(stopped), self.player.act_t.larger(1e-3));
    }

    /// The hand feels what it met: the weapon stands still in it for a moment, and so does whoever was struck. The world goes on.
    pub(crate) fn sticks(&mut self, m: &mut Mob, force: f32, stopped: f32) {
        let hold = HOLDS.0 + (HOLDS.1 - HOLDS.0) * force.clamp(0., 1.);
        self.checks_hand(hold, stopped);
        m.stuck = m.stuck.larger(hold);
        if let Some(l) = self.lost.iter_mut().rev().find(|l| l.owner == m.id && l.t == 0.) && let Some(l) = &mut l.limp { l.waits = hold; }
    }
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
