//! The arm before the eye worked out from its bones, joints and weight, for the weapons that can be held so: see `gem_matter::sinew`. Here is what
//! that needs from one picture to the next, and how it goes over into the arm as it is posed, which draws all the rest. The rules see nothing of it.

use super::{BLOW_LANDS, Fit, live_share, smooth, stroke_phase};
use gem_core::contact::{Struck, edge};
use gem_core::make::{Make, proportions};
use gem_core::tuning::{contact::SEEN, guard::DRAWN};
use gem_core::{Player, Weapon};
use gem_matter::hands::{LIVE_SPAN, grip};
use gem_matter::sinew::{Arms, Limb, guards::Sight, meets::{Contact, Met}, measure::{STEPS, UNIT}, plan::{Plan, Planning}, wields::{Wields, beats}};
use gem_matter::{Act as Do, Figure, Part, R, Stuff, V, aim, lerp};
use crate::weapon_mesh::Grown;

/// No more steps than this in one picture. After a longer pause the arms begin anew, or a slow picture would make the next one slower.
const MOST: usize = 24;
/// How long the arm takes to go over to the one that is posed, or back from it, in seconds.
const GOES_OVER: f32 = 0.12;
/// By this share of a windup it is over there, which is before the edge can touch anybody.
const OVER_BY: f32 = 0.6;
/// A blow that is caught comes against the middle of the blade with so many newton seconds, in so many seconds, and as much of it from the side.
/// Estimated: a kilogram of blade and arm at some six metres a second.
const CAUGHT: (f32, f32) = (6., 0.012);
const FROM_ASIDE: f32 = 0.5;
/// A blow that hurts turns the trunk by so many radians a second, if it comes wholly from one side. Estimated.
const JARS: f32 = 2.2;
/// The other hand is so far ahead of the spine and so far beside it, in metres. Estimated.
const OTHER: (f32, f32) = (0.45, 0.22);
/// How many bits of a plan are worked out in a picture while nothing is asked for, and how many when the blow has begun.
const AT_EASE: usize = 32;
const IN_HASTE: usize = 128;
/// A plan is not looked at before so many bits, and then again after so many more. A look costs as much as some hundred of them.
const LOOKED_AT: usize = 240;
const AND_AGAIN: usize = 96;
/// How long a weapon that was drawn back takes to its guard, in seconds, if it is not struck with.
const LETS_DOWN: f32 = 0.20;
/// By this share of the windup a blow has its plan, or it is drawn as it is posed.
const PLANNED_BY: f32 = 0.45;
/// Where the blade of a sword leaves its cross, along the figure's own.
const CROSS: f32 = 0.205;

/// What the weapon is doing in this picture. `Draws`: it is held back in the stroke it would make at once.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Does { Rests, Wards, Caught(f32), Draws, Strikes(Do) }
/// `age`: how long it has been at it, in seconds.
#[derive(Clone, Copy)]
pub(super) struct Now { pub does: Does, pub age: f32, pub wind: f32, pub recover: f32 }

#[derive(Clone, Copy, PartialEq)]
struct Key { act: Do, wind: f32, recover: f32 }
struct Made { key: Key, planning: Planning, bits: usize, looked: usize, sound: Option<Plan> }

/// Who drew the weapon in a picture.
#[derive(Clone, Copy, PartialEq, Default)]
enum By { #[default] Nobody, Pose, Sinews }

struct Holds { weapon: Weapon, made: Option<Make>, size: (f32, f32), held: Wields, grows: f32, arms: Arms, plans: Vec<Made> }
#[derive(Default)]
pub(super) struct Sinews {
    holds: Option<Holds>, share: f32, was: By, by: By,
    /// How far the arms are ahead of the last picture, in steps, and where they were one step before.
    ahead: f32, last: Option<(Limb, V, R)>,
    /// The blow it is in, how old that was in the last picture, whether it has struck something, and whether it is left to the pose.
    blow: Option<Do>, age: f32, struck: bool, left: bool,
    /// How far it was drawn back in a stroke that was then not struck, and how much of that is left.
    drawn: Option<(Key, f32, f32)>,
    /// What went over to the first that the last blow met.
    met: Option<Contact>,
    /// When its way home began and when the rules let the player act again.
    home: Option<(f32, f32)>,
}

/// The arm, where it has the weapon and how that is turned, how much of it is seen, and how much longer the blade is and from where on.
type Own = (Limb, V, R, f32, (f32, f32, f32));

/// What has come against the arm since the last picture, and what its own blow has met. `caught`: from which side a blow came that was turned aside
/// just now, -1 to 1. `hurt`: the same for one that did harm.
#[derive(Clone, Copy, Default)]
pub(super) struct Felt<'a> { pub struck: &'a [Struck], pub caught: Option<f32>, pub hurt: Option<f32> }

/// Where the arm has the weapon in this picture, in the eye's own space, and how much of it is seen so and not as it is posed.
#[derive(Clone, Copy)]
pub(super) struct Shown { pub at: V, pub turn: R, pub fit: Fit, grows: f32, cross: f32, bent: f32, own: Fit, pose: Fit, share: f32, along: V, limb: Limb, moved: V, shift: V }

impl Holds {
    fn new(f: Figure, weapon: Weapon, made: Option<Make>) -> Option<Holds> {
        let size = proportions(weapon, made);
        let (at, turn) = grip(f, Do::Attack, BLOW_LANDS);
        let ruled = edge(f, Do::Attack, BLOW_LANDS, size.0, size.1).map(|v| turn.back(v - at));
        let held = Wields::of(f, ruled, size.0, made.map_or(1., |m| m.stats(weapon).mass))?;
        let cross = CROSS * size.0;
        let grows = (held.tool.end.2 / UNIT - cross) / (ruled[1].2 - cross);
        Some(Holds { weapon, made, size, held, grows, arms: Arms::new(&held.tool, &held.rest, [1.; 2]), plans: vec![] })
    }
    fn plan(&self, key: Key) -> Option<&Plan> { self.plans.iter().find(|m| m.key == key).and_then(|m| m.sound.as_ref()) }
    /// Works on the plan of that stroke, and says whether there was anything to do.
    fn works(&mut self, key: Key, bits: usize) -> bool {
        let (held, size) = (self.held, self.size);
        let line = |u| line(held.f, key.act, u, size);
        let at = self.plans.iter().position(|m| m.key == key).unwrap_or_else(|| {
            // What another edge or another arm has made slower or quicker is a stroke of its own, and only the last few are kept.
            if self.plans.len() >= 8 { self.plans.remove(0); }
            self.plans.push(Made { key, planning: Planning::new(&held.tool, &held.rest, held.body(key.act), beats(key.wind, key.recover), [true; 2], line), bits: 0, looked: 0, sound: None });
            self.plans.len() - 1
        });
        let m = &mut self.plans[at];
        let done = m.planning.done();
        if done && m.looked == m.bits { return false; }
        if done || m.sound.is_none() && m.bits >= LOOKED_AT.max(m.looked + AND_AGAIN) {
            m.looked = m.bits;
            if m.planning.sound(line) { m.sound = Some(*m.planning.plan()); }
        } else { m.planning.work(bits); m.bits += bits; }
        true
    }
}

/// The line of the rules at a moment of a stroke as the eye sees it, and how the edge looks.
fn line(f: Figure, act: Do, u: f32, size: (f32, f32)) -> (Sight, V) {
    let wide = |v: V| V(v.0, v.1 * SEEN, v.2 * SEEN);
    let [foot, end] = edge(f, act, u, size.0, size.1).map(wide);
    (Sight { foot, end }, wide(grip(f, act, u).1.0))
}

/// The arm that holds it, and where that has it.
fn held_by(arms: &Arms) -> Option<(Limb, V, R)> { let haft = arms.haft(); Some((arms.limb(1)?, haft.at, haft.turn)) }

impl Sinews {
    pub fn forget(&mut self) { *self = Sinews::default(); }
    /// How far a hand on the other side of the trunk is carried along by what this arm has met, as the picture has it.
    pub fn shifts(&self, side: f32) -> V {
        let turned = self.holds.as_ref().map_or(0., |h| h.arms.jolted() * self.share);
        V(-turned * side * OTHER.1, turned * OTHER.0, 0.) * (1. / UNIT)
    }
    /// A new picture, in which nothing is drawn yet.
    pub fn begins(&mut self) { (self.was, self.by) = (self.by, By::Nobody); }
    /// The weapon is drawn as it is posed.
    pub fn posed(&mut self) { self.by = By::Pose; }

    /// Brings the arm to this picture. `now` is none while it does what these arms cannot do yet, and `wind` how long it takes to strike if it
    /// strikes then. None if the weapon is to be drawn as it is posed.
    pub fn step(&mut self, p: &Player, f: Figure, weapon: Weapon, made: Option<Make>, now: Option<Now>, strikes: Option<(f32, f32)>, (time, dt): (f32, f32), hurt: f32, felt: Felt) -> Option<Own> {
        if self.holds.as_ref().is_none_or(|h| (h.weapon, h.made) != (weapon, made)) {
            now?;
            *self = Sinews { was: self.was, ..Default::default() };
            self.holds = Some(Holds::new(f, weapon, made)?);
        }
        let h = self.holds.as_mut()?;
        h.arms.hurt(1, hurt);
        if let Some(from) = felt.caught { h.arms.shoved(&h.held.tool, 0.5, V(-1., -from * FROM_ASIDE, 0.) * CAUGHT.0, CAUGHT.1, Stuff::Iron); }
        if let Some(from) = felt.hurt { h.arms.jarred(-from * JARS); }

        // A blow begins when the last one is over, when it is another one or when it is younger than it was.
        let does = now.map_or(Does::Rests, |n| n.does);
        let blow = match does { Does::Draws => Some(Do::Attack), Does::Strikes(act) => Some(act), _ => None };
        let age = now.map_or(0., |n| n.age);
        if blow != self.blow || age < self.age - 1e-3 { (self.struck, self.left) = (false, false); if blow != self.blow && self.blow.is_none() || age < self.age - 1e-3 { self.age = 0.; } }
        self.blow = blow;
        if matches!(does, Does::Strikes(_)) { self.drawn = None; }
        if !matches!(does, Does::Rests | Does::Strikes(_)) { self.home = None; }

        // Its plan is made while there is time, and in haste if there was none.
        let (wind, recover) = p.plain_times();
        let asked = blow.zip(now).map(|(act, n)| Key { act, wind: n.wind, recover: n.recover });
        if let Some(key) = asked {
            if h.plan(key).is_none() {
                if age > key.wind * PLANNED_BY || self.left { self.left = true; } else { h.works(key, IN_HASTE); }
            }
        } else if now.is_some() {
            let _ = [Do::Attack, Do::Stir].into_iter().any(|act| h.works(Key { act, wind, recover }, AT_EASE));
        }

        // Steps of its own, whatever the pictures do. The rules hold a blow for a moment where it struck. Until it got there and since it was let
        // go it runs as the clock does.
        let swing = p.swing;
        let goes = dt.max(if blow.is_some() { age - self.age } else { 0. });
        let began = self.age;
        let runs = |back: f32| {
            let at = age - back;
            if swing.met <= 0. || age < swing.met { return at; }
            let at = at.max((began + goes - back).min(swing.met));
            if swing.hold > 0. { at.min(swing.met) } else { at }
        };
        self.age = age;
        // It goes as far as the step after this picture, which is drawn between that and the one before. Else it would go by jerks in every
        // picture rate that its own is no multiple of.
        let need = goes * STEPS - self.ahead;
        let n = need.ceil().max(0.);
        self.ahead = n - need;
        if n as usize > MOST {
            h.arms = Arms::new(&h.held.tool, &h.held.rest, [1.; 2]);
            (self.ahead, self.last, self.home) = (0., None, None);
        }
        let n = (n as usize).min(MOST);
        let (size, held) = (h.size, h.held);
        let plan = asked.and_then(|key| h.plan(key)).copied().filter(|_| !self.left);
        for i in (0..n).rev() {
            let back = (i as f32 - self.ahead) / STEPS;
            if i == 0 { self.last = held_by(&h.arms); }
            let (then, at) = (time - back, runs(back).max(0.));
            let home = |home: &mut Option<(f32, f32)>| home.map_or_else(|| held.stands(), |(from, to)| held.returns((then - from) / (to - from).max(0.05)));
            let ask = match (does, now) {
                (Does::Wards, _) => held.wards(p.parry_raise_at(at)),
                (Does::Caught(up), _) => held.wards(up),
                (Does::Draws, Some(n)) => plan.map_or_else(|| held.stands(), |plan| {
                    let u = (at / n.wind).min(DRAWN) * BLOW_LANDS;
                    self.drawn = asked.map(|key| (key, u, 1.));
                    held.strikes(&plan, u, 0., |u| line(f, Do::Attack, u, size))
                }),
                (Does::Strikes(act), Some(n)) => {
                    let Some(plan) = plan else { h.arms.step(&held.tool, &held.stands()); continue; };
                    let through = n.wind + n.recover * (LIVE_SPAN.1 - BLOW_LANDS) * 7. / 4.;
                    let ends = if swing.bounces() { swing.met } else { through };
                    if swing.met > 0. && at >= swing.met && !self.struck {
                        // It lies on the line of the rules as far as where it struck, and from there on it is on its own. They look for all that a
                        // blow meets in one step, so nothing else is still to come.
                        let u = stroke_phase(swing.met, n.wind, n.recover);
                        h.arms.step(&held.tool, &held.strikes(&plan, u, live_share(act, u), |u| line(f, act, u, size)));
                        // What is hardest has the most to say of it.
                        let hard = felt.struck.iter().max_by(|a, b| a.on.ring().hard.total_cmp(&b.on.ring().hard));
                        let met = hard.map_or(Met { along: 0.75, on: Stuff::Stone, by: Stuff::Iron, ends: swing.bounces(), gives: false },
                            |s| Met { along: s.along, on: s.on, by: s.by, ends: swing.bounces(), gives: s.gives });
                        self.met = h.arms.meets(&held.tool, &met);
                        self.struck = true;
                        self.home = swing.bounces().then_some((then, p.ready_at));
                        continue;
                    }
                    let u = stroke_phase(at, n.wind, n.recover);
                    if self.struck && swing.bounces() || at > ends {
                        self.home.get_or_insert((then - (at - ends), p.ready_at));
                        home(&mut self.home)
                    } else {
                        self.home = None;
                        held.strikes(&plan, u, if self.struck { 0. } else { live_share(act, u) }, |u| line(f, act, u, size))
                    }
                }
                _ => {
                    // Back the way it came, until it is where it rests.
                    let down = self.drawn.and_then(|(key, u, left)| Some((held.strikes(h.plan(key)?, u, 0., |u| line(f, key.act, u, size)), left)));
                    if let Some((_, _, left)) = &mut self.drawn { *left -= 1. / (STEPS * LETS_DOWN); }
                    self.drawn = self.drawn.filter(|d| d.2 > 0.);
                    match down {
                        Some((mut ask, left)) => { if let Some(blow) = &mut ask.blow { blow.way *= smooth(left); } ask }
                        None => home(&mut self.home),
                    }
                }
            };
            h.arms.step(&held.tool, &ask);
        }
        if self.home.is_some_and(|(_, to)| time >= to) { self.home = None; }

        // Going over to the pose and back takes a moment, unless nobody had the weapon before.
        let own = now.is_some() && !self.left;
        if self.was == By::Nobody { self.share = if own { 1. } else { 0. }; }
        let left = strikes.map_or(GOES_OVER, |(age, wind)| (wind * OVER_BY - age).clamp(0.02, GOES_OVER));
        let goes = dt * (1. / GOES_OVER).max(if own { 1. - self.share } else { self.share } / left);
        self.share = (self.share + if own { goes } else { -goes }).clamp(0., 1.);
        if self.share <= 0. { return None; }
        self.by = By::Sinews;
        let mut is = held_by(&h.arms)?;
        if let Some(last) = self.last {
            let between = |a: V, b: V| a.lerp(b, self.ahead);
            let turned = |a: R, b: R| aim(between(a.2, b.2), between(a.0, b.0));
            let (limb, was) = (&mut is.0, last.0);
            (limb.shoulder, limb.elbow, limb.wrist, limb.fist) = (between(limb.shoulder, was.shoulder), between(limb.elbow, was.elbow), between(limb.wrist, was.wrist), between(limb.fist, was.fist));
            limb.hand = turned(limb.hand, was.hand);
            (is.1, is.2) = (between(is.1, last.1), turned(is.2, last.2));
        }
        let (limb, at, turn) = is;
        Some((limb, at * (1. / UNIT), turn, smooth(self.share), (h.grows, CROSS * h.size.0, h.arms.shivers() / UNIT)))
    }
}

impl Shown {
    /// `pose`: the fit, the grip and the shift that the pose is drawn with. `moved`: how far all of it is out of its place, as the eye sees that.
    pub fn new((limb, at, turn, share, (grows, cross, bent)): Own, (pose, grip, shift): (Fit, (V, R), V), moved: V) -> Shown {
        // The widening of the view for what is held is in the line the arm goes by already. What is left of the fit is the shape of the window.
        let own = Fit { scale: pose.scale / SEEN, by: (pose.by.0 / SEEN, pose.by.1 / SEEN), tan: pose.tan };
        let mix = |a, b| lerp(a, b, share);
        let fit = Fit { scale: mix(pose.scale, own.scale), by: (mix(pose.by.0, own.by.0), mix(pose.by.1, own.by.1)), tan: pose.tan };
        let mut s = Shown { at, turn, fit, grows: mix(1., grows), cross, bent: mix(0., bent), own, pose, share, along: turn.2, limb, moved: V(moved.0, moved.1 * SEEN, moved.2 * SEEN), shift };
        s.at = s.place(grip.0, at);
        s.turn = s.turned(grip.1, turn);
        s
    }
    fn place(&self, posed: V, own: V) -> V { self.fit.unput(self.pose.put(posed + self.shift).lerp(self.own.put(own + self.moved), self.share)) }
    fn turned(&self, posed: R, own: R) -> R {
        let way = |a, b| self.fit.unput(self.pose.put(a).lerp(self.own.put(b), self.share));
        aim(way(posed.2, own.2), way(posed.0, own.0))
    }
    /// The hand on it, and the shoulder and the elbow behind it. `posed`: the same of the pose, as long as that is still seen.
    pub fn arm(&self, posed: Option<(V, R, [V; 2])>) -> (V, R, [V; 2]) {
        let own = [self.limb.fist, self.limb.shoulder, self.limb.elbow].map(|v| v * (1. / UNIT));
        let turn = aim(self.along, self.limb.hand.0);
        let Some((at, was, [shoulder, elbow])) = posed else {
            let alone = Shown { share: 1., ..*self };
            return (alone.place(own[0], own[0]), alone.turned(turn, turn), [alone.place(own[1], own[1]), alone.place(own[2], own[2])]);
        };
        (self.place(at, own[0]), self.turned(was, turn), [self.place(shoulder, own[1]), self.place(elbow, own[2])])
    }
    /// Takes the parts of the weapon from the grip they were posed with to where it is.
    pub fn carry(&self, (at, turn): (V, R), parts: &mut [Part]) {
        for p in parts {
            p.at = self.at + self.turn.go(turn.back(p.at - at));
            p.turn = R(self.turn.go(turn.back(p.turn.0)), self.turn.go(turn.back(p.turn.1)), self.turn.go(turn.back(p.turn.2)));
        }
    }
    pub fn grown(&self) -> Grown { Grown { at: self.at + self.turn.2 * self.cross, way: self.turn.2, by: self.grows - 1., side: self.turn.0, bent: self.turn.1 * self.bent, long: 1. } }
    pub fn open(&self) -> f32 { if self.limb.holds { 0. } else { self.share } }
    pub fn whole(&self) -> bool { self.share >= 1. }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera::Camera, grains::Grains, hands::Hands};
    use gem_matter::moves::Grip;
    use gem_core::{Act, Input, World, tuning::DT, wield::Hand};

    /// A sword alone in one hand, looked at so often in every tick while `input` says what is done in it. Each look has the grip.
    fn plays(simulated: bool, looks: usize, hand: Hand, tan: (f32, f32), ticks: usize, input: impl Fn(usize) -> Input, mut look: impl FnMut(usize, &World, &Camera, &Hands, &Grains, Grip)) {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.weapons, w.player.weapon, w.player.lamp_up) = (vec![Weapon::Sword], Weapon::Sword, false);
        if hand == Hand::Left { assert!(w.equip_in(hand, Weapon::Sword).is_empty()); }
        let (mut hands, mut out, mut camera) = (Hands { simulated, ..Hands::default() }, Grains::default(), Camera::default());
        for k in 0..60 + ticks {
            w.step(&if k < 60 { Input::default() } else { input(k - 60) });
            for i in 0..looks {
                let dt = DT / looks as f32;
                out.begin(dt, gem_core::inspect::Lens::Off);
                camera.follow(&w, 0., gem_core::View::default(), 0., dt, false);
                camera.tan = tan;
                hands.hold(&w, if i == 0 { &w.events } else { &[] }, &camera, &mut out, (640., 360.), w.time + dt * i as f32, dt, false, false, None);
                if k >= 60 { look(k - 60, &w, &camera, &hands, &out, hands.last_held[hand.index()].expect("the sword is seen").grip()); }
            }
        }
    }
    fn strikes(hand: Hand) -> Input { Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..Input::default() } }

    /// What this is all for: the arm is free to do as it likes, but its edge is seen where the rules have it touch somebody, in every window.
    #[test]
    fn a_blade_on_a_worked_out_arm_lies_where_the_rules_have_its_edge() {
        for hand in Hand::ALL { for degrees in [70f32, 90., 110.] { for wide in [1., 21. / 16.] {
            let half = (degrees / 2.).to_radians().tan();
            let (mut met, mut beats) = (0, [false; 2]);
            // The second blow is asked for while the first is still going, and goes back the other way.
            plays(true, 1, hand, (half * wide, half * 9. / 16.), 90, |k| if k == 0 || k == 20 { strikes(hand) } else { Input::default() }, |k, w, camera, hands, out, grip| {
                if w.player.act != Act::Attack { return; }
                let (act, age, (wind, recover)) = (w.player.blow_motion(Weapon::Sword), w.player.swing_view_age(0.), w.player.swing_times());
                let u = stroke_phase(age, wind, recover);
                if live_share(act, u) < 1. { return; }
                assert!(hands.sinews.by == By::Sinews && hands.sinews.share >= 1., "{hand:?} at {k}: the pose is seen in {act:?} at {u:.2}");
                let end = grip.at + grip.turn.2 * (hands.sinews.holds.as_ref().unwrap().held.tool.end.2 / UNIT);
                let [eye, right, up, ahead] = [camera.eye, camera.right, camera.up, camera.fwd].map(|v| V(v[0], v[1], v[2]));
                let side = if hand == Hand::Left { -1. } else { 1. };
                let slope = |p: V| { let d = p - eye; (d.dot(right) * side / d.dot(ahead), d.dot(up) / d.dot(ahead)) };
                let ruled = edge(Figure::ArmSword, act, u, 1., 1.).map(|v| (v.1 / v.0 * SEEN, v.2 / v.0 * SEEN));
                let (a, b) = (slope(grip.at), slope(end));
                let gap = (b.0 - ruled[1].0).hypot(b.1 - ruled[1].1);
                assert!(gap < 0.03, "{hand:?} at {degrees} degrees, {wide:.2} wide: the end is {gap:.3} off in {act:?} at {u:.2}");
                let (x, y) = (b.0 - a.0, b.1 - a.1);
                let beside = ((ruled[0].0 - a.0) * y - (ruled[0].1 - a.1) * x).abs() / x.hypot(y);
                assert!(beside < 0.03, "{hand:?} at {degrees} degrees, {wide:.2} wide: the foot is {beside:.3} beside the blade in {act:?} at {u:.2}");
                let steel = out.weapon_mesh.iter().map(|v| (V(v.at[0], v.at[1], v.at[2]) - end).len()).fold(f32::MAX, f32::min);
                assert!(steel < 0.12, "{hand:?}: the steel ends {steel:.3} from where the arm has its end");
                met += 1;
                beats[usize::from(act == Do::Stir)] = true;
            });
            assert!(met > 6 && beats == [true; 2], "only {met} moments of both blows were looked at: {beats:?}");
        } } }
    }

    /// Drawn back, let go, warded with and struck with again at any moment, it is one arm that does it all.
    #[test]
    fn a_worked_out_arm_never_leaps_from_one_thing_to_the_next() {
        const LOOKS: usize = 8;
        let ward = Input { combat: true, ..Input::default() };
        let back = Input { attack: true, combat: true, ..Input::default() };
        type Does = (&'static str, fn(usize, Input, Input) -> Input);
        let all: [Does; 5] = [
            ("a tap", |k, _, back| if k < 3 { back } else { Input::default() }),
            ("held back a while", |k, _, back| if k < 20 { back } else { Input::default() }),
            ("held back to its full weight", |k, _, back| if k < 50 { back } else { Input::default() }),
            ("a ward and a blow", |k, ward, back| if k < 2 { ward } else if (28..30).contains(&k) { back } else { Input::default() }),
            ("the heavier move", |k, ward, _| if k < 30 { ward } else { Input::default() })];
        for (what, does) in all {
            // How far a place on the blade goes from look to look, in the blow and beside it.
            let goes = |simulated| {
                let (mut was, mut fast): (Option<V>, Vec<(f32, bool)>) = (None, vec![]);
                plays(simulated, LOOKS, Hand::Right, (1., 9. / 16.), 150, |k| does(k, ward, back), |_, w, _, _, _, grip| {
                    let now = grip.at + grip.turn.2 * 1.1;
                    if let Some(was) = was { fast.push(((now - was).len(), w.player.act == Act::Attack)); }
                    was = Some(now);
                });
                fast
            };
            let most = |fast: &[(f32, bool)], blow| fast.iter().filter(|f| f.1 == blow).map(|f| f.0).fold(0., f32::max);
            let (own, posed) = (goes(true), goes(false));
            println!("{what}: beside the blow {:.2} tiles in a look and {:.2} posed, in it {:.2} and {:.2}", most(&own, false), most(&posed, false), most(&own, true), most(&posed, true));
            // However fast it is, the look before or the one after is nearly as fast. A leap stands alone.
            for (k, near) in own.windows(3).enumerate() {
                assert!(near[1].0 < 0.03 + 2. * near[0].0.max(near[2].0), "{what}: the blade leaps {:.3} tiles in tick {}, beside {:.3} and {:.3}", near[1].0, (k + 2) / LOOKS, near[0].0, near[2].0);
            }
        }
    }
}
