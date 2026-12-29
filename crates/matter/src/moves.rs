//! What one who goes down is seen doing by whoever goes along: legs that go their own way under arms that do something else,
//! and what is in their hands. The creatures have a pose for each `Act`; nobody can tell beforehand what people will do at once.

use crate::same::Same;
use crate::same::Alike;
use crate::rig::*;
use crate::sdf::*;
use crate::{Figure, Part, delvers, foes, grain, made, scale};
use std::f32::consts::TAU;

/// What the arms are at, and the back with them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Does { #[default] Nothing, /// The three ways a blade goes. All of them land halfway.
    Slash, Thrust, Chop, /// It kicks at the start; and what comes after it.
    Shoot, Load, Kick, /// Lets go halfway.
    Throw, Hurt, /// Comes down, and lies there. Backwards it is getting up.
    Falls, /// These are held for as long as they last.
    Point, Tend, Call, Carry,
    Drink, Read, SetItem, Wind, Guard, Return, Turn }

/// One moment of somebody. Everything goes from 0 to 1 but where it says otherwise.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Moves {
    /// 0 stands, 1 walks, 2 runs. `foot`: how far through two steps.
    pub pace: f32, pub foot: f32,
    pub low: f32,
    pub slide: f32, pub air: f32, pub swim: f32, pub climb: f32, pub air_kick: f32, /// How far the lantern is held up; at 0 it hangs at the side.
    pub lamp: f32, /// Goes round, about once in three seconds.
    pub breath: f32, /// How far the eyes are turned up, in radians.
    pub pitch: f32,
    pub does: Does, /// How far through that.
    pub u: f32, /// What is in the right hand is levelled and not carried upright.
    pub gun: bool, /// 0 to 1: how bad a leg is, and how far down the arm hangs that holds the weapon.
    pub limp: f32, pub arm: f32,
    pub left: bool, pub left_ready: bool, pub lamp_right: bool, pub lamp_hip: f32, pub guard: [f32; 2],
    /// A hand reaching for something at this place in the body frame.
    pub reach: [Option<Grip>; 2],
}

/// Where a hand holds something: the grip of it, and which way that stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grip { pub at: V, pub turn: R }

/// Hangs beside the knee.
const DOWN: V = v(0.04, -0.10, -0.40);
fn way(turn: f32, rise: f32) -> V { v(turn.cosine() * rise.cosine(), turn.sine() * rise.cosine(), rise.sine()) }

impl Moves {
    pub(crate) fn pose(&self) -> Pose {
        let (walk, run) = (self.pace.smaller(1.), (self.pace - 1.).clamp(0., 1.));
        let still = delver(crate::Act::Idle, self.breath);
        let mut p = still.mix(&gait(self.foot, 0.20, 0.10, 0.018, 0.10).mix(&gait(self.foot, 0.36, 0.20, 0.035, 0.34), run), walk);
        // Out of the way at a run, and ready otherwise.
        let carried = if self.gun { (way(0.05, 0.5), v(0.5, 0., -0.8)) } else { (way(0.15, 0.55), v(0.5, 0., -0.8)) };
        let ran = (way(0.3, -0.25), v(0., 0., -1.));
        (p.aim, p.edge) = (carried.0.lerp(ran.0, run), carried.1.lerp(ran.1, run));
        p.hand[1] = p.hand[1].lerp(v(0.20, 0.08, -0.26), 1. - 0.6 * walk);
        p.hand[0] = DOWN.lerp(p.hand[0] + v(0.06, 0., 0.10), smooth(0., 1., self.lamp));
        let k = self.low.clamp(0., 1.);
        p.root = p.root + v(-0.05, 0., -0.17) * k;
        p.lean.0 += 0.55 * k;
        p.head.0 -= 0.45 * k;
        p.foot = [p.foot[0] + v(0.12, -0.03, 0.) * k, p.foot[1] + v(-0.12, 0.03, 0.) * k];
        p = p.mix(&Pose { root: v(-0.15, 0., -0.37), lean: (-0.43, 0.10), foot: [v(0.52, -0.02, 0.02), v(0.29, 0.04, 0.03)],
            hand: [v(0.21, -0.16, -0.13), v(0.27, 0.11, -0.14)], ..p }, self.slide);
        p = p.mix(&Pose { root: v(0.04, 0., -0.09), lean: (0.32, 0.), foot: [v(-0.18, -0.03, 0.18), v(0.16, 0.04, 0.34)],
            hand: [v(0.20, -0.12, -0.08), v(0.13, 0.13, -0.12)], ..p }, self.air);
        let stroke = (self.foot * TAU).sine();
        p = p.mix(&Pose { root: v(0., 0., 0.08), lean: (1.08, 0.08 * stroke), head: (-0.75, 0., 0.), foot: [v(-0.32, -0.05, 0.08 * stroke), v(-0.28, 0.05, -0.08 * stroke)],
            hand: [v(0.32 + 0.20 * stroke, -0.19, 0.07), v(0.32 - 0.20 * stroke, 0.19, 0.07)], ..p }, self.swim);
        p = p.mix(&Pose { root: v(0.03, 0., -0.07), lean: (0.23, 0.), foot: [v(0.13, -0.03, 0.14 + 0.09 * stroke), v(0.10, 0.03, 0.14 - 0.09 * stroke)],
            hand: [v(0.30, -0.06, 0.27 + 0.12 * stroke), v(0.31, 0.06, 0.27 - 0.12 * stroke)], ..p }, self.climb);
        // Down is up for a neck: a nod is positive.
        p.head.0 -= self.pitch.clamp(-0.8, 0.8) * 0.6;
        // The bad leg is let go of again at once, and the body drops onto the good one.
        let halt = (self.foot * TAU).sine().larger(0.) * walk * self.limp;
        p.root.2 -= 0.09 * halt;
        p.lean.1 += 0.16 * halt;
        let hangs = 0.75 * self.arm.clamp(0., 1.);
        p.hand[1] = p.hand[1].lerp(v(0.10, -0.02, -0.38), hangs);
        p.aim = p.aim.lerp(way(0.1, -0.9), hangs);
        let mirror = |q: V| v(q.0, -q.1, q.2);
        let mut p = self.arms(p, walk);
        if self.left {
            p.hand.swap(0, 1);
            p.hand = p.hand.map(mirror);
            p.twist = -p.twist;
        } else if self.left_ready {
            p.hand[0] = mirror(p.hand[1]);
        }
        if self.air_kick > 0. {
            let strike = smooth(0., 0.47, self.u) * (1. - smooth(0.66, 1., self.u)) * self.air_kick;
            p.root = p.root + v(-0.13, 0., -0.09) * strike;
            p.lean.0 -= 0.58 * strike;
            p.foot[0] = p.foot[0].lerp(v(0.23, -0.05, 0.25), strike);
            p.foot[1] = p.foot[1].lerp(v(0.62, 0.03, 0.36), strike);
        }
        if self.lamp_right { p.hand[1] = p.hand[1].lerp(v(0.27, 0.12, -0.05), self.lamp); }
        for (i, &up) in self.guard.iter().enumerate() {
            let at = v(0.33, if i == 0 { 0.11 } else { -0.11 }, -0.02);
            p.hand[i] = p.hand[i].lerp(at, up);
        }
        p
    }

    /// The same legs, as far as they are going anywhere, under what the arms do.
    fn arms(&self, p: Pose, walk: f32) -> Pose {
        let u = self.u.clamp(0., 1.);
        let bell = |a: f32, b: f32| smooth(0., a, u) * (1. - smooth(b, 1., u));
        let over = |q: Pose, k: f32| { let mut o = p.mix(&q, k); let own = walk * k; (o.root, o.sway) = (o.root.lerp(p.root, own), p.sway); o.foot = [0, 1].map(|i| o.foot[i].lerp(p.foot[i], own)); o };
        // A blow comes out of how somebody stood, and goes back into it.
        let blow = |q: Pose| over(q, bell(0.12, 0.72));
        match self.does {
            Does::Nothing => p,
            Does::Slash => blow(delver(crate::Act::Attack, u)),
            Does::Chop => blow(overhead(u, 6)),
            Does::Return => blow(delver(crate::Act::Attack, 1. - u)),
            Does::Turn => over(Pose { root: v(0.03, 0., -0.07), lean: (0.23, -0.12), twist: -0.45,
                hand: [p.hand[0], v(0.34, -0.16, -0.23)], aim: way(-0.60, 0.19), edge: v(0., 0., -1.), ..p }, bell(0.26, 0.76)),
            Does::Wind => over(Pose { root: v(-0.08, 0., -0.04), lean: (-0.17, 0.), twist: 0.53,
                hand: [p.hand[0], v(-0.16, 0.06, 0.17)], aim: way(-0.27, 0.89), ..p }, u),
            Does::Guard => over(Pose { lean: (-0.16, 0.05), twist: -0.21,
                hand: [p.hand[0], v(0.37, -0.16, 0.04)], aim: way(-1.00, 0.76), edge: v(0., 0., 1.), ..p }, u),
            Does::Thrust => {
                let back = Pose { root: v(-0.10, 0., -0.05), lean: (0.02, 0.), twist: 0.55, foot: [v(0.16, -0.02, 0.), v(-0.16, 0.05, 0.)], hand: [v(0.26, 0.02, -0.12), v(-0.14, 0.10, -0.16)], aim: way(-0.05, 0.02), edge: v(0., 0., -1.), ..p };
                let out = Pose { root: v(0.16, 0., -0.12), lean: (0.38, 0.), twist: -0.45, foot: [v(0.32, -0.02, 0.), v(-0.22, 0.05, 0.02)], hand: [v(-0.06, -0.22, -0.16), v(0.46, -0.08, -0.02)], aim: way(0., 0.02), edge: v(0., 0., -1.), ..p };
                blow(keys(u, 6, 3, |k| match k { 0 => p.mix(&back, 0.5), 1 | 2 => back, 3 => out, 4 => out.mix(&back, 0.25), _ => out.mix(&p, 0.7) }))
            }
            Does::Shoot => {
                let kick = (1. - u) * (1. - u) * smooth(0., 0.06, u);
                over(Pose { lean: (0.05 - 0.14 * kick, 0.), twist: -0.30, head: (-self.pitch * 0.6, 0.2, 0.), hand: [p.hand[0], v(0.46 - 0.10 * kick, -0.08, 0.02 + 0.10 * kick)], aim: way(0., self.pitch + 0.6 * kick), edge: v(0., 0., -1.), ..p }, 1. - smooth(0.7, 1., u))
            }
            Does::Load => {
                // The rod goes down three times.
                let rod = 0.5 - 0.5 * (u * 3. * TAU).cosine();
                over(Pose { lean: (0.16, 0.), twist: 0.25, head: (0.42, 0.15, 0.), hand: [v(0.28, 0.12, 0.10 - 0.14 * rod), v(0.24, -0.10, -0.26)], aim: way(-0.5, 1.25), edge: v(1., 0., 0.), ..p }, bell(0.12, 0.86))
            }
            // One leg stands and the other is out in front, wherever they were going. It lands halfway.
            Does::Kick => { let q = delver(crate::Act::Kick, u); let k = bell(0.12, 0.8); Pose { sway: q.sway, ..p.mix(&q, k) } }
            Does::Throw => {
                let back = Pose { root: v(-0.08, 0., 0.), lean: (-0.20, 0.08), twist: 0.75, head: (0., -0.45, 0.), hand: [v(0.32, -0.04, 0.02), v(-0.16, 0.16, 0.26)], aim: way(2.6, 0.9), ..p };
                let gone = Pose { root: v(0.12, 0., -0.08), lean: (0.40, -0.05), twist: -0.55, head: (-0.1, 0.3, 0.), hand: [v(-0.06, -0.22, -0.10), v(0.42, -0.10, -0.04)], aim: way(-0.3, -0.5), ..p };
                over(keys(u, 6, 3, |k| match k { 0 => p.mix(&back, 0.6), 1 | 2 => back, 3 => gone, 4 => gone.mix(&p, 0.2), _ => gone.mix(&p, 0.8) }), bell(0.12, 0.72))
            }
            Does::Hurt => over(Pose { root: v(-0.10, 0., -0.05), lean: (-0.28, 0.12), twist: 0.3, head: (0.35, 0.2, 0.25), hand: [v(0.24, -0.26, 0.02), v(0.10, 0.28, -0.10)], ..p }, bell(0.15, 0.4)),
            Does::Falls => { let d = delver(crate::Act::Dead, u); Pose { hand: [d.hand[0], d.hand[1]], sway: d.sway, ..p.mix(&d, smooth(0., 0.18, u)) } }
            // The arm goes where the eyes do; what was in the hand hangs from the thumb.
            Does::Point => over(Pose { twist: -0.35, head: (-self.pitch * 0.6, 0.25, 0.), hand: [p.hand[0], v(0.53, -0.05, 0.04 + 0.5 * self.pitch.clamp(-0.8, 0.8))], aim: way(0.2, -1.3), edge: v(1., 0., 0.), ..p }, smooth(0., 1., u)),
            Does::Tend => over(Pose { root: v(0.06, 0., -0.21), lean: (0.75, 0.), twist: 0.1, head: (0.1, 0., 0.), foot: [v(0.20, -0.04, 0.), v(-0.26, 0.04, 0.)], hand: [v(0.26, 0.04, -0.34 + 0.02 * (self.breath * 3. * TAU).sine()), v(0.24, -0.02, -0.36)], aim: way(0.6, -0.1), ..p }, smooth(0., 1., u)),
            Does::Call => over(Pose { lean: (-0.12, 0.), head: (-0.35, 0., 0.), hand: [v(0.20, 0.13, 0.20), p.hand[1]], ..p }, smooth(0., 1., u)),
            Does::Carry => over(Pose { lean: (-0.10, 0.), hand: [v(0.32, 0.08, -0.20), v(0.32, -0.08, -0.20)], aim: way(-1.2, 0.1), ..p }, smooth(0., 1., u)),
            Does::Drink => {
                let sip = smooth(0.29, 0.72, u);
                let support = bell(0.12, 0.44);
                over(Pose { head: (-0.32 * sip, 0., 0.), hand: [p.hand[0].lerp(v(0.31, 0.05, 0.02), support), v(0.34 - 0.14 * sip, -0.14 + 0.10 * sip, -0.17 + 0.30 * sip)], aim: way(0., 1.24 - sip), ..p }, bell(0.21, 0.77))
            }
            Does::Read => over(Pose { head: (0.25, 0., 0.), hand: [v(0.34, 0.11, 0.04), v(0.34, -0.12, 0.04)], aim: way(0., 0.8), ..p }, bell(0.22, 0.74)),
            Does::SetItem => over(Pose { lean: (0.31, 0.), head: (0.21, 0., 0.), hand: [v(0.30, 0.14, -0.09), v(0.38, -0.12, -0.17 - 0.18 * smooth(0.33, 0.75, u))], aim: way(0., -0.8), ..p }, bell(0.20, 0.75)),

        }
    }
}

/// Whoever stoops lies flat all the same.
fn of(who: Figure, now: &Moves) -> Pose {
    let mut p = now.pose();
    let b = delvers::body(who);
    p.lean.0 -= b.stoop * (p.fall / 1.5).abs();
    if now.reach.iter().any(Option::is_some) {
        let j = b.joints(&p);
        let (at, turn) = delvers::toppled(&p);
        for (i, grip) in now.reach.iter().enumerate() {
            if let Some(by) = grip {
                let local = turn.back(by.at * (1. / scale(who)) - at);
                p.hand[i] = j.spine.back(local - j.shoulder[i]) * (1. / b.size);
            }
        }
    }
    p
}

fn grips(who: Figure, now: &Moves, mut hands: [Grip; 2]) -> [Grip; 2] {
    for h in &mut hands { h.at = h.at * scale(who); }
    if now.left || now.left_ready {
        let mirror = |q: V| v(q.0, -q.1, q.2);
        let r = hands[1].turn;
        hands[0].turn = R(mirror(r.0), -mirror(r.1), mirror(r.2));
    }
    for (h, by) in hands.iter_mut().zip(now.reach) {
        if let Some(by) = by { h.turn = by.turn; }
    }
    hands
}

/// Where the hands would be before they reach for a weapon.
pub fn hand_grips(who: Figure, now: &Moves) -> [Grip; 2] {
    let p = of(who, now);
    let (at, turn) = delvers::toppled(&p);
    let j = delvers::body(who).joints(&p);
    grips(who, now, [Grip { at: at + turn.go(j.hand[0]), turn },
        Grip { at: at + turn.go(j.hand[1]), turn: turn.then(j.grip) }])
}
/// Where every part of them is, and where their left and right hand hold what they hold.
pub fn stand(who: Figure, now: &Moves, out: &mut Vec<Part>) -> [Grip; 2] {
    let mut hands = [Grip { at: V::default(), turn: R::ID }; 2];
    grain::pose_by(made(who), scale(who), |m| {
        hands = delvers::wear_at(m, who, of(who, now), 0., now.lamp_right, |j| {
            if now.lamp_hip > 0. {
                let hip = j.hips + v(0.04, if now.lamp_right { 0.37 } else { -0.37 }, 0.12) * delvers::body(who).size;
                j.lantern = Some(j.hand[now.lamp_right as usize].lerp(hip, now.lamp_hip));
            }
        });
    }, out);
    grips(who, now, hands)
}

/// A delver's shoulders and elbows in the same frame as the standing grips.
pub fn arm_joints(who: Figure, now: &Moves) -> [[V; 2]; 2] {
    let pose = delvers::held_up(who, of(who, now));
    let b = delvers::body(who);
    let j = b.joints(&pose);
    let (at, turn) = delvers::toppled(&pose);
    std::array::from_fn(|i| {
        let shoulder = j.shoulder[i];
        let len = b.arm * b.size;
        let (elbow, _) = joint(shoulder, j.hand[i], (len, len), arm_pole(&j, i));
        [shoulder, elbow].map(|p| (at + turn.go(p)) * scale(who))
    })
}
thread_local! { static OWN: std::cell::Cell<Figure> = const { std::cell::Cell::new(Figure::Vagrant) }; }

/// The close model is chosen for the duration of a view.
pub struct OwnView(Figure, std::marker::PhantomData<std::rc::Rc<()>>);
impl Drop for OwnView { fn drop(&mut self) { OWN.set(self.0); } }

pub fn near_view(who: Figure) -> OwnView { OwnView(OWN.replace(who), std::marker::PhantomData) }
pub fn own_class() -> Figure { OWN.get() }
pub(crate) fn own_blueprint() -> &'static grain::Blueprint {
    use std::sync::OnceLock;
    static PLANS: [OnceLock<grain::Blueprint>; 5] = [const { OnceLock::new() }; 5];
    let who = own_class();
    PLANS[who as usize - Figure::Vagrant as usize].get_or_init(|| crate::slow::now(grain::blueprint_at(who, true)))
}

/// How long the forearm is in the close view, where a hand is held two arms' lengths of the figure ahead of the eye.
const VIEW_FOREARM: f32 = 1.0;
/// The right shoulder in the close view: behind the eye, below it and to its side.
const VIEW_SHOULDER: V = v(-0.45, 0.36, -0.75);

/// What a hand may do about where its elbow is. With it goes where the elbow would be, beside the shortest way to the shoulder:
/// ahead, out from the body and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wrist {
    /// It turns round the haft it holds until its heel looks at the elbow. Then only what goes along the haft bends the wrist.
    Rolls(V),
    /// The fingers stay on a string or a trigger, and the wrist goes up and down between them and the elbow.
    Bends(V),
    /// It is drawn as it was posed, with the forearm in its own cuff.
    Set,
}
/// How far from square to the haft the forearm may lie, as the sine of it: the haft crosses the palm aslant by some twenty-five
/// degrees, and the wrist gives as much again. And how far it goes
/// up or down, as the cosine and the sine: some fifty-five.
const WRIST_SIDE: f32 = 0.74;
const WRIST_BEND: (f32, f32) = (0.58, 0.81);

/// How far an elbow closes, as cosine and sine: a hundred and twenty degrees from straight.
const ELBOW_CLOSES: (f32, f32) = (-0.5, 0.866);

/// The class's own arm meets a grip already posed by the weapon.
pub fn arm_in_view(side: usize, palm: Part, wrist: Wrist, cuff: Part, out: &mut Vec<Part>) {
    let who = own_class();
    let size = scale(who);
    let k = 1. / size;
    let [shoulder, elbow] = view_joints(side, palm, wrist, cuff);
    let palm = palm.at;
    grain::pose_by(own_blueprint(), size, |m| {
        delvers::wear_at(m, who, Pose::default(), 0., false, |j| {
            (j.hand[side], j.shoulder[side], j.elbow[side]) = (palm * k, shoulder * k, Some(elbow * k));
        });
    }, out);
}

/// The shoulder stays with the eye. The forearm keeps its length and leaves the hand as a wrist lets it, so that
/// its elbow is out of the picture whenever the hand is at rest.
fn view_joints(side: usize, Part { at: palm, turn }: Part, wrist: Wrist, cuff: Part) -> [V; 2] {
    let mirror = |V(x, y, z): V| v(x, if side == 0 { -y } else { y }, z);
    let home = mirror(VIEW_SHOULDER);
    let along = (cuff.turn.2.norm() + (home - palm).norm()).norm();
    let along = if let Wrist::Rolls(hangs) | Wrist::Bends(hangs) = wrist {
        let to = (along + mirror(hangs)).norm();
        // `turn.2` is what the hand is closed around, and its heel lies behind it.
        let sideways = to.dot(turn.2);
        let level = to - turn.2 * sideways;
        // When the haft itself points to the elbow there is no side to turn to: for that moment the wrist gives more, or the
        // elbow would leap from one side to the other.
        let gives = 1. - (1. - WRIST_SIDE) * smooth(0., 0.3, level.len());
        let sideways = sideways.clamp(-gives, gives);
        let mut level = level.norm();
        let heel = turn.0 * -1.;
        if matches!(wrist, Wrist::Bends(_)) && level.dot(heel) < WRIST_BEND.0 {
            level = heel * WRIST_BEND.0 + turn.1 * (if level.dot(turn.1) < 0. { -WRIST_BEND.1 } else { WRIST_BEND.1 });
        }
        level * (1. - sideways * sideways).larger(0.).sqrt() + turn.2 * sideways
    } else { along };
    let elbow = palm + along * VIEW_FOREARM;
    let back = home - elbow;
    // A hand held close to the eye has its elbow near the shoulder: the upper arm never folds up to nothing.
    let back = if back.len() < 0.3 { along * 0.3 } else { back };
    // Nor does an elbow close further than flesh lets it. The shoulder is out of sight, and gives way.
    let folded = back.norm().dot(along);
    let back = if folded < ELBOW_CLOSES.0 { ((back.norm() - along * folded).norm() * ELBOW_CLOSES.1 + along * ELBOW_CLOSES.0) * back.len() } else { back };
    [elbow + back, elbow]
}

fn striking_leg(who: Figure, u: f32) -> KickingLeg {
    let (ankle, knee, toe) = crate::hands::kicking(crate::Act::Attack, u);
    let r = aim(toe, v(1., 0., -0.4));
    let k = 1. / scale(who);
    let root = crate::hands::place(Figure::LegKick);
    KickingLeg { hip: (root + v(0.09, 0.46, -1.19)) * k,
        knee: (root + knee) * k, ankle: (root + ankle) * k,
        boot: (root + ankle + r.2 * 0.12) * k, turn: R(r.2, r.1, -r.0) }
}

/// The class's own boot and leg, following the close view's ankle and knee through a kick.
pub fn kick_in_view(u: f32, out: &mut Vec<Part>) {
    let who = own_class();
    grain::pose_by(own_blueprint(), scale(who), |m| {
        delvers::wear_at(m, who, Pose::default(), 0., false, |j| j.kicking = Some(striking_leg(who, u)));
    }, out);
}

/// Sample the sole and the stretched shin where they are seen at impact.
pub(crate) fn limb_model(m: &mut Model, who: Figure) {
    delvers::wear_at(m, who, Pose::default(), 0., false, |j| j.kicking = Some(striking_leg(who, 0.5)));
}

/// The weapon that lies about as `f`, in somebody's hand: its parts are the same, so whatever is gone from it is gone here too.
pub fn hold(f: Figure, by: &Grip, out: &mut Vec<Part>) {
    hold_during(f, by, crate::Act::Idle, 0., out);
}

/// The parts of a held object while it moves on its own around the grip.
pub fn hold_during(f: Figure, by: &Grip, act: crate::Act, u: f32, out: &mut Vec<Part>) {
    grain::pose_by(made(f), 1., |m| { m.within(by.at, by.turn, |m| match f {
        Figure::WSpear => spear(m),
        Figure::WAxe => axe(m),
        Figure::WPistol => crate::guns::pistol(m, 1.2),
        Figure::WBlunderbuss => crate::guns::blunderbuss(m, 1.05),
        Figure::WMaul | Figure::WGreatsword | Figure::WBill | Figure::WKnife | Figure::WPick | Figure::WStaff | Figure::WFlail | Figure::WBow | Figure::WBailiff | Figure::WSurveyor | Figure::WRam | Figure::WCaster | Figure::WCrossbow => crate::hands::in_hand(m, f, act, u),
        Figure::Wrought => crate::wrought::build(m),
        _ => sword(m, 0.9),
    }); }, out);
}
/// The plates of a dead gaoler's man, on somebody who does this. The bones in them are posed along with them and are nobody's.
pub fn clad(who: Figure, now: &Moves, out: &mut Vec<Part>) {
    let f = Figure::Ironhand;
    let b = delvers::body(who);
    let k = scale(who) / scale(f);
    grain::pose_by(made(f), scale(f), |m| { let p = delvers::held_up(who, of(who, now)); let (at, turn) = delvers::toppled(&p); m.within(at * k, turn, |m| foes::in_iron(m, &p, &Body { size: b.size * k, ..b })); }, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Zone, plan};

    const WHO: [Figure; 5] = [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim];
    const ALL: [Does; 21] = [Does::Nothing, Does::Slash, Does::Thrust, Does::Chop, Does::Shoot, Does::Load, Does::Kick, Does::Throw, Does::Hurt, Does::Falls, Does::Point, Does::Tend, Does::Call, Does::Carry, Does::Drink, Does::Read, Does::SetItem, Does::Wind, Does::Guard, Does::Return, Does::Turn];
    fn moments() -> impl Iterator<Item = Moves> {
        ALL.into_iter().flat_map(|does| [0., 1., 2.].into_iter().flat_map(move |pace| [0., 1.].into_iter().flat_map(move |low| (0..=6).map(move |k| Moves { pace, low, does, foot: k as f32 / 6., u: k as f32 / 6., lamp: 1. - low, breath: 0.3, ..Default::default() }))))
    }

    #[test]
    fn a_lantern_on_either_hip_clears_the_boots() {
        let mut parts = vec![];
        for who in WHO { for lamp_right in [false, true] {
            stand(who, &Moves { lamp_right, lamp_hip: 1., ..Default::default() }, &mut parts);
            let shape = plan(who);
            let (glass, at) = shape.flame.unwrap();
            let at = parts[glass as usize].put(at);
            let bottom = shape.slots.iter().filter(|s| s.zone == Zone::Held)
                .map(|s| parts[s.part as usize].put(s.at).2).fold(9., Alike::smaller);
            assert!(bottom > 0.10 * scale(who), "{who:?} {bottom}");
            assert_eq!(at.1.is_sign_positive(), lamp_right, "{who:?} {at:?}");
        } }
    }

    /// Where the boot is that kicks is not for the way they were going to say.
    #[test]
    fn a_leg_that_kicks_is_out_in_front_at_a_run_as_well() {
        for pace in [0., 1., 2.] { for k in 0..=6 {
            let foot = Moves { pace, foot: k as f32 / 6., does: Does::Kick, u: 0.5, ..Default::default() }.pose().foot[1];
            assert!(foot.0 > 0.45 && foot.2 > 0.35, "{pace} {k}: {foot:?}");
        } }
    }
    /// Every part of a plan is posed, whatever they do: the same shapes in the same order.
    #[test]
    fn whoever_goes_along_has_all_their_parts_whatever_they_do() {
        let mut out = vec![];
        for f in WHO { for now in moments() {
            let hands = stand(f, &now, &mut out);
            assert_eq!(out.len(), plan(f).parts, "{f:?} {now:?}");
            assert!(out.iter().all(|p| p.at.len() < 3. && p.at.len().is_finite()), "{f:?} {now:?}");
            for w in [Figure::WSword, Figure::WSpear, Figure::WAxe, Figure::WPistol, Figure::WBlunderbuss, Figure::WMaul, Figure::WGreatsword, Figure::WBill, Figure::WKnife, Figure::WPick, Figure::WStaff,
                Figure::WFlail, Figure::WBow, Figure::WBailiff, Figure::WSurveyor, Figure::WRam, Figure::WCaster] {
                hold(w, &hands[1], &mut out);
                assert_eq!(out.len(), plan(w).parts, "{w:?}");
                let near = plan(w).slots.iter().map(|s| (out[s.part as usize].put(s.at) - hands[1].at).len()).fold(9., Alike::smaller);
                assert!(near < 0.12, "{w:?} is {near} from the hand of {f:?}, {now:?}");
            }
            clad(f, &now, &mut out);
            assert_eq!(out.len(), plan(Figure::Ironhand).parts);
        } }
    }
    #[test]
    fn nobody_sinks_into_the_floor_or_stands_over_it() {
        let mut out = vec![];
        for f in WHO { for now in moments().filter(|m| !matches!(m.does, Does::Falls)) {
            stand(f, &now, &mut out);
            let low = plan(f).slots.iter().filter(|s| matches!(s.zone, Zone::LegL | Zone::LegR)).map(|s| out[s.part as usize].put(s.at).2).fold(9., Alike::smaller);
            assert!((-0.12..0.14).contains(&low), "{f:?} {low} {now:?}");
        } }
    }
    #[test]
    fn who_crouches_is_lower_and_who_lies_is_lowest() {
        let mut out = vec![];
        for f in WHO {
            let mut top = |now: Moves| { stand(f, &now, &mut out); plan(f).slots.iter().filter(|s| s.zone == Zone::Head).map(|s| out[s.part as usize].put(s.at).2).fold(0., Alike::larger) };
            let (up, low, lies) = (top(Moves::default()), top(Moves { low: 1., ..Default::default() }), top(Moves { does: Does::Falls, u: 1., ..Default::default() }));
            assert!(low < up * 0.88 && lies < up * 0.5, "{f:?} {up} {low} {lies}");
        }
    }
}
