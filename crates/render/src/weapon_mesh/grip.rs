//! Close hands on the weapon's grip, with sleeves following the delver's posed bones.

use super::{Vertex, array, vector, bracer::Bracer, firearms, flesh::Flesh, glove::SHAPES, held::Held, marks::Marks, own::{lying, most, say}, spot::{Ring, Spot}};
use gem_core::ether::Body;
use gem_matter::{Figure, Part, R, Stuff, V, Zone, aim, moves, plan};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::sync::OnceLock;

const SIDES: usize = 12;
const WIDE: usize = 3;

/// How wide the sleeve is at the elbow, of the delver's own.
const SLEEVE_TOP: f32 = 1.0;
/// The lightest a glove is, of white.
const LEATHER: f32 = 0.30;
/// How much of the sleeve's color the binding at the wrist keeps.
const HEM: f32 = 0.34;
/// So much of an arm has to be there.
const THERE: f32 = 0.5;
/// Where the rows of the lower sleeve are between the elbow and the cuff.
const DOWN_SLEEVE: [f32; 8] = [0., 0.10, 0.22, 0.36, 0.50, 0.62, 0.73, 0.82];
/// How far before the wrist the rows of the cuff are, along the glove. The binding begins with an edge of its own.
const CUFF: [f32; 4] = [0.054, 0.052, 0.026, 0.];
const ROWS: usize = 2 + DOWN_SLEEVE.len() + CUFF.len();
const BINDING: usize = ROWS - 3;
/// Where each row lies on an arm at rest, from the shoulder at 3 to the wrist at 1. Marks and the plate go by it.
const ALONG: [f32; ROWS] = [3., 2.4, 2., 1.85, 1.68, 1.51, 1.36, 1.25, 1.16, 1.11, 1.09, 1.08, 1.04, 1.];

type Finish = [f32; 4];
type Row = (V, f32, f32);

/// A gun is held as wide as it is there, so its two know which one it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hold { Sword, Axe, Knife, Greatsword, Maul, Bow, Nock, Trigger(Figure), GunSupport(Figure), Horn, Rod, CrossbowTrigger, CrossbowBrace, Shield, Lantern, CrossbowHook, CrossbowPinch, Spear, Bill, Pick, Staff, Flail, Torch, Fist }

pub(crate) fn hold(f: Figure) -> Option<Hold> {
    Some(match f {
        Figure::ArmSpear => Hold::Spear,
        Figure::ArmBill => Hold::Bill,
        Figure::ArmPick => Hold::Pick,
        Figure::ArmStaff => Hold::Staff,
        Figure::ArmFlail => Hold::Flail,
        Figure::ArmKnife => Hold::Knife,
        Figure::ArmSword => Hold::Sword,
        Figure::ArmAxe => Hold::Axe,
        Figure::ArmGreatsword => Hold::Greatsword,
        Figure::ArmMaul => Hold::Maul,
        Figure::ArmBow => Hold::Bow,
        Figure::ArmCrossbow => Hold::CrossbowTrigger,
        Figure::ArmShield => Hold::Shield,
        Figure::ArmLantern => Hold::Lantern,
        Figure::ArmPistol | Figure::ArmBlunderbuss | Figure::ArmBailiff | Figure::ArmSurveyor | Figure::ArmRam | Figure::ArmCaster => Hold::Trigger(f),
        _ => return None,
    })
}

/// How far a hand has gone from where it holds that weapon at rest: 0 there, and 1 in the middle of a stroke.
pub(crate) fn away(f: Figure, side: usize, palm: Part) -> f32 {
    static REST: [[OnceLock<Option<Part>>; 2]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 2] }; Figure::ALL.len()];
    let rest = REST[f as usize][side].get_or_init(|| {
        let mut posed = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut posed);
        gem_matter::hands::limb_anchors(f)[side].and_then(|(palm, _)| posed.get(palm).copied())
    });
    rest.map_or(0., |rest| gem_matter::smooth(0., STROKE, (palm.at - rest.at).len()))
}
/// How far that is, in tiles. Over less of it the elbow would be thrown from the one place to the other.
const STROKE: f32 = 0.55;

impl Hold {
    pub(crate) fn for_side(self, side: usize) -> Self {
        match (self, side) {
            (Self::Bow, 1) => Self::Nock,
            (Self::Trigger(f), 0) => Self::GunSupport(f),
            (Self::CrossbowTrigger, 0) => Self::CrossbowBrace,
            _ => self,
        }
    }

    fn radii(self) -> (f32, f32) {
        // The radius the fist was posed around and the radius to close the visible fingers around.
        match self {
            Self::Sword => (0.032, 0.034),
            Self::Axe => (0.036, 0.038),
            Self::Knife => (0.034, 0.032),
            Self::Greatsword => (0.034, 0.036),
            Self::Maul => (0.045, 0.046),
            Self::Bow => (0.038, 0.038),
            Self::Nock => (0.01, 0.01),
            Self::Trigger(_) => (0.048, 0.048),
            Self::GunSupport(_) => (0.030, 0.034),
            Self::Horn => (0.030, 0.056),
            Self::Rod => (0.030, 0.016),
            Self::CrossbowTrigger => (0.043, 0.043),
            Self::CrossbowBrace | Self::CrossbowHook | Self::CrossbowPinch => (0.038, 0.038),
            Self::Shield => (0.022, 0.024),
            Self::Lantern => (0.020, 0.015),
            Self::Torch => (0.032, 0.034),
            Self::Fist => (0.036, 0.036),
            Self::Spear => (0.030, 0.033),
            Self::Bill => (0.034, 0.036),
            Self::Pick => (0.034, 0.035),
            Self::Staff => (0.034, 0.041),
            Self::Flail => (0.034, 0.037),
        }
    }

    fn hand(self, side: usize, open: bool) -> &'static [Vertex] {
        type Hands = [[OnceLock<Vec<Vertex>>; 2]; 2];
        static HANDS: [Hands; SHAPES] = [const { [const { [const { OnceLock::new() }; 2] }; 2] }; SHAPES];
        // On a gun each hand is another for each of them.
        static ON_GUNS: [[OnceLock<Vec<Vertex>>; 2]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 2] }; Figure::ALL.len()];
        match self {
            Self::Trigger(f) | Self::GunSupport(f) if !open => &ON_GUNS[f as usize][side],
            _ => &HANDS[self.glove() as usize][side][usize::from(open)],
        }.get_or_init(|| match self.seat(side) {
            Some(seat) if !open => super::glove::closed_on(self.glove(), side, self.radii().1, &seat.held),
            _ => super::glove::vertices(self.glove(), side, open, self.radii().1),
        })
    }

    /// Where a hand lies on the gun it holds.
    fn seat(self, side: usize) -> Option<Seat> {
        static SEATS: [[OnceLock<Option<Seat>>; 2]; Figure::ALL.len()] = [const { [const { OnceLock::new() }; 2] }; Figure::ALL.len()];
        let (Self::Trigger(f) | Self::GunSupport(f)) = self else { return None; };
        *SEATS[f as usize][side].get_or_init(|| Seat::new(f, side, self))
    }

    /// What a hand does besides what it does at rest: the two others it goes over into.
    fn others(self) -> [Hold; 2] { if matches!(self, Self::GunSupport(_)) { [Self::Horn, Self::Rod] } else { [Self::CrossbowHook, Self::CrossbowPinch] } }

    fn glove(self) -> super::glove::Shape {
        use super::glove::Shape;
        match self {
            Self::Maul => Shape::Maul,
            Self::Greatsword => Shape::Greatsword,
            Self::Sword => Shape::Sword,
            Self::Axe => Shape::Axe,
            Self::Knife => Shape::Knife,
            Self::Spear => Shape::Spear,
            Self::Bill => Shape::Bill,
            Self::Pick => Shape::Pick,
            Self::Staff => Shape::Staff,
            Self::Flail => Shape::Flail,
            Self::Shield => Shape::Shield,
            Self::Lantern => Shape::Lantern,
            Self::Torch => Shape::Torch,
            Self::Fist => Shape::Fist,
            Self::Bow => Shape::Bow,
            Self::Nock => Shape::Nock,
            Self::CrossbowTrigger => Shape::CrossbowTrigger,
            Self::CrossbowBrace => Shape::CrossbowBrace,
            Self::CrossbowHook => Shape::CrossbowHook,
            Self::CrossbowPinch => Shape::CrossbowPinch,
            Self::Trigger(_) => Shape::Trigger,
            Self::GunSupport(_) => Shape::GunSupport,
            Self::Horn => Shape::Horn,
            Self::Rod => Shape::Rod,
        }
    }

    fn fixed_contact(self) -> bool {
        matches!(self, Self::Bow | Self::Nock | Self::CrossbowTrigger | Self::CrossbowBrace
            | Self::CrossbowHook | Self::CrossbowPinch | Self::Trigger(_) | Self::GunSupport(_) | Self::Fist)
    }

    /// What its wrist does about where the elbow is, and where that is: down and out from the body.
    /// `away`: how far the hand is from where it rests, as `away` has it.
    pub(crate) fn wrist(self, side: usize, away: f32) -> moves::Wrist {
        use moves::Wrist;
        match self {
            // The hand under a barrel is turned by that, and its forearm stays where it was posed.
            Self::GunSupport(_) | Self::Horn | Self::Rod => Wrist::Set,
            Self::Trigger(_) => Wrist::Bends(V(-3., 0.3, -0.8)),
            // One hand is at the end of the haft and the other further up.
            Self::Maul | Self::Greatsword => Wrist::Rolls(if side == 0 { V(0.5, 2.6, -1.6) } else { V(0.2, 2., -2.4) }),
            Self::Shield => Wrist::Rolls(V(-2., -0.7, -1.5)),
            // The arm comes from the side, or it is before the light.
            Self::Lantern | Self::Torch => Wrist::Rolls(V(-0.6, 1.5, -0.6)),
            Self::CrossbowTrigger => Wrist::Bends(V(-2., 0.8, -1.5)),
            _ if self.fixed_contact() => Wrist::Bends(V(-2., 0.6, -1.5)),
            // At rest it lies beside the haft, where the hand is seen. In a stroke it is where nothing makes it leap.
            _ => Wrist::Rolls(V(0.1, 1.1, -0.35).lerp(V(0.8, 1.2, -1.), away)),
        }
    }
    /// The hand as it is rolled round what it holds, for an elbow there.
    fn turned(self, side: usize, palm: R, root: V, elbow: V, hem: V) -> R {
        if let Some(seat) = self.seat(side) { palm.then(seat.turn) } else if self.fixed_contact() { palm } else { toward_elbow(palm, root, elbow, hem) }
    }
}

/// Where a hand lies on a gun, against where it was posed: how far off, and how it is turned. `held`: the gun as that hand has it.
/// `palm`: where the hand is in the gun's own frame.
#[derive(Clone, Copy)]
struct Seat { by: V, turn: R, held: Held, palm: V }

impl Seat {
    /// How far the hand under a barrel comes up on its far side, as an angle.
    const CRADLES: f32 = 0.15;
    /// How far the hand at the trigger goes round behind the grip.
    const BEHIND: f32 = 0.75;

    fn new(f: Figure, side: usize, hold: Hold) -> Option<Seat> {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let palm = *parts.get(gem_matter::hands::limb_anchors(f)[side]?.0)?;
        let (at, gun) = firearms::frame(f, &parts)?;
        let (lofts, trigger) = firearms::held(f)?;
        let left = side == 0;
        // Under a barrel the palm looks up at it, and the fingers come up beyond it.
        let turn = if left {
            let (s, c) = Self::CRADLES.sin_cos();
            let across = gun.1 * c - gun.0 * s;
            let up = gun.2.cross(across);
            R(palm.turn.back(across), palm.turn.back(up), palm.turn.back(gun.2))
        } else { gem_matter::yaw(-Self::BEHIND) };
        let held = Held { lofts, at: gun.back(root(hold, side, palm) - at), turn: { let t = palm.turn.then(turn); R(gun.back(t.0), gun.back(t.1), gun.back(t.2)) },
            left, trigger: (!left).then_some(trigger) };
        let by = super::glove::settled(&held, hold.glove(), hold.radii().1);
        Some(Seat { by: turn.go(V(by.0, if left { -by.1 } else { by.1 }, by.2)), turn, held: held.moved(by), palm: gun.back(palm.at - at) })
    }
}

/// The middle of what a fist was posed around.
pub(crate) fn root(hold: Hold, side: usize, palm: Part) -> V {
    palm.at - palm.turn.go(V(-0.012, (hold.radii().0 + 0.045) * if side == 0 { -1. } else { 1. }, 0.))
}

/// How much of the hand under a gun is round the powder horn, and how much round the rod, while the gun is loaded. What is left of
/// it lies on the gun.
pub(crate) fn loading(f: Figure, parts: &[Part]) -> (f32, f32) {
    static HORN: [OnceLock<Option<V>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let Some(Hold::Trigger(_)) = hold(f) else { return (0., 0.); };
    let palm = |parts: &[Part]| -> Option<V> {
        let (at, gun) = firearms::frame(f, parts)?;
        // A gun that was forged longer has its hand further out, and that is the same place on it.
        let V(x, y, z) = gun.back(parts.get(gem_matter::hands::limb_anchors(f)[0]?.0)?.at - at);
        Some(V(x / gun.0.dot(gun.0), y / gun.1.dot(gun.1), z / gun.2.dot(gun.2)))
    };
    let horn = HORN[f as usize].get_or_init(|| {
        let mut posed = vec![];
        gem_matter::pose(f, gem_matter::Act::Open, 2. / 7., &mut posed);
        palm(&posed)
    });
    let (Some(at), Some(horn)) = (palm(parts), *horn) else { return (0., 0.); };
    let off = Hold::GunSupport(f).seat(0).filter(|_| gem_matter::hands::two_handed(f)).map_or(1., |seat| gem_matter::smooth(0.02, 0.16, (at - seat.palm).len()));
    let pours = off * (1. - gem_matter::smooth(0.05, 0.16, (at - horn).len()));
    (pours, off - pours)
}

/// A smooth, closed surface along a bent finger or a cloth sleeve.
fn tube(mesh: &mut Vec<Vertex>, rows: &[Row], edge: impl Fn(usize) -> V, finish: impl Fn(usize) -> Finish) {
    let ring = |i: usize| {
        let (at, x, y) = rows[i];
        let before = rows[i.saturating_sub(1)].0;
        let after = rows[(i + 1).min(rows.len() - 1)].0;
        let r = aim(after - before, edge(i));
        std::array::from_fn::<_, SIDES, _>(|j| {
            let (s, c) = (TAU * j as f32 / SIDES as f32).sin_cos();
            let p = at + r.0 * (x * c) + r.1 * (y * s);
            let normal = (r.0 * (c / x) + r.1 * (s / y)).norm();
            Vertex { at: array(p), normal: array(normal), local: [c, s, i as f32 / 12.], color: finish(i), depth: 0.02 }
        })
    };
    let mut lower = ring(0);
    for i in 1..rows.len() {
        let upper = ring(i);
        for j in 0..SIDES {
            let k = (j + 1) % SIDES;
            mesh.extend([lower[j], lower[k], upper[k], lower[j], upper[k], upper[j]]);
        }
        lower = upper;
    }
    for (i, end) in [(0, -1.), (rows.len() - 1, 1.)] {
        let next = if i == 0 { 1 } else { i - 1 };
        let normal = array((rows[i].0 - rows[next].0).norm());
        let points = ring(i);
        let at = array(rows[i].0);
        let cap = Vertex { at, local: [0., 0., i as f32 / 12.], normal, color: finish(i), depth: 0.02 };
        for j in 0..SIDES {
            let k = (j + 1) % SIDES;
            let (a, b) = if end < 0. { (k, j) } else { (j, k) };
            mesh.extend([cap, Vertex { normal, ..points[a] }, Vertex { normal, ..points[b] }]);
        }
    }
}

/// Roll the glove around the handle toward the forearm, however far that is. The fingers keep their distance from the haft.
fn toward_elbow(palm: R, root: V, elbow: V, hem: V) -> R {
    let V(x, y, _) = palm.back(elbow - root);
    let reach = x.hypot(y);
    let offset = (hem.1 / reach.max(0.10)).clamp(-0.88, 0.88).asin();
    let turn = (-y).atan2(-x) + offset;
    palm.then(gem_matter::yaw(turn * ((reach - 0.07) / 0.12).clamp(0., 1.)))
}

/// A haft lies aslant in the palm, from the root of the forefinger to the heel. The fingers stay square to it, and
/// between the knuckles and the heel the hand goes over from the one to the other.
struct Slant { turn: R, side: f32 }

impl Slant {
    /// The most of it, as an angle.
    const MOST: f32 = 0.46;

    fn new(hem: V, elbow: V, side: f32) -> Self {
        let away = (elbow - V(-0.057, hem.1, hem.2)).norm();
        let by = (-away.2).clamp(-1., 1.).asin() * 0.6;
        let (s, c) = by.clamp(-Self::MOST, Self::MOST).sin_cos();
        Self { turn: R(V(c, 0., s), V(0., 1., 0.), V(-s, 0., c)), side }
    }

    fn share(&self, V(x, y, _): V) -> f32 {
        // What has gone round under the haft holds on to it.
        gem_matter::smooth(0., 1., (0.045 - x) / 0.102) * if x < -0.057 { 1. } else { gem_matter::smooth(-0.01, 0.035, y * self.side) }
    }
    fn lay(&self, at: V, share: f32) -> V { at.lerp(self.turn.go(at), share) }
}

/// The heel and cuff flex toward the elbow while the grasp stays on the handle.
struct Wrist {
    heel: V,
    turn: R,
}

impl Wrist {
    fn new(hem: V, elbow: V) -> Self {
        let heel = V(-0.057, hem.1, hem.2);
        let away = (elbow - heel).norm();
        let x = R::ID.0.lerp(-away, 0.49).norm();
        let y = R::ID.2.cross(x).norm();
        Self { heel, turn: R(x, y, x.cross(y)) }
    }

    fn bend(&self, at: V) -> (V, f32) {
        let u = ((self.heel.0 - at.0) / 0.079).clamp(0., 1.);
        let flex = u * u * (3. - 2. * u);
        // A wrist is narrower than the hand before it.
        let off = at - self.heel;
        let thin = 1. - 0.18 * flex;
        let off = V(off.0, off.1 * thin, off.2 * thin);
        ((self.heel + off).lerp(self.heel + self.turn.go(off), flex), flex)
    }
}

/// How the fingers are, which is all that the hand is closed by.
#[derive(Clone, Copy, PartialEq)]
struct Grasp { hold: Hold, side: usize, open: f32, width: f32, hook: f32, pinch: f32 }
/// A hand as it was laid last, about what it holds and before the eye has any part in it. `closed`: its places with how far each goes aslant.
/// `bent`: for which slant and wrist `places` are.
struct Laid { of: Grasp, closed: Vec<(Vertex, f32)>, bent: Option<(R, R)>, places: Vec<Vertex> }
/// So many of them stay. An arm has seldom more than two in one picture.
const LAID: usize = 4;

pub(crate) struct Sleeve {
    parts: [usize; WIDE],
    colors: [Finish; WIDE],
    /// What each of them is made of.
    stuffs: [Stuff; WIDE],
    radius: f32,
    /// How long the upper arm and the forearm are in grains.
    long: [f32; 2],
    marks: Marks,
    pub(super) bracer: Option<Bracer>,
    /// What the glove is of and looks like, if it goes with what is worn; and in how many eighths the arm is wet.
    glove: Option<(Finish, Stuff, bool)>,
    wet: u8,
    laid: RefCell<Vec<Laid>>,
}

/// Bare hands go down in dark leather that keeps their own cast, so that they stand out from the wood they hold.
/// A glove that is as dark already stays as it is. The shape of the hand says only where it is lighter and darker: how brown it is, is said here.
fn leather([r, g, b, gloss]: Finish) -> Finish {
    let light = 0.30 * r + 0.59 * g + 0.11 * b;
    let k = 0.87 * (LEATHER / light.max(0.01)).min(1.);
    let own = |c: f32, warm: f32| gem_matter::lerp(light, c, 0.7) * k * warm;
    [own(r, 0.76), own(g, 0.66), own(b, 0.56), gloss * 0.23]
}

impl Sleeve {
    /// Match the class's upper sleeve, forearm and hand in the same blueprint that supplies the pose.
    pub(crate) fn of(body: &Body, side: usize) -> Option<Self> {
        let zone = [Zone::ArmL, Zone::ArmR][side];
        // What is missing, hot or spent is seen in its marks. Without half its grains there is no arm to put a sleeve on.
        if body.share(zone) < THERE { return None; }
        let mut parts = [usize::MAX; WIDE];
        for s in plan(Figure::OwnLimbs).slots.iter().filter(|s| s.zone == zone) {
            let id = s.part as usize;
            if parts.contains(&id) { continue; }
            let at = parts.partition_point(|&p| p < id);
            if at == parts.len() { return None; }
            parts[at..].rotate_right(1);
            parts[at] = id;
        }
        if parts.contains(&usize::MAX) { return None; }

        let mut colors = [[0.; 3]; WIDE];
        let mut counts = [0.; WIDE];
        let mut of = [const { vec![] }; WIDE];
        let mut radius: f32 = 0.;
        let mut long = [0f32; 2];
        for s in &plan(Figure::OwnLimbs).slots {
            if s.zone != zone || s.core { continue; }
            if let Some(i) = parts.iter().position(|&id| id == s.part as usize) {
                // The sleeve as it was made: what lies on it, and what it has turned into, are its marks.
                for (sum, c) in colors[i].iter_mut().zip(s.rgb) { *sum += f32::from(c); }
                of[i].push(s.stuff);
                counts[i] += 1.;
                if i == 1 { radius = radius.max(s.at.0.hypot(s.at.1)); }
                if i < 2 { long[i] = long[i].max(s.at.2); }
            }
        }
        if counts.contains(&0.) { return None; }
        let gloss = [0.14, 0.15, 0.24];
        let colors = std::array::from_fn(|i| {
            let [r, g, b] = colors[i].map(|c| (c / (235. * counts[i])).min(1.));
            [r, g, b, gloss[i]]
        });
        Some(Self { parts, colors, stuffs: of.map(|s| most(&s)), radius: radius.clamp(0.058, 0.125), long, marks: Marks::of(body, zone), bracer: None, glove: None, wet: 0, laid: RefCell::default() })
    }

    /// The plate over the forearm and the glove that goes with it, as their wearer has them now. True if what lost hearts leave is seen
    /// otherwise from now on, which a hard glove covers in part.
    pub(crate) fn wear(&mut self, gear: &gem_core::gear::Gear, side: usize) -> bool {
        let hard = |g: &Self| g.glove.is_some_and(|g| g.2);
        let was = hard(self);
        (self.bracer, self.glove) = (Bracer::of(gear, side), super::worn::glove(gear, side));
        hard(self) != was
    }
    /// Whether nothing at all lies on it.
    #[cfg(test)]
    pub(crate) fn clean(&self) -> bool { self.marks.none() && self.glove.is_none() && self.wet == 0 }
    /// What lost hearts have left on it.
    pub(crate) fn batter(&mut self, p: &gem_core::Player, side: usize) { self.marks.batter(&gem_core::battered::hurts(p, side == 1), [Zone::ArmL, Zone::ArmR][side]); }
    /// How wet it is, in eighths.
    pub(crate) fn soaks(&mut self, eighths: u8) { self.wet = eighths; }
    #[cfg(test)]
    pub(crate) fn plated(&self) -> bool { self.bracer.is_some() }

    /// An arm of grains is as long as the figure's own, which is shorter than the sleeve: it is stretched out straight along
    /// the sleeve, from the hand back.
    pub(crate) fn gather(&self, parts: &mut [Part]) {
        let [upper, lower, hand] = self.parts;
        let back = parts[lower].turn.2;
        parts[lower].at = parts[hand].at - back * self.long[1];
        parts[upper] = Part { at: parts[lower].at - back * self.long[0], turn: parts[lower].turn };
    }

    /// The sleeve a companion has, on the arm before the eye.
    #[cfg(test)]
    fn tube(&self, out: &mut Vec<Vertex>, scratch: &mut Vec<Vertex>, hold: Hold, side: usize, palm: Part, cuff: Part, parts: &[Part]) -> bool {
        let [upper, lower, _] = self.places(parts);
        self.draw_arm(Onto::Mesh(out), scratch, hold, side, palm, [upper, lower, cuff.at - cuff.turn.2 * 0.085], &|v| v, V::default(), V::default(), None, (0., 1., (0., 0.)))
    }

    /// The shoulder, the elbow and the wrist of a posed arm.
    pub(crate) fn places(&self, parts: &[Part]) -> [V; 3] { self.parts.map(|i| parts[i].at) }

    /// The wrist and both sleeves move with the same pose as the blade. Color and size come from the delver.
    pub(crate) fn draw(&self, out: &mut Flesh, scratch: &mut Vec<Vertex>, hold: Hold, side: usize,
        palm: Part, cuff: Part, parts: &[Part], go: &impl Fn(V) -> V, eye: V, shift: V, string: Option<V>, (open, width, fingers): (f32, f32, (f32, f32))) -> bool
    {
        let [upper, lower, _] = self.parts.map(|i| parts.get(i));
        let (Some(upper), Some(lower)) = (upper, lower) else { return false; };
        let wrist = cuff.at - cuff.turn.2 * 0.085;
        self.draw_arm(Onto::Flesh(out), scratch, hold, side, palm, [upper.at, lower.at, wrist], go, eye, shift, string, (open, width, fingers))
    }

    pub(crate) fn in_world(&self, out: &mut Vec<Vertex>, scratch: &mut Vec<Vertex>, HoldAt { hold, grip, side, open }: HoldAt,
        [shoulder, elbow]: [V; 2], yaw: R, origin: V) -> bool
    {
        let hand = if side == 0 { -1. } else { 1. };
        let forearm = grip.at - elbow;
        let radial = forearm - grip.turn.2 * forearm.dot(grip.turn.2);
        let share = gem_matter::smooth(0.03, 0.13, radial.len());
        let near = aim(grip.turn.2, radial);
        let turn = if share == 0. { grip.turn } else { grip.turn.blend(near, share) };
        let palm = Part { at: grip.at + turn.go(V(-0.012, (hold.radii().0 + 0.045) * hand, 0.)), turn };
        let first = out.len();
        let drawn = self.draw_arm(Onto::Mesh(out), scratch, hold, side, palm, [shoulder, elbow, grip.at], &|v| yaw.go(v),
            origin, V::default(), None, (open, 1., (0., 0.)));
        for vertex in &mut out[first..] { vertex.depth = 1.; }
        drawn
    }

    /// The one before the eye in the world, where it takes hold of something that lies there. `size`: of the one before the eye.
    pub(crate) fn reach(&self, out: &mut Flesh, scratch: &mut Vec<Vertex>, HoldAt { hold, grip, side, open }: HoldAt,
        joints: [V; 2], size: f32, eye: V) -> bool
    {
        let there = |p: V| (p - eye) * (1. / size);
        let [shoulder, elbow] = joints.map(there);
        let hand = if side == 0 { -1. } else { 1. };
        let palm = Part { at: there(grip.at) + grip.turn.go(V(-0.012, (hold.radii().0 + 0.045) * hand, 0.)), turn: grip.turn };
        let first = out.corners.len();
        let drawn = self.draw_arm(Onto::Flesh(out), scratch, hold, side, palm, [shoulder, elbow, there(grip.at)], &|v| v * size,
            eye, V::default(), None, (open, 1., (0., 0.)));
        for vertex in &mut out.corners[first..] { vertex.depth = 1.; }
        drawn
    }

    /// The one before the eye with its hand, its shoulder and its elbow where they were worked out to be, and not where a figure has them.
    pub(crate) fn before_eye(&self, out: &mut Flesh, scratch: &mut Vec<Vertex>, HoldAt { hold, grip, side, open }: HoldAt,
        [shoulder, elbow]: [V; 2], width: f32, go: &impl Fn(V) -> V, eye: V) -> bool
    {
        let hand = if side == 0 { -1. } else { 1. };
        let palm = Part { at: grip.at + grip.turn.go(V(-0.012, (hold.radii().0 + 0.045) * hand, 0.)), turn: grip.turn };
        self.draw_arm(Onto::Flesh(out), scratch, hold, side, palm, [shoulder, elbow, grip.at], go, eye, V::default(), None, (open, width, (0., 0.)))
    }

    fn draw_arm(&self, onto: Onto, scratch: &mut Vec<Vertex>, hold: Hold, side: usize,
        palm: Part, [shoulder, elbow, wrist]: [V; 3], go: &impl Fn(V) -> V, eye: V, shift: V, string: Option<V>,
        (open, width, fingers): (f32, f32, (f32, f32))) -> bool
    {
        if (elbow - shoulder).len() < 0.06 || (wrist - elbow).len() < 0.06 { return false; }

        let (_, radius) = hold.radii();
        let palm_side = if side == 0 { -1. } else { 1. };
        // How much of the hand is where it rests, and not at what else it does.
        let (hook, pinch) = fingers;
        let rest = 1. - hook - pinch;
        let root = root(hold, side, palm) + hold.seat(side).map_or(V::default(), |seat| palm.turn.go(seat.by) * rest);
        let fit = |r: R| R(go(r.0), go(r.1), go(r.2));
        let origin = |p| eye + go(p + shift);
        let (skin, of) = self.glove.map_or_else(|| (leather(self.colors[2]), self.stuffs[2]), |g| (g.0, g.1));
        let from = origin(root);
        let hand = hold.hand(side, false);
        // Open the grasp to the section of the hilt without scaling up the wrist or the fingers.
        let refit = |V(x, y, z): V| {
            if width == 1. { return V(x, y, z); }
            let k = 1. + (width - 1.) * radius / x.hypot(y).max(radius);
            V(x * k, y * k, z)
        };
        let glove = hold.glove();
        let hem_at = refit(V(-0.138, (radius + 0.044) * palm_side, 0.011 * glove.along()));
        let grip = hold.turned(side, palm.turn, root, elbow, hem_at);
        let grip = if rest < 1. && hold.seat(side).is_some() { toward_elbow(palm.turn, root, elbow, hem_at).blend(grip, rest) } else { grip };
        let slant = Slant::new(hem_at, if !hold.fixed_contact() { grip.back(elbow - root) } else { V(-1., hem_at.1, hem_at.2) }, palm_side);
        let bent = Wrist::new(hem_at, slant.turn.back(grip.back(elbow - root)));
        let put = Put::new(from, fit(grip));
        // First the fingers, then the wrist, and last where all of it is.
        let close = |mut v: Vertex| {
            let at = refit(vector(v.at));
            v.at = array(at);
            (v, slant.share(at))
        };
        let bend = |(mut v, share): (Vertex, f32)| {
            let at = vector(v.at);
            let (mut to, mut normal) = (at, vector(v.normal));
            if at.0 < bent.heel.0 {
                let (at, flex) = bent.bend(at);
                (to, normal) = (at, normal.lerp(bent.turn.go(normal), flex));
            }
            v.at = array(slant.lay(to, share));
            v.normal = array(slant.lay(normal, share).norm());
            v
        };
        let draw = |v: Vertex| put.on(bend(close(v)), skin);
        let contact = root + palm.turn.go(gem_matter::hands::STRING_HOOK);
        let t = if matches!(hold, Hold::Nock) {
            string.map_or(0., |nock| (((nock - contact).len() - 0.025) / 0.17).clamp(0., 1.)).max(open)
        } else { open };
        let blend = |base: Vertex, other: &Vertex, weight| Vertex {
            at: array(vector(base.at).lerp(vector(other.at), weight)),
            normal: array(vector(base.normal).lerp(vector(other.normal), weight).norm()),
            ..base
        };
        let mut places = vec![];
        let (out, mut flesh) = match onto {
            Onto::Mesh(out) => (out, None),
            Onto::Flesh(flesh) => { places = std::mem::take(&mut flesh.places); places.clear(); (&mut places, Some(flesh)) }
        };
        let hand_at = out.len();
        // Six triangles meet in a vertex of the glove. It is bent for the first of them, and the others take it from there.
        let corners = super::glove::first_corners(side);
        let net = flesh.is_some().then(|| super::arm::net(side));
        let mut lays = |of: &dyn Fn(usize) -> Vertex| if let Some(net) = net {
            // A hand that holds on as it did only goes where it is now.
            let (now, turns) = (Grasp { hold, side, open: t, width, hook, pinch }, (slant.turn, bent.turn));
            let mut all = self.laid.borrow_mut();
            let mut laid = match all.iter().position(|l| l.of == now) {
                Some(i) => all.remove(i),
                None => {
                    if all.len() == LAID { all.remove(0); }
                    Laid { of: now, closed: net.hand.iter().map(|&i| close(of(i as usize))).collect(), bent: None, places: vec![] }
                }
            };
            if laid.bent != Some(turns) {
                laid.places.clear();
                laid.places.extend(laid.closed.iter().map(|&v| bend(v)));
                laid.bent = Some(turns);
            }
            out.extend(laid.places.iter().map(|v| put.on(*v, skin)));
            all.push(laid);
        } else {
            for i in 0..hand.len() {
                let first = corners[i] as usize;
                let v = if first < i { out[hand_at + first] } else { draw(of(i)) };
                out.push(v);
            }
        };
        if hook + pinch > 0. {
            let [hooked, pinched] = hold.others().map(|other| other.hand(side, false));
            lays(&|i| {
                let (brace, hook_mesh, pinch_mesh) = (hand[i], &hooked[i], &pinched[i]);
                let at = vector(brace.at) * rest + vector(hook_mesh.at) * hook + vector(pinch_mesh.at) * pinch;
                let normal = vector(brace.normal) * rest + vector(hook_mesh.normal) * hook + vector(pinch_mesh.normal) * pinch;
                Vertex { at: array(at), normal: array(normal.norm()), ..brace }
            });
        } else if t > 0. {
            let opened = hold.hand(side, true);
            lays(&|i| blend(hand[i], &opened[i], t));
        } else {
            lays(&|i| hand[i]);
        }
        say(&mut out[hand_at..], of);
        let sleeve_of = |part: usize| { let [r, g, b, gloss] = self.colors[part]; [r, g, b, lying(self.stuffs[part].lies() as u8 as f32, gloss)] };
        // The glove keeps where each vertex is on the open hand, five times as large. That is the same whatever it holds, so what
        // lies on the hand stays where it is when the weapon changes.
        let spots = super::glove::spots(side);

        let wrist_turn = grip.then(slant.turn).then(bent.turn);
        let hem = root + grip.go(slant.turn.go(bent.bend(hem_at).0));
        if let (Some(flesh), Some(net)) = (flesh.take(), net) {
            // The arm grows onto the hand's own places.
            let arm = super::arm::lay(out, side, [shoulder, elbow], wrist_turn, self.radius, [sleeve_of(0), sleeve_of(1)], (origin(V::default()), fit(R::ID)));
            let on = super::arm::spots(side);
            self.marks.weave(2 + side, flesh, out, &net.order, self.wet, |i| i.checked_sub(hand.len()).map_or_else(|| spots[i], |i| on[i]));
            if let Some(bracer) = &self.bracer {
                scratch.clear();
                bracer.draw(scratch, &arm.rings());
                super::worn::soak(scratch, self.wet);
                let put = Put::new(origin(V::default()), fit(R::ID));
                flesh.wears(scratch.iter().map(|v| put.on(*v, [1.; 4])));
            }
            flesh.places = places;
            return true;
        }
        self.marks.lay(side, out, hand_at, |i| spots[i]);
        // Keep the cuff on the glove axis and round the rest of the sleeve back to the elbow.
        let join = ((hem - elbow).len() * 0.22).min(0.16);
        let cuff_at = hem - wrist_turn.0 * join;
        let forearm = |t| elbow.lerp(cuff_at, t).lerp(cuff_at.lerp(hem, t), t);
        let edge = V(0., 0., 1.);
        let end = (0.054 * glove.along(), 0.038);
        let top = self.radius * SLEEVE_TOP;
        // The thinnest arm still narrows to its wrist.
        let top = (top.max(end.0 * 1.25), top.max(end.1 * 1.25));
        let (end_at, cuff_along) = (hem, wrist_turn.0);
        let whole = (end_at - elbow).len();
        scratch.clear();
        // One sleeve from the shoulder, round the elbow and down to a dark binding at the wrist. It only ever gets narrower.
        let sleeve: [Row; ROWS] = std::array::from_fn(|i| match i {
            0 => (shoulder, top.0 * 1.12, top.1 * 1.12),
            1 => (shoulder.lerp(elbow, 0.6), top.0 * 1.06, top.1 * 1.06),
            _ => {
                let down = i - 2;
                let (at, t) = if let Some(&t) = DOWN_SLEEVE.get(down) { (forearm(t), t) } else {
                    // A companion's arm is short, and so is its cuff.
                    let back = CUFF[down - DOWN_SLEEVE.len()] * (whole * 2.).min(1.);
                    (end_at - cuff_along * back, 1. - back / whole)
                };
                let k = gem_matter::smooth(0.1, 1., t);
                (at, gem_matter::lerp(top.0, end.0, k), gem_matter::lerp(top.1, end.1, k))
            }
        });
        let seam = |i: usize| edge.lerp(wrist_turn.2, ((i as f32 - 3.) / 7.).clamp(0., 1.));
        tube(scratch, &sleeve, seam, |i| {
            let (part, shade) = if i < 2 { (0, 0.84) } else if i >= BINDING { (1, HEM) } else { (1, 0.86) };
            let [r, g, b, gloss] = sleeve_of(part);
            [r * shade, g * shade, b * shade, gloss]
        });
        let put = Put::new(origin(V::default()), fit(R::ID));
        let tube_at = out.len();
        out.extend(scratch.iter().map(|v| put.on(*v, [1.; 4])));
        // The seam runs along the side of the hand, a quarter of a turn from its back.
        let round = |j: usize| { let (s, c) = (TAU * j as f32 / SIDES as f32).sin_cos(); (-palm_side * c).atan2(-palm_side * s) / TAU };
        self.marks.lay(usize::MAX - side, out, tube_at, |v| {
            let (row, j) = (v / (6 * SIDES), v / 6 % SIDES);
            let (up, on) = [(0, 0), (0, 1), (1, 1), (0, 0), (1, 1), (1, 0)][v % 6];
            if row + 1 >= ROWS { return Spot { along: if v / 3 < (ROWS - 1) * 2 * SIDES + SIDES { 3. } else { 1. }, round: 0. }; }
            Spot { along: ALONG[row + up], round: round(j + on) }
        });
        if let Some(bracer) = &self.bracer {
            let rings: Vec<Ring> = (2..ROWS).rev().map(|i| {
                let (at, x, y) = sleeve[i];
                let r = aim(sleeve[(i + 1).min(ROWS - 1)].0 - sleeve[i - 1].0, seam(i));
                let (back, up) = (r.1 * -palm_side, r.2 * -1.);
                Ring { at, turn: R(back, up.cross(back), up), half: (y, x), along: ALONG[i] }
            }).collect();
            scratch.clear();
            bracer.draw(scratch, &rings);
            out.extend(scratch.iter().map(|v| put.on(*v, [1.; 4])));
        }
        true
    }
}

/// Where an arm goes: that of another, or the player's own before the eye.
enum Onto<'a> { Mesh(&'a mut Vec<Vertex>), Flesh(&'a mut Flesh) }

pub(crate) struct HoldAt { pub hold: Hold, pub grip: gem_matter::moves::Grip, pub side: usize, pub open: f32 }

/// Where a mesh is put, with what its normals need for it worked out once for all of them.
pub(super) struct Put { at: V, turn: R, normals: R, sign: f32 }

impl Put {
    pub(super) fn new(at: V, turn: R) -> Put {
        let R(a, b, c) = turn;
        let x = b.cross(c);
        Put { at, turn, normals: R(x, c.cross(a), a.cross(b)), sign: if a.dot(x) < 0. { -1. } else { 1. } }
    }
    /// It is done to every corner of what is before the eye, in every picture.
    #[inline(always)]
    pub(super) fn on(&self, mut v: Vertex, finish: Finish) -> Vertex {
        v.normal = array(self.normals.go(vector(v.normal)).norm() * self.sign);
        v.at = array(self.at + self.turn.go(vector(v.at)));
        for (v, k) in v.color.iter_mut().zip(finish) { *v *= k; }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, hands, moves, pose};

    #[test]
    fn a_hand_that_is_only_carried_about_looks_as_if_it_were_laid_anew() {
        let (eye, joints) = (V(9.5, 8.6, 0.6), [V(-0.5, -0.4, -0.7), V(0.1, -0.2, -0.6)]);
        let sleeve = |side: usize| Sleeve::of(&Body::whole(Figure::OwnLimbs), side).unwrap();
        let lay = |s: &Sleeve, (hold, side, open, width): (Hold, usize, f32, f32), at: V, tilt: f32, eye: V| {
            let (mut flesh, mut scratch) = (Flesh::default(), vec![]);
            let grip = moves::Grip { at, turn: aim(V(tilt, 0.2, 1.), V(1., 0., 0.)) };
            assert!(s.before_eye(&mut flesh, &mut scratch, HoldAt { hold, grip, side, open }, joints, width, &|v| V(v.1, -v.0, v.2), eye));
            (bytemuck::cast_slice::<_, u32>(&flesh.corners).to_vec(), flesh.order)
        };
        for side in 0..2 {
            let mut kept = sleeve(side);
            let (rest, away) = (V(0.9, 0., -0.35), V(0.9, 0.1, -0.3));
            let sword = (Hold::Sword, side, 0., 1.);
            // The eye goes about, the hand stirs, the fingers open, the haft is another one, and it all comes back again.
            for (i, (how, at, tilt, eye, wet)) in [(sword, rest, 0., eye, 0), (sword, rest, 0., eye, 0), (sword, rest, 0., eye + V(0.3, 0.1, 0.02), 0), (sword, away, 0., eye, 0), (sword, rest, 0.3, eye, 0),
                ((Hold::Sword, side, 0.5, 1.), rest, 0.3, eye, 0), ((Hold::Sword, side, 0., 1.3), rest, 0.3, eye, 0), ((Hold::Axe, side, 0., 1.), rest, 0.3, eye, 0), ((Hold::Fist, side, 0., 1.), rest, 0., eye, 0),
                (sword, rest, 0., eye, 0), (sword, rest, 0., eye, 6), (sword, rest, 0., eye, 0)].into_iter().enumerate() {
                let mut anew = sleeve(side);
                anew.soaks(wet);
                kept.soaks(wet);
                assert!(lay(&kept, how, at, tilt, eye) == lay(&anew, how, at, tilt, eye), "side {side}, the {i}. time");
            }
            // And what was closed is not closed again for as long as nothing about the fingers is another.
            let of = |s: &Sleeve| s.laid.borrow().last().map(|l| (l.closed.as_ptr(), l.places.len()));
            let was = of(&kept);
            let seen = [(rest, 0., 0), (away, 0.2, 0), (rest, 0., 6)].map(|(at, tilt, wet)| { kept.soaks(wet); let all = lay(&kept, sword, at, tilt, eye); assert_eq!(of(&kept), was); all });
            assert!(seen[0] != seen[1] && seen[0] != seen[2], "a bent wrist and a wet sleeve are seen at once");
            assert!(kept.laid.borrow().len() <= LAID);
        }
    }

    #[test]
    fn each_rigged_glove_closes_on_and_releases_the_hilt() {
        for hold in [Hold::Maul, Hold::Greatsword, Hold::Sword, Hold::Axe, Hold::Knife,
            Hold::Spear, Hold::Bill, Hold::Pick, Hold::Staff, Hold::Flail, Hold::Shield, Hold::Lantern, Hold::Torch] {
            let radius = hold.radii().1;
            let along = hold.glove().along();
            for side in 0..2 {
                let sign = if side == 0 { -1. } else { 1. };
                let closed = hold.hand(side, false);
                let open = hold.hand(side, true);
                assert_eq!(closed.len(), open.len());
                for z in [0.049, 0.015, -0.019, -0.050].map(|z| z * along) {
                    let contact = |v: &&Vertex| {
                        let V(x, y, axial) = vector(v.at);
                        (axial - z).abs() < 0.017 && y * sign < -radius * 0.72
                            && (x.hypot(y) - radius).abs() < 0.010
                    };
                    assert!(closed.iter().filter(contact).count() >= 4, "{hold:?} side {side}, digit near {z}");
                    assert!(open.iter().filter(contact).count() == 0, "side {side} never opens");
                }
            }
        }
    }

    #[test]
    fn an_arm_with_blood_soot_and_rime_on_it_is_still_a_sleeve_of_its_own_colors() {
        use gem_core::wounds::Ail;
        let sleeve = |wounds: &[Ail], side: usize| {
            let mut w = gem_core::World::lab(7);
            for a in wounds { w.lab_wound(*a, 1.); }
            let limb = gem_core::seen::limb_of(w.delver, &w.player, 0, [Zone::ArmL, Zone::ArmR][side]);
            let _view = moves::near_view(gem_core::seen::figure(w.delver));
            (Sleeve::of(&limb, side).expect("a mesh"), gem_core::seen::Shows::of(w.delver, &w.player))
        };
        for side in 0..2 {
            let (clean, shows) = sleeve(&[], side);
            for wounds in [&[Ail::Bleed][..], &[Ail::Burn], &[Ail::Chill], &[Ail::Bleed, Ail::Burn, Ail::Chill]] {
                let (marked, now) = sleeve(wounds, side);
                assert_eq!(marked.colors, clean.colors, "{wounds:?}");
                assert!(now != shows, "{wounds:?} would not be drawn anew");
            }
        }
    }

    #[test]
    fn the_viewmodel_drops_the_hidden_glove_with_its_plates_and_keeps_the_weapon() {
        for weapon in [gem_core::Weapon::Maul, gem_core::Weapon::Greatsword, gem_core::Weapon::Knife] {
            let mut world = gem_core::World::lab(7);
            world.lab_gear(0., true, false);
            let f = weapon.arm();
            let mut body = gem_core::gear::hand(f, Some(weapon), &world.player.gear, 0);
            let arm = |slot: &gem_matter::Slot| matches!(slot.over, Zone::ArmL | Zone::ArmR);
            let count = |body: &Body, filter: &dyn Fn(&gem_matter::Slot) -> bool| {
                plan(f).slots.iter().zip(&body.skin).filter(|(s, g)| g.held && filter(s)).count()
            };
            let old = count(&body, &|s| arm(s) && !s.worn);
            let plates = count(&body, &|s| arm(s) && s.worn);
            let blade = count(&body, &|s| s.over == Zone::Held);
            assert!(old > 0 && plates > 0 && blade > 0, "{weapon:?} has incomplete fixture");
            gem_core::seen::clear_grip_limbs(f, &mut body);
            // What is worn on the arm is drawn round the sleeve that is seen, not where the hidden glove was.
            assert_eq!(count(&body, &arm), 0, "{weapon:?}");
            assert_eq!(count(&body, &|s| s.over == Zone::Held), blade, "{weapon:?}");
        }
    }

    fn pads(hold: Hold, side: usize, open: bool, digit: u8, tip_only: bool) -> impl Iterator<Item = V> {
        hold.hand(side, open).iter().zip(super::super::glove::digits(side))
            .filter(move |(_, (id, distal))| digit == *id && (!tip_only || *distal))
            .map(|(v, _)| vector(v.at))
    }

    #[test]
    fn a_fist_closes_the_gap_left_by_a_weapon_grip() {
        for side in 0..2 {
            let sign = if side == 0 { -1. } else { 1. };
            for digit in 1..=4 {
                let closed = pads(Hold::Fist, side, false, digit, true);
                let old = pads(Hold::Torch, side, false, digit, true);
                let span = |points: Vec<V>| {
                    assert!(!points.is_empty());
                    points.iter().map(|p| p.1 * sign).sum::<f32>() / points.len() as f32
                };
                assert!(span(closed.collect()) > span(old.collect()) + 0.045);
                assert!(span(pads(Hold::Fist, side, true, digit, true).collect()) > 0.065);
            }
        }
    }

    #[test]
    fn the_bow_hand_supports_the_stave_with_the_thumb_pad_and_relaxed_fingers() {
        assert!(pads(Hold::Bow, 0, false, 5, false).any(|V(x, y, z)| (-0.042..=-0.031).contains(&x)
            && y.abs() < 0.017 && (0.032..0.084).contains(&z)), "the thumb pad misses the back of the riser");
        for digit in [3, 4] {
            let pads: Vec<_> = pads(Hold::Bow, 0, false, digit, true).collect();
            assert!(!pads.is_empty() && pads.iter().all(|v| v.0 > 0.006), "a relaxed finger curls back around the handle");
        }
        let edge = |digit| pads(Hold::Bow, 0, false, digit, true).map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
        assert!(edge(4) > edge(3), "the fingers should release the stave in a staggered shape");
    }

    #[test]
    fn the_bow_draw_fingers_hold_the_nock_and_clear_it_on_release() {
        let f = Figure::ArmBow;
        let mut parts = vec![];
        let [_, Some((palm, _))] = hands::limb_anchors(f) else { panic!("the bow has a draw hand"); };
        let contact = |parts: &[Part]| {
            let at = parts[palm];
            at.at + at.turn.go(hands::STRING_HOOK - V(-0.012, 0.055, 0.))
        };
        for pull in [0.20, 0.55, 1.] {
            pose(f, Act::Cast, pull, &mut parts);
            let string = super::super::bow_nock(&parts).unwrap();
            assert!((contact(&parts) - string).len() < 0.006, "the draw fingers missed the nock at {pull}");
            hands::bow_release(pull, 0.23, &mut parts);
            let string = super::super::bow_nock(&parts).unwrap();
            assert!((contact(&parts) - string).len() > pull * 0.25, "the open hand still followed the string at {pull}");
        }
    }

    #[test]
    fn the_next_arrow_travels_with_the_draw_hand_to_the_string() {
        let f = Figure::ArmBow;
        let mut parts = vec![];
        let [Some((support, _)), Some((palm, _))] = hands::limb_anchors(f) else { panic!("the bow has two grips"); };
        pose(f, Act::Idle, 0., &mut parts);
        let steady = parts[support];
        let string = super::super::bow_nock(&parts).unwrap();
        let palm_at = parts[palm];
        let (empty, open) = hands::bow_nocking(0.20, &mut parts);
        assert!(empty.is_none() && open > 0.9, "open fingers reach for the shaft");
        let raised = super::super::bow_nock(&parts).unwrap();
        assert!((parts[palm].at - raised - (palm_at.at - string)).len() > 0.3, "the hand leaves the string");
        let mut distance = f32::INFINITY;
        for phase in [0.42, 0.60, 0.85, 1.] {
            let (shaft, open) = hands::bow_nocking(phase, &mut parts);
            let shaft = shaft.expect("the hand carries the shaft after the pickup");
            let fingers = parts[palm].put(hands::STRING_HOOK - V(-0.012, 0.055, 0.));
            assert!((shaft.at - fingers).len() < 0.006 && open == 0., "the shaft stays with the closed fingers at {phase}");
            let raised = super::super::bow_nock(&parts).unwrap();
            assert!((parts[support].at - raised - (steady.at - string)).len() < 0.001);
            let left = (shaft.at - raised).len();
            assert!(left < distance, "the shaft moves toward the string");
            distance = left;
        }
        assert!(distance < 0.006, "the shaft finishes on the string");
        assert_eq!(parts[support], steady);
        assert_eq!(super::super::bow_nock(&parts), Some(string));
    }

    #[test]
    fn the_hook_and_pinch_put_finger_pads_on_both_sides_of_their_contact() {
        for (hold, side) in [(Hold::Nock, 1), (Hold::CrossbowHook, 0)] {
            let V(x, y, z) = hands::STRING_HOOK;
            let hook = V(x, if side == 0 { -y } else { y }, z);
            for digit in 1..=3 {
                let gap = |open| pads(hold, side, open, digit, true).map(|v| {
                    let V(x, y, _) = v - hook;
                    x.hypot(y)
                }).fold(f32::INFINITY, f32::min);
                assert!(gap(false) < 0.012, "{hold:?} finger {digit} misses the cord by {:.3}", gap(false));
                if matches!(hold, Hold::Nock) {
                    assert!(gap(true) > 0.025, "release finger {digit} still touches the cord");
                }
            }
        }
        let V(x, y, z) = hands::BOLT_PINCH;
        let bolt = V(x, -y, z);
        for (digit, side) in [(1, 1.), (5, -1.)] {
            let close = pads(Hold::CrossbowPinch, 0, false, digit, true).any(|v| {
                let V(x, y, z) = v - bolt;
                y * side > 0. && x.hypot(y) < 0.019 && z.abs() < 0.028
            });
            assert!(close, "pinch digit {digit} misses its side of the seated bolt");
        }
    }

    #[test]
    fn the_crossbow_reload_draws_the_support_fingers_at_each_contact() {
        let f = Figure::ArmCrossbow;
        let _view = moves::near_view(Figure::Vagrant);
        let sleeve = Sleeve::of(&Body::whole(Figure::OwnLimbs), 0).unwrap();
        let [Some((palm, cuff)), _] = hands::limb_anchors(f) else { panic!("the crossbow has a support hand"); };
        let (mut posed, mut parts, mut scratch, mut mesh) = (vec![], vec![], vec![], Flesh::default());
        for (t, expected) in [(0.34, Hold::CrossbowHook), (0.82, Hold::CrossbowPinch), (1., Hold::CrossbowBrace)] {
            pose(f, Act::Open, t, &mut posed);
            let palm = posed[palm];
            let cuff = posed[cuff];
            moves::arm_in_view(0, palm, Hold::CrossbowBrace.wrist(0, 0.), cuff, &mut parts);
            mesh.clear();
            assert!(sleeve.draw(&mut mesh, &mut scratch, Hold::CrossbowBrace, 0,
                palm, cuff, &parts, &|v| v, V::default(), V::default(), None,
                (0., 1., hands::crossbow_fingers(Act::Open, t))));
            let root = palm.at - palm.turn.go(V(-0.012, -0.083, 0.));
            // The wrist flexes behind the palm. The front of the mesh still carries the contact pose exactly.
            let expected = expected.hand(0, false);
            let mut fingers = 0;
            for (drawn, local) in mesh.faces().iter().zip(expected) {
                let local = vector(local.at);
                if local.0 < -0.057 { continue; }
                fingers += 1;
                assert!((vector(drawn.at) - (root + palm.turn.go(local))).len() < 0.0001);
            }
            assert!(fingers > expected.len() / 2);
        }
    }

    const ARMS: [Figure; 21] = [Figure::ArmLantern, Figure::ArmSword, Figure::ArmSpear, Figure::ArmAxe, Figure::ArmPistol, Figure::ArmBlunderbuss,
        Figure::ArmShield, Figure::ArmMaul, Figure::ArmGreatsword, Figure::ArmBill, Figure::ArmKnife, Figure::ArmPick, Figure::ArmStaff, Figure::ArmFlail,
        Figure::ArmBow, Figure::ArmBailiff, Figure::ArmSurveyor, Figure::ArmRam, Figure::ArmCaster, Figure::ArmCrossbow, Figure::ArmSatchelRight];

    #[test]
    fn a_hand_at_rest_has_its_elbow_out_of_the_picture_and_no_stroke_shows_the_shoulder() {
        let _view = moves::near_view(Figure::Vagrant);
        let body = Body::whole(Figure::OwnLimbs);
        let (mut posed, mut parts) = (vec![], vec![]);
        for f in ARMS { for (side, anchor) in hands::limb_anchors(f).into_iter().enumerate() {
            let Some((palm, cuff)) = anchor else { continue; };
            let sleeve = Sleeve::of(&body, side).unwrap();
            for act in [Act::Idle, Act::Walk, Act::Attack, Act::Charge, Act::Open, Act::Carry, Act::Dive, Act::Cast] { let mut last: Option<(V, V)> = None; for t in 0..=56 {
                pose(f, act, t as f32 / 56., &mut posed);
                moves::arm_in_view(side, posed[palm], hold(f).unwrap_or(Hold::Fist).for_side(side).wrist(side, away(f, side, posed[palm])), posed[cuff], &mut parts);
                let [upper, lower, wrist] = sleeve.parts.map(|i| parts[i].at);
                assert!((wrist - posed[palm].at).len() < 0.001, "{f:?} {act:?} {t} side {side} loses its hand");
                assert!(upper.0 < -sleeve.radius, "{f:?} {act:?} {t} side {side} has a shoulder ahead of the eye: {upper:?}");
                if let Some((hand, elbow)) = last {
                    let (went, by) = ((lower - elbow).len(), (wrist - hand).len());
                    assert!(went < by * 2. + 0.12, "{f:?} {act:?} {t} side {side} throws its elbow {went:.3} as the hand goes {by:.3}");
                }
                last = Some((wrist, lower));
                if act != Act::Idle { continue; }
                // An arm comes from its own side of the body, however the wrist would like it. A shield is strapped on across it.
                let out = if side == 0 { -1. } else { 1. };
                assert!(f == Figure::ArmShield || (lower.1 - wrist.1) * out > -0.01, "{f:?} side {side} has its elbow before the body: {lower:?} for a hand at {wrist:?}");
                for (w, h) in [(1920, 1080), (2560, 1080), (844, 390)] {
                    let tan = 9. / 16.;
                    let fit = crate::hands::Fit::of(f, (tan * w as f32 / h as f32, tan));
                    let V(ahead, right, up) = fit.put(lower);
                    let out = (right.abs() - ahead * tan * w as f32 / h as f32).max(-up - ahead * tan);
                    assert!(ahead < 0. || out > sleeve.radius, "{f:?} side {side} shows its elbow at {w}x{h}: {lower:?}, {out:.3}");
                }
            } }
        } }
    }

    #[test]
    fn no_wrist_bends_further_than_a_wrist_can() {
        // A wrist goes sideways by some 35 degrees and up or down by twice that, and a hand that holds something by much less.
        let _view = moves::near_view(Figure::Vagrant);
        let sleeves = [0, 1].map(|side| Sleeve::of(&Body::whole(Figure::OwnLimbs), side).unwrap());
        let (mut posed, mut parts, mut wrong) = (vec![], vec![], vec![]);
        for f in ARMS { for (side, anchor) in hands::limb_anchors(f).into_iter().enumerate() {
            let Some((palm, cuff)) = anchor else { continue; };
            let held = hold(f).unwrap_or(Hold::Fist).for_side(side);
            let shape = held.glove();
            let sign = if side == 0 { -1. } else { 1. };
            let (at_rest, radius) = held.radii();
            let hem = V(-0.138, (radius + 0.044) * sign, 0.011 * shape.along());
            let mut bends = |act, t: f32| {
                pose(f, act, t, &mut posed);
                moves::arm_in_view(side, posed[palm], hold(f).unwrap_or(Hold::Fist).for_side(side).wrist(side, away(f, side, posed[palm])), posed[cuff], &mut parts);
                let elbow = parts[sleeves[side].parts[1]].at;
                let root = posed[palm].at - posed[palm].turn.go(V(-0.012, (at_rest + 0.045) * sign, 0.));
                let turn = held.turned(side, posed[palm].turn, root, elbow, hem);
                let elbow = turn.back(elbow - root);
                // The hand lies aslant on what it is closed around, and the wrist goes on from there.
                let slant = if held.fixed_contact() { R::ID } else { Slant::new(hem, elbow, sign).turn };
                let way = (slant.back(elbow) - V(-0.057, hem.1, hem.2)).norm();
                (-way.0).clamp(-1., 1.).acos().to_degrees()
            };
            let rest = bends(Act::Idle, 0.);
            let most = [Act::Attack, Act::Charge, Act::Carry].into_iter().flat_map(|act| (0..=24).map(move |i| (act, i))).map(|(act, i)| bends(act, i as f32 / 24.)).fold(0., f32::max);
            println!("{f:?} side {side} {held:?}: {rest:.0} at rest, {most:.0} at most");
            // On a string or a trigger the fingers stay as they were posed, and the wrist takes all of it.
            let (still, moving) = if held.fixed_contact() { (76., 76.) } else { (35., 50.) };
            if rest > still || most > moving { wrong.push(format!("{f:?} side {side}: {rest:.0} at rest, {most:.0} at most")); }
        } }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_sleeve_only_gets_narrower_down_to_a_wrist_that_is_thinner_than_the_palm() {
        let (mut posed, mut parts, mut scratch, mut mesh) = (vec![], vec![], vec![], vec![]);
        for who in [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim] {
            let _view = moves::near_view(who);
            let body = Body::whole(Figure::OwnLimbs);
            for f in ARMS {
                let hold = hold(f).unwrap_or(Hold::Fist);
                pose(f, Act::Idle, 0., &mut posed);
                for (side, anchor) in hands::limb_anchors(f).into_iter().enumerate() {
                    let Some((palm, cuff)) = anchor else { continue; };
                    moves::arm_in_view(side, posed[palm], hold.for_side(side).wrist(side, away(f, side, posed[palm])), posed[cuff], &mut parts);
                    mesh.clear();
                    assert!(Sleeve::of(&body, side).unwrap().tube(&mut mesh, &mut scratch, hold.for_side(side), side, posed[palm], posed[cuff], &parts));
                    // Each quad of a band begins on the lower ring: across it, and a quarter further round.
                    let wide = |row: usize, j: usize| {
                        let at = |j: usize| vector(scratch[row * SIDES * 6 + j * 6].at);
                        (at(j) - at(j + SIDES / 2)).len() * 0.5
                    };
                    for quarter in [0, SIDES / 4] {
                        let rows: Vec<f32> = (0..ROWS - 1).map(|row| wide(row, quarter)).collect();
                        assert!(rows.windows(2).all(|w| w[1] <= w[0] + 1e-4), "{who:?} {f:?} side {side} swells on its way to the wrist: {rows:.3?}");
                    }
                    let palm = hold.for_side(side).hand(side, false).iter().map(|v| v.at).filter(|at| (-0.04..0.03).contains(&at[0]))
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), at| (a.min(at[2]), b.max(at[2])));
                    let share = 2. * wide(ROWS - 2, 0).max(wide(ROWS - 2, SIDES / 4)) / (palm.1 - palm.0);
                    assert!((0.5..0.85).contains(&share), "{who:?} {f:?} side {side} has a wrist {share:.2} as wide as its palm");
                }
            }
        }
    }

    #[test]
    fn the_glove_and_sleeve_meet_along_the_same_wrist() {
        let _view = moves::near_view(Figure::Vagrant);
        let body = Body::whole(Figure::OwnLimbs);
        let (mut posed, mut parts, mut scratch, mut mesh, mut flesh) = (vec![], vec![], vec![], vec![], Flesh::default());
        for (f, hold) in [Figure::ArmMaul, Figure::ArmGreatsword, Figure::ArmAxe, Figure::ArmKnife,
            Figure::ArmSword, Figure::ArmSpear, Figure::ArmBill, Figure::ArmPick, Figure::ArmStaff, Figure::ArmFlail,
            Figure::ArmShield, Figure::ArmLantern, Figure::ArmBow, Figure::ArmCrossbow].map(|f| (f, hold(f).unwrap()))
            .into_iter().chain([(Figure::ArmSword, Hold::Torch)])
        {
            for (act, phase) in [(Act::Idle, 0.), (Act::Charge, 3. / 7.), (Act::Open, 4. / 7.), (Act::Carry, 0.5), (Act::Cast, 0.6)] {
                pose(f, act, phase, &mut posed);
                for (side, anchor) in hands::limb_anchors(f).into_iter().enumerate() {
                    let Some((palm, cuff)) = anchor else { continue; };
                    let sleeve = Sleeve::of(&body, side).unwrap();
                    let hold = hold.for_side(side);
                    let shape = hold.glove();
                    let (posed_radius, radius) = hold.radii();
                    let palm = posed[palm];
                    moves::arm_in_view(side, palm, hold.wrist(side, away(f, side, palm)), posed[cuff], &mut parts);
                    let elbow = parts[sleeve.parts[1]].at;
                    let sign = if side == 0 { -1. } else { 1. };
                    let root = palm.at - palm.turn.go(V(-0.012, (posed_radius + 0.045) * sign, 0.));
                    let hem = V(-0.138, (radius + 0.044) * sign, 0.011 * shape.along());
                    let rolled = if hold.fixed_contact() { palm.turn } else { toward_elbow(palm.turn, root, elbow, hem) };
                    let elbow = rolled.back(elbow - root);
                    let slant = Slant::new(hem, if hold.fixed_contact() { V(-1., hem.1, hem.2) } else { elbow }, sign);
                    let wrist = Wrist::new(hem, slant.turn.back(elbow));
                    let axis = rolled.go(slant.turn.go(wrist.turn.0)).norm();
                    let near = V(0.040, radius, 0.02);
                    assert!(near.0 > wrist.heel.0 && slant.share(V(near.0, -near.1 * sign, near.2)) == 0., "{f:?} {act:?} side {side} bends the fingers");

                    flesh.clear();
                    mesh.clear();
                    assert!(sleeve.draw(&mut flesh, &mut scratch, hold, side, palm, posed[cuff], &parts,
                        &|v| v, V::default(), V::default(), None, (0., 1., (0., 0.))));
                    assert!(flesh.faces().iter().all(|v| vector(v.at).len().is_finite()));
                    // The drawn arm grows out of the glove, and `arm` asks that of it. A companion has the sleeve.
                    assert!(sleeve.tube(&mut mesh, &mut scratch, hold, side, palm, posed[cuff], &parts));
                    let cap = scratch[scratch.len() - 3 * SIDES];
                    assert!(vector(cap.normal).dot(axis) > 0.999, "{f:?} {act:?} side {side} has a kink at the cuff");
                    let hem = root + rolled.go(slant.turn.go(wrist.bend(hem).0));
                    assert!((vector(cap.at) - hem).len() < 0.001, "{f:?} {act:?} side {side} misses the cuff");
                }
            }
        }
    }

    #[test]
    fn both_grips_wrap_the_handle_and_keep_the_class_sleeves() {
        let mut posed = vec![];
        let mut parts = vec![];
        let mut scratch = vec![];
        for (f, hold, sockets, radius) in [(Figure::ArmGreatsword, Hold::Greatsword, [-0.245, 0.], 0.037),
            (Figure::ArmMaul, Hold::Maul, [-0.36, 0.10], 0.048)] {
            for who in [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim] {
                let _view = moves::near_view(who);
                let body = Body::whole(Figure::OwnLimbs);
                for (act, phase) in [(Act::Idle, 0.), (Act::Charge, 3. / 7.), (Act::Open, 3. / 7.), (Act::Carry, 0.5), (Act::Dive, 0.53)] {
                    pose(f, act, phase, &mut posed);
                    let (grip, axes) = hands::grip(f, act, phase);
                    for (side, anchor) in hands::limb_anchors(f).into_iter().enumerate() {
                        let (palm, cuff) = anchor.unwrap();
                        moves::arm_in_view(side, posed[palm], hold.for_side(side).wrist(side, away(f, side, posed[palm])), posed[cuff], &mut parts);
                        let width = if f == Figure::ArmMaul { 1.28 } else { 1.34 };
                        let mut mesh = Flesh::default();
                        assert!(Sleeve::of(&body, side).unwrap().draw(&mut mesh, &mut scratch, hold,
                            side, posed[palm], posed[cuff], &parts, &|v| v, V::default(), V::default(), None, (0., width, (0., 0.))));
                        let mesh = mesh.faces();
                        let grip = grip + axes.2 * sockets[side];
                        let palm = posed[palm];
                        let sign = if side == 0 { -1. } else { 1. };
                        let root = palm.at - palm.turn.go(V(-0.012, (hold.radii().0 + 0.045) * sign, 0.));
                        assert!((root - grip).len() < 0.001, "{f:?} {act:?} side {side} misses its grip section");
                        let hand = &mesh[..hold.hand(side, false).len()];
                        let mut touch = [0; 2];
                        for v in hand {
                            let at = vector(v.at) - grip;
                            let V(x, y, z) = axes.back(at);
                            if (x.hypot(y) - radius * width).abs() < 0.009 && z.abs() < 0.12 {
                                // The palm and the curled fingers hug opposite sides of the actual haft.
                                touch[usize::from(palm.turn.back(at).1 >= 0.)] += 1;
                            }
                        }
                        assert!(touch.iter().all(|n| *n >= 12), "{f:?} {who:?} {act:?} side {side} has {touch:?} contacts");
                        assert!(mesh.iter().all(|v| vector(v.at).len().is_finite() && vector(v.normal).len() > 0.9));
                    }
                }
            }
        }
    }

    #[test]
    fn a_hand_on_a_gun_closes_on_that_gun() {
        for f in Figure::ALL.iter().copied().filter(|&f| matches!(hold(f), Some(Hold::Trigger(_)))) { for side in 0..2 {
            // A pistol has no place for the other hand.
            if side == 0 && !gem_matter::hands::two_handed(f) { continue; }
            let hold = Hold::Trigger(f).for_side(side);
            let held = hold.seat(side).unwrap().held;
            let sign = if side == 0 { -1. } else { 1. };
            let hand: Vec<V> = hold.hand(side, false).iter().map(|v| V(v.at[0], v.at[1] * sign, v.at[2])).collect();
            let digits: Vec<_> = super::super::glove::digits(side).collect();
            let mut near = [f32::INFINITY; 6];
            for (&at, &(n, _)) in hand.iter().zip(&digits) {
                let far = held.far(at);
                assert!(far > -0.006, "{f:?} {side}: {} deep in the wood at {at:?}", -far);
                near[n as usize] = near[n as usize].min(far);
            }
            for n in 1..6 { assert!(near[n] < 0.005, "{f:?} {side}: finger {n} is {} off", near[n]); }
            // The three that hold it are round it, and the forefinger is at the trigger.
            if let Some([root, end]) = held.pull() {
                let to = |n: u8, p: V| hand.iter().zip(&digits).filter(|(_, d)| d.0 == n).map(|(&at, _)| (at - p).len()).fold(f32::INFINITY, f32::min);
                assert!((0..=10).any(|k| to(1, root.lerp(end, k as f32 / 10.)) < 0.020), "{f:?}: the trigger is out of reach");
            }
        } }
    }

    #[test]
    fn a_hand_under_a_gun_leaves_it_only_to_load() {
        for f in Figure::ALL.iter().copied().filter(|&f| matches!(hold(f), Some(Hold::Trigger(_))) && hands::two_handed(f)) {
            let at = |act, t| { let mut parts = vec![]; pose(f, act, t, &mut parts); loading(f, &parts) };
            let (horn, rod) = at(Act::Idle, 0.);
            assert!(horn + rod < 1e-3, "{f:?} loads at rest: {horn} {rod}");
            assert!(at(Act::Open, 2. / 7.).0 > 0.9 && at(Act::Open, 4. / 7.).1 > 0.5, "{f:?}: {:?}", at(Act::Open, 4. / 7.));
        }
    }
}
