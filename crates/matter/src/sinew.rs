//! The arms before the eye, as arms: bones that keep their length on shoulders that stay with the trunk, joints that go no further than
//! flesh lets them, and muscles that have to move the weight of the arm and of what it holds.
//!
//! The rules say where the edge of a weapon passes, and nothing here changes that: while it can touch somebody, it lies on their line
//! exactly, and only how deep it lies is chosen here. Before and after that the arm is on its own. The rules read nothing of this, but
//! it is worked out in their arithmetic and in fixed steps, so that they could.
//!
//! In the eye's own space: x ahead, y right, z up, in metres. Whoever draws it knows how many tiles that is (`measure::UNIT`).

pub mod bend;
pub mod guards;
mod home;
pub mod measure;
pub mod plan;
pub mod pull;
pub mod wields;

use crate::same::Alike;
use crate::sdf::*;
use bend::{Bent, Habit, Placed, shoulder};
use guards::{Haft, Sight, Stance};
use home::{Home, Pose};
use measure::*;
use plan::{Knot, hold, lay};
use pull::{Chain, Load, pull};

/// What is held. Places on it are from the middle of its grip, its length along z and its edge along x.
#[derive(Clone, Copy, Debug)]
pub struct Tool {
    pub mass: f32,
    /// How far up its middle of weight is, and how hard it is to turn about that, across its length and about it.
    pub middle: f32, pub across: f32, pub about: f32,
    /// The foot of its edge and its end, as the rules have them.
    pub foot: V, pub end: V,
    /// How far along it the other hand may slide, if it takes two: down to the butt and up to so much.
    pub other: Option<(f32, f32)>,
    /// How far round it a hand may sit. A round haft does not mind.
    pub round: f32,
    /// How far a blow may roll it about its own length from the way the rules have its edge, which they do not read.
    pub rolls: f32,
}

/// What is asked of the arms at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub stance: Stance,
    /// How much the weapon is held in that guard whatever the arm would do. At 1 it is there: who is safe from now on has to see it now.
    pub held: f32,
    /// The line of a blow, with the way its edge looks and how the body goes with it.
    pub blow: Option<Stroke>,
    /// Its edge is through, or something has stopped it: what share is behind of the time from there until the rules let its wearer act again.
    pub home: Option<f32>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stroke {
    pub sight: Sight, pub edge: V,
    /// How the trunk and the arms go with it, as `Plan::at` has it.
    pub knot: Knot,
    /// How far the weapon has gone from the guard to that line, and how much it is held there whatever the arm would do. At 1 it lies on it.
    pub way: f32, pub live: f32,
}

const STILL: [f32; 7] = [0.; 7];
/// One arm: the state of its joints, how fast they go, and how it is wont to hold things. A left arm is kept as a right one behind a mirror.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Arm { left: bool, /// How much of its strength it has, and whether it is there at all.
    has: f32, bent: Bent, speed: [f32; 7], want: Bent, habit: Habit, /// How the hand that only goes along held it a step ago.
    held: Habit, root: V, root_speed: V }

/// Where an arm is, for whoever draws it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limb { pub shoulder: V, pub elbow: V, pub wrist: V, pub fist: V, pub hand: R, /// Whether it has hold of the weapon.
    pub holds: bool }

/// Both arms, the trunk they hang on, and what they hold.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arms {
    arms: [Arm; 2],
    trunk: f32,
    haft: Haft, slide: f32, other: f32, holds: bool,
    tone: f32, loose: f32, stopped: f32, /// The way back from the last blow, and whether that met something.
    home: Option<Home>, met: bool, /// What share of its time that has had, and for how long yet what it is asked for has to come over from where it was, since it was cut short.
    share: f32, turns: f32, /// Which way the end of the weapon went of late, and how fast.
    went: V, /// And in the last step.
    goes: V,
    /// How the weapon lies in the leading hand.
    grasp: R,
    off: f32, helped: f32,
}

fn mirror(left: bool, V(x, y, z): V) -> V { V(x, if left { -y } else { y }, z) }
/// A thing seen in the mirror is still turned the right way round: its thickness looks the other way.
fn mirrored(left: bool, r: R) -> R { if left { let (x, z) = (mirror(true, r.0), mirror(true, r.2)); R(x, z.cross(x), z) } else { r } }
fn left(side: usize) -> bool { side == 0 }
fn into(r: R, a: R) -> R { R(r.back(a.0), r.back(a.1), r.back(a.2)) }

impl Arm {
    fn trunk(&self, turn: f32) -> f32 { if self.left { -turn } else { turn } }
    fn root(&self, trunk: f32, fist: V) -> V { shoulder(self.trunk(trunk), mirror(self.left, fist)) }
    fn limb(&self, holds: bool) -> Limb {
        let p = self.bent.put(self.root);
        let to = |a| mirror(self.left, a);
        Limb { shoulder: to(p.shoulder), elbow: to(p.elbow), wrist: to(p.wrist), fist: to(p.fist), hand: mirrored(self.left, p.hand), holds }
    }
}

impl Arms {
    /// Standing in a guard. `has`: how much of its strength the left arm has and the right, 0 for one that is gone.
    pub fn new(tool: &Tool, stance: &Stance, has: [f32; 2]) -> Arms {
        let arm = |left: bool| Arm { left, has: has[usize::from(!left)], bent: bend::HANGING, speed: STILL, want: bend::HANGING, habit: Habit::default(), held: Habit::default(), root: V::default(), root_speed: V::default() };
        let mut a = Arms { arms: [arm(true), arm(false)], trunk: stance.trunk, haft: stance.haft, slide: stance.slide, other: stance.other, holds: false,
            tone: 1., loose: 0., stopped: 0., home: None, met: false, share: 1., turns: 0., went: V::default(), goes: V::default(), grasp: R::ID, off: 0., helped: 0. };
        for side in 0..2 {
            let up = if side == a.leads() { a.slide } else { a.other };
            let arm = &mut a.arms[side];
            let ask = hold(left(side), tool, &stance.haft, up, stance.trunk);
            arm.root = arm.root(stance.trunk, stance.haft.at + stance.haft.turn.2 * up);
            arm.habit = Habit::afresh(arm.root, &ask).1;
            arm.held = arm.habit;
            for _ in 0..200 { arm.bent = arm.habit.settle(arm.root, &ask, 1. / STEPS); }
            arm.want = arm.bent;
        }
        for _ in 0..240 { a.step(tool, &Ask { stance: *stance, held: 0., blow: None, home: None }); }
        a
    }
    /// The arm that has the weapon: the right one, as long as there is one.
    pub fn leads(&self) -> usize { usize::from(self.arms[1].has > 0.) }
    pub fn haft(&self) -> Haft { self.haft }
    pub fn trunk(&self) -> f32 { self.trunk }
    /// Where the weapon would be if there were no weight in anything.
    pub fn wanted(&self) -> Haft { let a = &self.arms[self.leads()]; let p = a.want.put(a.root); let turn = p.hand.then(self.grasp); Haft { at: mirror(a.left, p.fist - turn.2 * self.slide), turn: mirrored(a.left, turn) } }
    /// How far the weapon is from where it was asked to be, in metres.
    pub fn off(&self) -> f32 { self.off }
    /// What share of what it lacked the arm was given in the last step, beyond its strength.
    pub fn helped(&self) -> f32 { self.helped }
    /// The left arm and the right, if it is there.
    pub fn limb(&self, side: usize) -> Option<Limb> { let a = &self.arms[side]; (a.has > 0.).then(|| a.limb(side == self.leads() || self.holds)) }
    /// What share of its way each joint of an arm has gone, as in `Bent::strained`.
    pub fn strained(&self, side: usize) -> [f32; 5] { let a = &self.arms[side]; a.bent.strained(a.trunk(self.trunk)) }
    pub fn bent(&self, side: usize) -> Bent { self.arms[side].bent }
    /// An arm is hurt, healed or lost. If what is left can no longer lead, the other hand has the weapon from now on.
    pub fn hurt(&mut self, side: usize, has: f32) {
        let led = self.leads();
        self.arms[side].has = has;
        if self.leads() != led { std::mem::swap(&mut self.slide, &mut self.other); self.holds = false; self.arms[led].speed = STILL; let a = &mut self.arms[1 - led]; a.speed = STILL; a.want = a.bent; }
    }

    fn load(&self, tool: &Tool) -> Load {
        let z = self.grasp.2;
        Load { mass: tool.mass, middle: z * (tool.middle - self.slide), along: z, across: tool.across, about: tool.about }
    }
    /// The weapon has met something at `p` while going `way`. It stands still for `stop` seconds, and the arm with it, and comes back with a
    /// share `back` of the speed its end had. The shock goes through the wrist into the elbow and the shoulder, and for a moment the arm is slack.
    pub fn struck(&mut self, tool: &Tool, p: V, way: V, back: f32, stop: f32) {
        let load = self.load(tool);
        let fast = self.goes.len();
        let a = &mut self.arms[usize::from(self.arms[1].has > 0.)];
        a.speed = Chain::of(&a.bent.put(a.root), &load).struck(mirror(a.left, p), mirror(a.left, way.norm()) * (-back * fast));
        (self.stopped, self.loose, self.tone, self.met) = (stop, LOOSE, SLACK, true);
    }

    /// How it all stands in a guard, once it is there.
    fn rests(&self, tool: &Tool, guard: &Haft, s: &Stance) -> Pose {
        let (lead, a) = (self.leads(), &self.arms[self.leads()]);
        let ask = hold(a.left, tool, guard, s.slide, self.trunk);
        let root = shoulder(ask.trunk, ask.fist);
        let bent = a.habit.hold(root, &ask);
        Pose { bent, grasp: into(bent.put(root).hand, mirrored(a.left, guard.turn)), fist: ask.fist, trunk: s.trunk, slide: s.slide, other: s.other, held: self.arms[1 - lead].habit }
    }
    /// The way home from where it is now.
    fn leaves(&self, tool: &Tool, stance: &Stance, begins: f32) -> Home {
        let (lead, a) = (self.leads(), &self.arms[self.leads()]);
        let p = a.bent.put(a.root);
        let from = Pose { bent: a.bent, grasp: self.grasp, fist: p.fist, trunk: self.trunk, slide: self.slide, other: self.other, held: self.arms[1 - lead].held };
        Home::new(tool, stance, a.left, from, &self.haft, self.went, &a.held, self.met, begins)
    }

    /// One of `STEPS` steps in a second.
    pub fn step(&mut self, tool: &Tool, ask: &Ask) {
        let dt = 1. / STEPS;
        if self.stopped > 0. { self.stopped -= dt; return; }
        let loose = self.loose > 0.;
        // What has been thrown back sets out for home anew once the arm has it again, from wherever it has got to by then.
        let ends = self.met && loose && self.loose <= dt;
        self.loose = (self.loose - dt).larger(0.);
        let (lead, two) = (self.leads(), tool.other.is_some());
        let blow = ask.blow.filter(|_| ask.home.is_none());
        let home = ask.home.filter(|&k| k < 1.);
        // Something else is asked for before it was home: it goes over to that, and does not leap.
        if self.home.is_some() && home.is_none() && self.share < HOME_BY { self.turns = TURNS_TO; }
        self.share = home.unwrap_or(1.);
        if home.is_none() { self.home = None; if ask.home.is_some() || blow.is_none() { self.met = false; } }
        else if self.home.is_none() || ends { self.home = Some(self.leaves(tool, &ask.stance, home.unwrap_or(0.))); let a = &mut self.arms[lead]; a.want = a.bent; }
        let (way, live) = blow.map_or((0., 0.), |b| (b.way, if loose || self.turns > 0. && b.live < 1. { 0. } else { b.live }));

        // How it would stand in its guard. A hand that has not all its strength hangs lower.
        let has = self.arms[lead].has;
        let mut guard = ask.stance.haft;
        guard.at.2 -= SINKS * (1. - has) * (1. - live);
        // The trunk goes first, and everything hangs on it.
        let back = home.zip(self.home).map(|(k, h)| { let rest = self.rests(tool, &guard, &ask.stance); h.at(k, &rest) });
        let body = back.map_or_else(|| blow.map_or(ask.stance.trunk, |b| lerp(ask.stance.trunk, b.knot.trunk, way)), |p| p.trunk);
        self.trunk += (body - self.trunk).larger(-TRUNK_TURNS * dt).smaller(TRUNK_TURNS * dt);

        // From there to the line of the blow joints go from the one to the other, and so no bone is ever longer and none turns further than
        // it can.
        let slid = self.slide;
        self.slide = back.map_or_else(|| lerp(ask.stance.slide, blow.map_or(ask.stance.slide, |b| b.knot.up[lead]), way), |p| p.slide);
        let turns = if live < 1. && self.turns > 0. { (dt / self.turns).smaller(1.) } else { 1. };
        self.turns = if turns < 1. { self.turns - dt } else { 0. };
        self.slide = lerp(slid, self.slide, turns);
        let arm = &mut self.arms[lead];
        let was = arm.root;
        let in_guard = hold(arm.left, tool, &guard, ask.stance.slide, self.trunk);
        arm.root = shoulder(in_guard.trunk, in_guard.fist);
        let mut want = arm.habit.settle(arm.root, &in_guard, dt);
        let mut grasp = into(want.put(arm.root).hand, mirrored(arm.left, guard.turn));
        if let Some(b) = blow.filter(|b| b.way > 0.) {
            let on = lay(b.sight, b.edge, tool, b.knot.depth, b.knot.back, b.knot.roll).0;
            let in_blow = hold(arm.left, tool, &on, self.slide, self.trunk);
            let root = shoulder(in_blow.trunk, in_blow.fist);
            let bent = b.knot.habits[lead].mended(root, &in_blow);
            grasp = grasp.blend(into(bent.put(root).hand, mirrored(arm.left, on.turn)), way);
            want = if way >= 1. { bent } else { want.turned(want.toward(&bent).map(|d| d * way)) };
            arm.root = shoulder(in_guard.trunk, in_guard.fist.lerp(in_blow.fist, way));
            arm.held = b.knot.habits[lead];
        }
        if let Some(p) = back { (want, grasp, arm.root) = (p.bent, p.grasp, shoulder(in_guard.trunk, p.fist)); }
        if turns < 1. { (want, grasp, arm.root) = (arm.want.turned(arm.want.toward(&want).map(|d| d * turns)), self.grasp.blend(grasp, turns), was.lerp(arm.root, turns)); }
        let root = arm.root;
        let root_speed = (root - was) * STEPS;
        let carried = (root_speed - arm.root_speed) * STEPS;
        let carried = carried * (1. / (carried.len() / JOLT).larger(1.));
        arm.root_speed = root_speed;
        let turned = arm.trunk(self.trunk);
        want.hold_back(turned);
        let along = arm.want.toward(&want).map(|d| (d * STEPS).larger(-WHIPS).smaller(WHIPS));
        arm.want = want;
        self.grasp = grasp;
        let tight = if loose { SLACK } else { 1. };
        self.tone += (tight - self.tone) * (dt / TIGHTENS);
        let load = Load { mass: tool.mass, middle: grasp.2 * (tool.middle - self.slide), along: grasp.2, across: tool.across, about: tool.about };
        let couple = if two && self.holds { COUPLE * (self.slide - self.other).abs() } else { 0. };
        let placed = arm.bent.put(root);
        let chain = Chain::of(&placed, &load);
        pull(&mut arm.bent, &mut arm.speed, &chain, placed, &want, &along, carried, self.tone * lerp(LIMP, 1., has) * has.larger(LEAST), couple, dt);
        // Held to the line of the rules, the more the nearer the edge is to touching. Where it goes over from something else it is taken hold
        // of little by little, and not all at once in the end.
        let over = 1. - (self.turns / TURNS_TO).smaller(1.);
        let held = if loose { 0. } else { ask.held * (1. - way) * over * over };
        let mut share = (live / (live + (1. - live) * LETS_ASTRAY)).larger(held / (held + (1. - held) * LETS_LAG));
        let (p, to) = (arm.bent.put(root), want.put(root));
        let end = |p: &Placed| p.fist + p.hand.go(grasp.2) * (tool.end.2 - self.slide);
        // At times the rules want more than there are muscles for, and then the weapon is helped along. After a blow it has far more leash.
        let leash = if blow.is_none() && ask.held <= 0. || turns < 1. { SLIPPED } else { LEASH };
        let strays = ((p.fist - to.fist).len() / leash.0).larger((end(&p) - end(&to)).len() / leash.1);
        self.helped = if loose { 0. } else { (1. - 1. / strays.larger(1.)).smaller(HELPED) };
        share = share.larger(self.helped);
        if share > 0. {
            if share >= 1. { arm.bent = want; } else { arm.bent = arm.bent.turned(arm.bent.toward(&want).map(|d| d * share)); }
            for i in 0..7 { arm.speed[i] = lerp(arm.speed[i], along[i], share); }
        }
        let held = arm.bent.hold_back(turned);
        // A joint that is stopped by its end stands still. On the line of the rules it may only lie at its end, and goes as fast as it is led.
        if share < 1. { for (v, held) in arm.speed.iter_mut().zip(held) { if held { *v = 0.; } } }

        let ended = self.haft.at + self.haft.turn.go(tool.end);
        // The weapon is where that hand has it, and nowhere else.
        let p: Placed = arm.bent.put(root);
        let turn = p.hand.then(grasp);
        self.haft = Haft { at: mirror(arm.left, p.fist - turn.2 * self.slide), turn: mirrored(arm.left, turn) };
        let end = self.haft.at + self.haft.turn.go(tool.end);
        self.goes = (end - ended) * STEPS;
        self.went = self.went + (self.goes - self.went) * (dt / FORGETS);
        let wanted = want.put(root);
        self.off = (wanted.fist - p.fist).len();

        // The other hand goes along on the haft, slides where it must, and lets go where it cannot reach.
        let Some((low, high)) = tool.other else { return; };
        let rest = back.map_or_else(|| lerp(ask.stance.other, blow.map_or(ask.stance.other, |b| b.knot.up[1 - lead]), way), |p| p.other);
        if self.arms[1 - lead].has <= 0. { self.holds = false; return; }
        let haft = self.haft;
        let arm = &mut self.arms[1 - lead];
        let own = Haft { at: mirror(arm.left, haft.at), turn: mirrored(arm.left, haft.turn) };
        let place = |u: f32| own.at + own.turn.2 * u;
        arm.root = arm.root(self.trunk, haft.at + haft.turn.2 * self.other);
        let root = arm.root;
        let most = (UPPER + FORE + FIST) * STRETCH * NEVER_QUITE;
        let to = place(0.) - root;
        let mid = -to.dot(own.turn.2);
        let aside = to + own.turn.2 * mid;
        let room = most * most - aside.dot(aside);
        let half = room.larger(0.).sqrt();
        let up = rest.larger(mid - half).smaller(mid + half);
        let up = up.larger(low).smaller(high.smaller(self.slide - FISTS));
        self.other += (up - self.other).larger(-RUNS * dt).smaller(RUNS * dt);
        // It gets used to the guard as the leading one does, and in a blow it does as was planned.
        let in_guard = hold(arm.left, tool, &guard, ask.stance.other, self.trunk);
        arm.habit.settle(shoulder(in_guard.trunk, in_guard.fist), &in_guard, dt);
        let habit = back.map_or_else(|| blow.map_or(arm.habit, |b| arm.habit.toward(&b.knot.habits[1 - lead], way)), |p| p.held);
        let it = hold(arm.left, tool, &haft, self.other, self.trunk);
        // Halfway between two good ways of holding there may be a bad one, and it is mended as far as an elbow gets.
        let (to, bent) = habit.mend(root, &it);
        // Nor does it come round in a flash, unless the line of the rules takes it there.
        let n = (it.fist - root).norm();
        let near = arm.held.within(&to, n, dt / (1. - live).larger(0.05));
        (arm.held, arm.bent) = if live >= 1. || near == to { (to, bent) } else {
            // Out of a bad place it comes a little faster, and even then not at once.
            let near = arm.held.within(&near.mend(root, &it).0, n, HURRIES * dt / (1. - live).larger(0.05));
            (near, near.hold(root, &it))
        };
        let turned = arm.trunk(self.trunk);
        arm.bent.hold_back(turned);
        self.holds = (arm.bent.put(root).fist - it.fist).len() < LETS_GO;
    }
}
