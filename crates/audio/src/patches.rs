//! What everything sounds like. One arm per event, each a handful of layers: a transient to place it, a body to say
//! what it is made of, a tail to say how big it was. Anything with a pitch is in D, the key of the whole score, so a
//! gem taken in the middle of the music belongs to it.

use crate::dsp::{Pass::*, exp2, midi};
use crate::voice::{Body::*, Cloud, Place, Pool, Src::*, T, Tone, rung};
use crate::touch::{self, Touch};
use gem_core::{Ev, Weapon};
use gem_matter::Stuff;

/// How an event behaves in the mix: what it may steal from, how far it carries (the distance at which it halves), and
/// how much of the music it pushes aside. `reach` 0 means it is not in the room at all but in the player's head.
pub struct Manner { pub prio: u8, pub reach: f32, pub duck: f32 }
pub fn manner(ev: Ev) -> Manner {
    use Ev::*;
    let (prio, reach, duck) = match ev {
        Boom => (9, 14., 0.8),
        Kick => (6, 6., 0.08),
        KickWindup => (4, 3., 0.),
        Jump => (5, 5., 0.),
        HuskRise => (8, 10., 0.4),
        Mend => (8, 0., 0.45),
        EtherShot => (8, 0., 0.),
        Arc => (8, 9., 0.3),
        // Your own purse being emptied is never far away.
        Pull => (7, 30., 0.15),
        Shed | Knit | Ignite => (6, 7., 0.),
        Unravel => (4, 7., 0.),
        BladeLit => (6, 0., 0.1),
        Clang | Disarm => (6, 7., 0.),
        Parried => (7, 7., 0.06),
        // What happens to your own things is never far away, and the walk must not drown the walls.
        Plated => (8, 0., 0.4),
        Crack | Whet => (7, 0., 0.2),
        Nick => (4, 5., 0.),
        Bound | EdgeGoes | Worked | LimbSets | LimbChips | LimbGoes => (7, 0., 0.1),
        PowerTurns => (4, 0., 0.),
        Tried => (6, 0., 0.2),
        Clink => (2, 4., 0.),
        ItemReady => (3, 4., 0.),
        Outfit | Rearm | Chip => (5, 6., 0.),
        Crossed => (6, 9., 0.),
        // They go on after the blow that let them out, and must never take its voices.
        Pour | Quench | Freeze => (4, 7., 0.),
        IceBreaks => (5, 7., 0.),
        // It has to be heard over the blow that made it.
        Hollow => (7, 8., 0.35),
        Shift => (6, 6., 0.),
        Seep => (4, 5., 0.),
        Idle | Nearly => (5, 5., 0.),
        Tempered => (8, 0., 0.3),
        Toll => (9, 60., 0.6),
        Hum => (3, 6., 0.2),
        Tilt | Remade | Flinch | Slack => (5, 7., 0.),
        Throb => (3, 5., 0.),
        IceGives | Thawed => (5, 7., 0.),
        Jet => (5, 7., 0.),
        Rumble | Breach => (6, 9., 0.2),
        Gulp => (5, 9., 0.1),
        Flood => (7, 9., 0.35),
        Creak => (5, 6., 0.1),
        Consumed => (3, 5., 0.),
        Reap | Swell => (4, 5., 0.),
        Burst => (5, 7., 0.),
        Wound | Eased => (6, 0., 0.1),
        Blocked | Splits | Snaps => (7, 6., 0.2),
        Crunch => (7, 6., 0.1),
        Skids => (6, 6., 0.),
        Sicken | Soothe | Cough | Wake | Devour => (5, 6., 0.),
        Flash => (7, 14., 0.4),
        Bubble => (3, 13., 0.),
        WardenSpots => (9, 9., 0.6),
        Shoot => (9, 12., 0.6),
        Hurt | Die => (9, 0., 0.7),
        Gem | Win | Lose | BossDead | PuzzleWon | RelicGet => (8, 0., 0.45),
        WardenStep => (7, 5.5, 0.),
        WardenSwing | WardenStagger | WardenRout | WardenLoses | WardenReturns | KeeperSwing | KeeperKneels | KeeperRises | BossStrike | BossBeat => (7, 8., 0.25),
        Grind | Ratchet | Slosh => (5, 7., 0.1),
        GroundGives | Lands => (7, 7., 0.25),
        GroundCracks | TrapBreaks | TrapJams | BarsGive | PanMoves | BowDraws => (6, 6., 0.1),
        Seethe | Shiver | Rustle | Clatter => (5, 7., 0.1),
        CrownLoses | CrownReels => (8, 9., 0.4),
        Cry | Click | Clamp => (4, 6., 0.),
        // It is meant for whoever is at the other end of the floor.
        // The longest way round is over a hundred steps, and at five times this nothing is left.
        Knock | Answers => (7, 34., 0.),
        Speaks => (6, 6., 0.),
        Thunder => (6, 30., 0.2),
        HavenHolds | HavenWavers | HavenGoes => (6, 0., 0.),
        ReaperComes | ReaperStrikes => (8, 9., 0.4),
        SentryAlarm | HarrierCome | HarrierDive | SentrySees | BoneRise => (7, 7., 0.25),
        GrateDrop | GrateBreak | BarHit | Smash | BatsBurst | Rattle | Echo | WallOpen | WallFall | PillarGives | RoofFall | DoorFall | FlagFall | ArenaStart => (6, 7., 0.2),
        AlarmUp | HeatUp | FloorStart | Descend | DeedDone => (6, 0., 0.2),
        Hit | Kill | HarrierDown | BoneDown | BoneSwing | Gather | Looms | Thrown | Satchel | ThiefCome | ThiefTakes | ThiefCaught | ThiefAway | SnareSprung | SpikesUp | Dart | Puff => (6, 6., 0.1),
        Step => (2, 4., 0.),
        Tread => (3, 4.5, 0.),
        Land => (5, 6., 0.),
        Groan | Holds => (5, 6., 0.),
        // Never the voices of a blow, and the fall itself has the music's place already.
        PieceDown | ComesApart => (4, 7., 0.),
        RatSqueak | ToadCroak | ToadPlop | BatsStir | WispCalls | Splash => (4, 5., 0.),
        EnterRoom | Notice | MothSettles | Draft | Off => (1, 4., 0.),
        Drip => (1, 5., 0.),
        IronHums => (5, 9., 0.),
        Sings => (1, 11., 0.),
        _ => (5, 5.5, 0.),
    };
    Manner { prio, reach, duck }
}

/// Seconds within which another of the same belongs to the same run. What lasts is still going on when the next one comes.
pub fn run_of(ev: Ev) -> f32 { if matches!(ev, Ev::Quench | Ev::Pour) { 2. } else { 0.5 } }
/// Which of a list, and how much of it, 0..1, as the one number an event has: what it is of before the point, and how much after.
pub fn much(of: f32, share: f32) -> f32 { of.floor() + share.max(0.).min(0.99) }
fn apart(n: f32) -> (f32, f32) { let n = n.max(0.).min(1000.); (n.floor(), n.fract()) }

/// The moment a patch is played in.
#[derive(Clone, Copy, Debug)]
pub struct Moment { pub n: f32, /// gem_core::map::Biome as a number.
    pub biome: u8, pub alarm: f32, /// Seconds the room rings for.
    pub tail: f32, /// What the music is standing on, as a `voice::ladder`.
    pub chord: [f32; 4], /// How full the player is of ether, 0..1.
    pub ether: f32, /// How many of the same have come just before this, one on the heels of the next.
    pub run: u32 }

pub struct Kit<'a> { pub pool: &'a mut Pool, pub at: Place, pub prio: u8, /// Seconds from now.
    pub late: f32, /// Where two bodies that meet are heard, if this is in the world.
    pub hands: Option<&'a mut crate::contact::Contacts> }
impl Kit<'_> {
    pub(crate) fn t(&mut self, t: Tone) { self.pool.add(Tone { at: t.at + self.late, ..t }, self.at, self.prio); }
    /// All of that, but so many seconds later.
    pub(crate) fn later(&mut self, secs: f32) -> Kit<'_> { Kit { pool: self.pool, at: self.at, prio: self.prio, late: self.late + secs, hands: self.hands.as_deref_mut() } }
    /// A falling sine: the weight in anything heavy.
    fn thump(&mut self, f: f32, to: f32, d: f32, amp: f32) { self.t(Tone { f, to, slide: 0.045, d, amp, send: 0.5, drive: 0.15, ..T }); }
    /// Swept noise.
    fn hiss(&mut self, pass: crate::dsp::Pass, c: f32, cto: f32, q: f32, a: f32, d: f32, amp: f32) {
        self.t(Tone { src: Noise, pass: Some(pass), c, cto, ct: a + d * 0.5, q, a, d, amp, ..T });
    }
    pub(crate) fn hit(&mut self, body: crate::voice::Body, f: f32, bright: f32, d: f32, amp: f32, at: f32) {
        self.t(Tone { src: Strike(body, bright), f, d, amp, at, loose: 0.03, ..T });
    }
    /// Crumbs.
    pub(crate) fn grit(&mut self, rate: f32, c: f32, h: f32, d: f32, amp: f32, at: f32) {
        self.t(Tone { src: Grit(rate), pass: Some(Band), c, q: 1.6, a: 0.004, h, d, amp, at, loose: 0.1, ..T });
    }
    /// A hinge, a rope, a floorboard: a very slow buzz through a narrow gap.
    pub(crate) fn creak(&mut self, f: f32, to: f32, c: f32, h: f32, amp: f32, at: f32) {
        self.t(Tone { src: Pulse(0.12), f, to, slide: h, pass: Some(Band), c, cto: c * to / f, ct: h, q: 5., a: 0.04, h, d: 0.12, amp, at, vib: (7., 1.2), loose: 0.12, ..T });
    }
    /// The retro voice: a hard little square, sampled badly.
    fn chip(&mut self, note: f32, h: f32, d: f32, amp: f32, at: f32) {
        self.t(Tone { src: Pulse(0.25), f: midi(note), h, d, amp, at, crush: 14000., loose: 0.001, ..T });
    }
    /// Something swung through the air: opens and closes.
    fn whoosh(&mut self, lo: f32, hi: f32, len: f32, amp: f32) {
        self.t(Tone { src: Noise, pass: Some(Band), c: lo, cto: hi, ct: len * 0.5, q: 1.6, a: len * 0.55, h: 0., d: len, amp, crush: 22000., loose: 0.07, ..T });
        self.t(Tone { src: Noise, pass: Some(Band), c: hi * 0.8, cto: lo * 0.5, ct: len, q: 2.2, a: len * 0.3, d: len * 1.3, amp: amp * 0.5, at: len * 0.45, loose: 0.07, ..T });
    }
    /// The ether's one voice. `env` is attack, hold and decay; two clouds a little apart, so it is a stuff and not a point.
    fn dust(&mut self, c: Cloud, env: (f32, f32, f32), amp: f32, at: f32, wide: f32) {
        for side in [-1., 1.] { self.t(Tone { src: Dust(c), a: env.0, h: env.1, d: env.2, amp, at, pan: side * wide, send: 1.6, ..T }); }
    }
    pub(crate) fn roll(&mut self) -> f32 { self.pool.dice.unit() }
}

/// D, F, G, A, C, D...: a scale with no wrong notes in it.
const PENTA: [f32; 10] = [62., 65., 67., 69., 72., 74., 77., 79., 81., 84.];
/// The gem's chord at each alarm: opens as a bare bright fifth, and by six there is nowhere in it to stand.
const GEM: [[f32; 4]; 7] = [
    [74., 81., 86., 88.], [74., 81., 86., 89.], [74., 82., 86., 89.], [75., 82., 86., 91.],
    [76., 82., 87., 91.], [77., 83., 87., 92.], [79., 85., 88., 94.],
];

/// Loudness by ear and by meter: brings each patch, built to taste, to its rank among the others.
fn trim(ev: Ev) -> f32 {
    use Ev::*;
    match ev {
        BombTick => 1.8,
        SpikesArm | GrateLift | BoneRise | BatsStir | FlagCrack => 1.6,
        SnareSet | Buy | Chest | Step => 1.35,
        Boom => 0.8,
        HuskRise | Arc => 0.65,
        Unravel | Mend | Knit | Chip => 0.75,
        Clang => 0.55,
        Pour | Freeze => 0.65,
        Quench => 0.85,
        BossDead | WardenSpots | Hurt | Shoot => 0.75,
        BossStrike | BarHit | WardenRout | WardenReturns | WardenStagger | WardenLoses | HarrierCome | SentryAlarm => 0.7,
        ArenaStart | HarrierDive | HarrierDown | KeeperKneels | KeeperRises | Die | GrateDrop | PlateBad | WispCalls => 0.8,
        _ => 1.,
    }
}

pub fn play(ev: Ev, m: Moment, k: &mut Kit) {
    use Ev::*;
    k.at.gain *= trim(ev);
    let cloud = |from, to, thin, thick| Cloud { chord: m.chord, from, to, thin, thick, ring: 0.14, warp: 0. };
    match ev {
        // The ground and whatever comes down on it: `touch`.
        Step | Land => touch::foot(k, Touch::of(m.n)),
        WeaponLay => {}, // The loose body makes the contact sound.
        SupportPass => { k.hiss(Band, 430., 1050., 0.9, 0.031, 0.082, 0.13); k.hit(Wood, 280., 0.19, 0.07, 0.10, 0.13); }
        Jump => { touch::foot(k, Touch::of(m.n)); k.whoosh(260., 890., 0.13, 0.32); }
        Tread => touch::foot(k, Touch::of(m.n)),
        WardenStep => touch::foot(k, Touch::of(m.n)),
        // A jaw and no tongue. The note is Nine's or Four's, and what is shouted lies higher.
        Speaks => { let (f, up) = (midi(m.n), ((m.n - 44.) / 12.).clamp(0., 1.)); k.t(Tone { src: Choir(0.15 + 0.5 * up), f, to: f * 0.94, slide: 0.09, a: 0.012, h: 0.05, d: 0.06, amp: 0.3, loose: 0.006, ..T }); k.hit(Bone, 620. + 260. * up, 0.35, 0.05, 0.08, 0.); }
        Knock | Answers => { let t = Touch::of(m.n); touch::strike(k, t, 0.5 + 0.4 * t.force, 0.); }
        Groan => touch::groan(k, Touch::of(m.n)),
        Holds => touch::settles(k, Touch::of(m.n)),
        PieceDown => touch::lands(k, Touch::of(m.n), m.run),
        ComesApart => crate::shower::apart(k, Touch::of(m.n), m.run),
        Splash => touch::foot(k, Touch::of(m.n)),
        Drip => crate::drop::play(k, m.n),
        Sings => crate::birds::play(k, m.n),

        // --- the player's own hands ---
        Swing => match Weapon::from_index(m.n as usize) {
            Some(Weapon::Flail) => { iron_rain(k, 4, 0.045, 0.14, 0.); k.whoosh(210., 1230., 0.25, 0.85); }
            Some(Weapon::Knife) => { k.whoosh(2400., 5200., 0.055, 0.4); k.hit(Iron, 2850., 0.45, 0.1, 0.04, 0.03); }
            Some(Weapon::Greatsword) => { k.whoosh(330., 1900., 0.28, 0.95); k.hit(Iron, 1060., 0.42, 0.58, 0.13, 0.15); }
            Some(Weapon::Staff | Weapon::Bow) => { k.whoosh(560., 1800., 0.14, 0.65); k.hit(Wood, 355., 0.5, 0.11, 0.2, 0.06); }
            Some(Weapon::Spear | Weapon::Bill) => { k.whoosh(1300., 3600., 0.07, 0.55); k.t(Tone { src: Tri, f: 190., to: 120., d: 0.1, amp: 0.2, ..T }); k.hit(Wood, 520., 0.4, 0.09, 0.12, 0.02); }
            // So much iron comes round slowly and pushes the air before it. It has met nothing yet, so nothing rings.
            Some(Weapon::Maul) => { k.whoosh(150., 560., 0.36, 1.0); k.t(Tone { f: 74., to: 41., slide: 0.16, a: 0.05, d: 0.6, amp: 0.3, at: 0.03, send: 0.5, drive: 0.15, ..T }); }
            Some(Weapon::Pick) => { k.whoosh(420., 1500., 0.15, 0.75); k.thump(120., 70., 0.14, 0.22); k.hit(Iron, 880., 0.15, 0.3, 0.04, 0.09); }
            Some(Weapon::Axe) => { k.whoosh(260., 1000., 0.2, 1.0); k.thump(95., 50., 0.25, 0.4); k.hit(Iron, 610., 0.15, 0.5, 0.06, 0.12); }
            _ => { k.whoosh(800., 2900., 0.1, 0.65); k.hit(Iron, 2350., 0.5, 0.35, 0.07, 0.04); }
        },
        // A gun is four things in a row: the lock, the crack, the weight, and the room answering. The last is the room's
        // own reverberation driven hard, and a dull roar as long as the room rings.
        Shoot => {
            let arm = Weapon::from_index(m.n as usize);
            let big = matches!(arm, Some(Weapon::Blunderbuss | Weapon::Ram));
            if arm == Some(Weapon::Ram) { k.thump(72., 31., 0.45, 0.55); }
            if arm == Some(Weapon::Bailiff) { k.hit(Iron, 1180., 0.7, 0.1, 0.35, 0.14); }
            if arm == Some(Weapon::Surveyor) { k.hit(Iron, 2070., 0.6, 0.42, 0.16, 0.08); }
            if arm == Some(Weapon::Caster) { k.hiss(Band, 3900., 940., 0.7, 0.08, 0.33, 0.4); }
            let tail = m.tail.clamp(0.25, 3.5);
            k.hit(Iron, 2600., 0.8, 0.03, 0.25, 0.);
            if big {
                for pan in [-0.55, 0.55] { k.t(Tone { src: Noise, pass: Some(Low), c: 6500., cto: 260., ct: 0.14, d: 0.42, amp: 0.8, drive: 1.2, crush: 13000., pan, send: 3., ..T }); }
                k.t(Tone { f: 135., to: 31., slide: 0.08, d: 0.7, amp: 0.95, drive: 0.6, at: 0.004, ..T });
                k.t(Tone { src: Noise, pass: Some(High), c: 2200., d: 0.045, amp: 0.6, send: 3., ..T });
                for pan in [-0.8, 0.8] { k.t(Tone { src: Noise, pass: Some(Band), c: 420., cto: 130., ct: tail * 0.6, q: 0.8, a: 0.05, d: 0.5 + tail, amp: 0.38, at: 0.05, pan, send: 1.5, ..T }); }
                k.grit(60., 2400., 0.2, 0.5, 0.35, 0.16);
            } else {
                k.t(Tone { src: Noise, pass: Some(High), c: 2600., d: 0.035, amp: 0.8, send: 4., ..T });
                k.t(Tone { src: Noise, pass: Some(Band), c: 2300., cto: 420., ct: 0.05, q: 0.7, d: 0.15, amp: 0.95, drive: 1., crush: 15000., send: 3., ..T });
                k.t(Tone { f: 230., to: 52., slide: 0.035, d: 0.2, amp: 0.8, drive: 0.4, ..T });
                k.t(Tone { src: Noise, pass: Some(Band), c: 900., cto: 260., ct: tail * 0.5, q: 0.8, a: 0.03, d: 0.25 + tail * 0.8, amp: 0.26, at: 0.03, send: 1.5, ..T });
                k.t(Tone { src: Noise, pass: Some(High), c: 5200., a: 0.03, d: 0.3, amp: 0.05, at: 0.05, ..T });
            }
        }
        Puff => {
            let f = 900. + 700. * k.roll();
            k.hit(Stone, f, 0.9, 0.09, 0.5, 0.); k.hiss(Band, 2900., 900., 0.8, 0.001, 0.08, 0.45); k.grit(180., 2600., 0.05, 0.25, 0.5, 0.02);
            if k.roll() < 0.4 { k.t(Tone { src: Fm(1.01, 0.8, 0.4), f: 2700., to: 1200., slide: 0.22, a: 0.01, h: 0.05, d: 0.3, amp: 0.09, at: 0.015, send: 2., loose: 0.15, ..T }); }
        }
        DryFire => { k.hit(Iron, 2100., 0.7, 0.03, 0.4, 0.); k.hit(Iron, 1250., 0.4, 0.05, 0.3, 0.035); k.hit(Wood, 480., 0.3, 0.04, 0.25, 0.035); }
        Draw => match Weapon::from_index(m.n as usize) {
            Some(Weapon::Bow) => { k.creak(185., 430., 1600., 0.16, 0.28, 0.); k.hit(Wood, 440., 0.4, 0.12, 0.2, 0.17); }
            Some(Weapon::Flail) => iron_rain(k, 5, 0.04, 0.15, 0.),
            Some(Weapon::Spear | Weapon::Staff | Weapon::Bill) => { k.hiss(Band, 700., 1500., 1.2, 0.05, 0.12, 0.35); k.hit(Wood, 410., 0.4, 0.09, 0.35, 0.11); k.hit(Iron, 1900., 0.4, 0.12, 0.07, 0.12); }
            Some(Weapon::Axe | Weapon::Maul | Weapon::Pick | Weapon::Greatsword) => { k.hiss(Band, 350., 800., 1., 0.07, 0.14, 0.4); k.hit(Wood, 220., 0.4, 0.12, 0.45, 0.14); k.hit(Iron, 700., 0.5, 0.45, 0.12, 0.15); }
            Some(Weapon::Pistol | Weapon::Bailiff | Weapon::Caster) => { k.hiss(Band, 900., 1700., 1., 0.03, 0.07, 0.25); k.hit(Iron, 1700., 0.6, 0.035, 0.35, 0.1); k.hit(Iron, 2300., 0.7, 0.05, 0.4, 0.19); }
            Some(Weapon::Blunderbuss | Weapon::Ram | Weapon::Surveyor) => { k.hit(Wood, 190., 0.4, 0.13, 0.5, 0.05); k.hit(Iron, 980., 0.5, 0.05, 0.4, 0.13); k.hit(Iron, 1350., 0.6, 0.08, 0.45, 0.25); k.thump(120., 70., 0.08, 0.25); }
            _ => { k.t(Tone { src: Noise, pass: Some(High), c: 3200., cto: 7500., ct: 0.12, a: 0.09, d: 0.09, amp: 0.16, ..T }); k.hit(Iron, 2050., 0.8, 0.6, 0.1, 0.09); }
        },
        Charges => {
            k.hit(Wood, 330., 0.4, 0.08, 0.4, 0.);
            for i in 0..4 { let f = 1100. + 500. * k.roll(); k.hit(Stone, f, 0.5, 0.04, 0.25, 0.04 + i as f32 * 0.045); }
            k.hiss(Band, 3800., 2600., 0.9, 0.05, 0.2, 0.16); k.hit(Iron, 1174.7, 0.4, 0.3, 0.1, 0.2);
        }
        KickWindup => k.whoosh(370., 960., 0.11, 0.44),
        Kick => {
            if m.n == 0. { return; }
            let t = Touch::of(m.n);
            let f = t.force;
            // Put the short, dry impact in front of the room sound. The struck material supplies the rest.
            k.thump(136. + 25. * f, 54., 0.075 + 0.035 * f, 0.18 + 0.36 * f);
            touch::strike(k, t, 0.39 + 0.56 * f, 0.);
        }
        Hit => crate::knock::blow(k, Touch::of(m.n), m.run),
        Kill => {
            k.thump(180., 44., 0.4, 0.65);
            k.t(Tone { src: Noise, pass: Some(Low), c: 5000., cto: 250., ct: 0.14, d: 0.3, amp: 0.5, drive: 0.5, crush: 9000., ..T });
            k.t(Tone { src: Saw(0.2), f: 330., to: 70., slide: 0.22, pass: Some(Low), c: 1800., cto: 250., ct: 0.3, d: 0.45, amp: 0.25, crush: 10000., ..T });
            k.grit(90., 1800., 0.12, 0.3, 0.5, 0.08);
        }
        Hurt => {
            k.thump(160., 45., 0.32, 0.75);
            for (n, a) in [(50., 0.3), (51., 0.26), (57., 0.18)] { k.t(Tone { src: Saw(0.15), f: midi(n), to: midi(n - 3.), slide: 0.25, pass: Some(Low), c: 2600., cto: 350., ct: 0.2, a: 0.003, h: 0.05, d: 0.5, amp: a, drive: 0.4, crush: 12000., ..T }); }
            k.hiss(Band, 2400., 700., 0.8, 0.001, 0.12, 0.5);
        }
        Die => {
            k.thump(140., 28., 1.1, 0.8);
            k.t(Tone { src: Saw(0.3), f: midi(50.), to: midi(26.), slide: 0.9, pass: Some(Low), c: 1500., cto: 120., ct: 1.1, a: 0.01, h: 0.4, d: 1.5, amp: 0.35, drive: 0.3, ..T });
            k.hiss(Low, 3000., 120., 0.7, 0.002, 1.2, 0.35);
            k.hit(Bell, midi(50.), 0.3, 4.5, 0.4, 0.25);
            k.hit(Bell, midi(51.), 0.2, 4., 0.22, 0.31);
        }
        LampUp => {
            k.hit(Iron, 1900., 0.4, 0.12, 0.13, 0.);
            k.hiss(Low, 300., 1700., 0.9, 0.09, 0.5, 0.5);
            k.t(Tone { src: Fm(2., 0.6, 0.4), f: midi(69.), a: 0.08, d: 0.9, amp: 0.1, at: 0.05, ..T });
            k.t(Tone { src: Fm(2., 0.6, 0.4), f: midi(74.), a: 0.08, d: 1.1, amp: 0.1, at: 0.14, ..T });
        }
        LampDown => {
            k.hiss(Low, 1500., 180., 0.9, 0.01, 0.35, 0.42);
            k.hit(Iron, 1500., 0.3, 0.1, 0.13, 0.1);
            k.t(Tone { src: Fm(2., 0.4, 0.3), f: midi(69.), to: midi(62.), slide: 0.2, a: 0.02, d: 0.6, amp: 0.1, ..T });
        }

        // --- the reason anybody comes down here ---
        Gem => gem(m.alarm, 1., k),
        Vein => {
            for i in 0..3 { k.hit(Stone, 700. + 260. * i as f32, 0.8, 0.12, 0.4, i as f32 * 0.07); }
            k.grit(160., 2600., 0.12, 0.25, 0.6, 0.02);
            gem(m.alarm, 0.7, k);
        }
        Key => for (i, f) in [2100., 2790., 2350., 3300.].into_iter().enumerate() { k.hit(Iron, f, 0.7, 0.55, 0.16, i as f32 * 0.065); },
        Chest => {
            crate::knock::lid(k, Touch::of(m.n));
            // What it is worth, by hand.
            for i in 0..4 { let n = PENTA[5 + i]; k.hit(Crystal, midi(n), 0.4, 0.8, 0.07, 0.4 + i as f32 * 0.05); }
        }
        ItemGet => {
            k.hiss(Band, 1500., 2600., 0.9, 0.02, 0.09, 0.2);
            for (i, n) in [69., 74.].into_iter().enumerate() { k.t(Tone { src: Pluck(0.6), f: midi(n), d: 0.7, amp: 0.28, at: i as f32 * 0.075, loose: 0.002, ..T }); k.chip(n + 12., 0.02, 0.08, 0.05, i as f32 * 0.075); }
        }
        RelicGet => {
            for (i, n) in [50., 57., 62., 69., 76.].into_iter().enumerate() { k.t(Tone { src: Pluck(0.5), f: midi(n), d: 2.4, amp: 0.26, at: i as f32 * 0.07, loose: 0.002, ..T }); }
            k.hit(Bell, midi(62.), 0.4, 3., 0.24, 0.35);
            for n in [62., 69.] { k.t(Tone { src: Choir(0.6), f: midi(n), a: 0.35, h: 0.5, d: 1.6, amp: 0.1, vib: (4.8, 0.12), at: 0.15, loose: 0.003, ..T }); }
        }
        WeaponGet => {
            k.t(Tone { src: Noise, pass: Some(High), c: 3500., cto: 8500., ct: 0.2, a: 0.14, d: 0.18, amp: 0.22, ..T });
            k.hit(Iron, 1180., 0.9, 1.4, 0.2, 0.12); k.hit(Iron, 1766., 0.6, 1.1, 0.1, 0.13);
            k.t(Tone { src: Pluck(0.5), f: midi(50.), d: 1.2, amp: 0.3, at: 0.14, ..T });
        }
        ItemReady => {
            k.hiss(Band, 840., 2200., 0.6, 0.025, 0.12, 0.13);
            match gem_core::Item::from_index(m.n as usize).map(|i| i.info().family) {
                Some(gem_core::data::Family::Potion) => {
                    k.hit(Glass, 2290., 0.45, 0.13, 0.13, 0.11);
                    k.hit(Wood, 308., 0.7, 0.1, 0.16, 0.22);
                }
                Some(gem_core::data::Family::Bomb) => k.hiss(High, 1300., 5800., 1.2, 0.008, 0.11, 0.27),
                Some(gem_core::data::Family::Device) => k.hit(Iron, 1060., 0.25, 0.1, 0.14, 0.1),
                _ => k.hiss(High, 1900., 4300., 1.1, 0.02, 0.13, 0.12),
            }
        }
        Drink => {
            for i in 0..3 { let f = 210. + 40. * i as f32; k.t(Tone { f, to: f * 1.9, slide: 0.05, a: 0.012, d: 0.1, amp: 0.4, at: i as f32 * 0.15, loose: 0.06, ..T }); k.t(Tone { src: Noise, pass: Some(Band), c: 700., q: 2., a: 0.01, d: 0.06, amp: 0.2, at: i as f32 * 0.15, ..T }); }
            k.grit(140., 4200., 0.3, 0.4, 0.3, 0.4);
        }
        Read => {
            for i in 0..3 { k.t(Tone { src: Noise, pass: Some(High), c: 2300., cto: 4800., ct: 0.1, a: 0.03, d: 0.1, amp: 0.13, at: i as f32 * 0.11, loose: 0.15, ..T }); }
            for (i, n) in [81., 80., 74.].into_iter().enumerate() { k.t(Tone { src: Fm(3.5, 1.4, 0.5), f: midi(n), a: 0.02, d: 1.6, amp: 0.09, at: 0.28 + i as f32 * 0.13, loose: 0.003, ..T }); }
        }
        Buy => {
            for i in 0..5 { let f = 2900. + 1300. * k.roll(); k.hit(Glass, f, 0.5, 0.25, 0.12, i as f32 * 0.055); }
            k.hit(Iron, 1174.7, 0.5, 0.9, 0.15, 0.3);
            k.hit(Wood, 260., 0.3, 0.1, 0.25, 0.28);
        }
        Deny => for (i, n) in [51., 50.].into_iter().enumerate() { k.t(Tone { src: Pulse(0.3), f: midi(n), pass: Some(Low), c: 1300., h: 0.06, d: 0.09, amp: 0.24, at: i as f32 * 0.12, crush: 9000., loose: 0.002, ..T }); },
        Heal => {
            for (i, n) in [62., 66., 69., 74., 78.].into_iter().enumerate() { k.t(Tone { src: Pluck(0.35), f: midi(n), d: 1.8, amp: 0.26, at: i as f32 * 0.08, loose: 0.002, ..T }); }
            for n in [54., 57., 62.] { k.t(Tone { src: Saw(0.1), f: midi(n), pass: Some(Low), c: 300., cto: 1100., ct: 0.6, a: 0.3, h: 0.3, d: 1.4, amp: 0.1, loose: 0.002, ..T }); }
        }

        // --- the building ---
        EnterRoom => k.hiss(Band, 260., 420., 0.8, 0.2, 0.6, 0.14),
        // Both are told of halfway, a tenth of a second from the end of its travel.
        DoorOpen => crate::knock::door(k, Touch::of(m.n), false),
        DoorShut => crate::knock::door(k, Touch::of(m.n), true),
        Unlock => {
            for (i, f) in [1500., 1150., 1720.].into_iter().enumerate() { k.hit(Iron, f, 0.5, 0.05, 0.22, i as f32 * 0.09); }
            k.hit(Iron, 330., 0.4, 0.5, 0.4, 0.3); k.t(Tone { f: 120., to: 60., d: 0.16, amp: 0.4, at: 0.3, ..T });
        }
        Bar => { k.hit(Wood, 130., 0.4, 0.2, 0.6, 0.); k.hit(Iron, 420., 0.35, 0.35, 0.3, 0.09); k.hit(Wood, 98., 0.35, 0.28, 0.7, 0.2); k.t(Tone { f: 95., to: 48., d: 0.2, amp: 0.45, at: 0.2, ..T }); }
        Unbar => { k.creak(75., 50., 800., 0.18, 0.35, 0.); k.hit(Wood, 165., 0.3, 0.16, 0.45, 0.2); k.hit(Iron, 510., 0.3, 0.2, 0.2, 0.24); }
        BarHit => {
            k.thump(92., 36., 0.45, 0.95);
            k.hit(Wood, 74., 0.7, 0.35, 0.8, 0.); k.hit(Skin, 66., 0.4, 0.4, 0.5, 0.);
            k.hit(Iron, 300., 0.5, 0.4, 0.2, 0.015);
            k.grit(110., 1500., 0.05, 0.25, 0.5, 0.03);
        }
        GrateDrop => {
            for (i, f) in [214., 287., 361.].into_iter().enumerate() { k.hit(Iron, f, 0.8, 1.1, 0.34, i as f32 * 0.012); }
            k.thump(120., 42., 0.3, 0.7);
            k.hiss(Band, 3200., 1200., 0.8, 0.001, 0.12, 0.5);
            k.grit(45., 2900., 0.2, 0.4, 0.4, 0.07);
        }
        GrateLift => { for i in 0..6 { k.hit(Iron, 820. + 35. * i as f32, 0.45, 0.07, 0.25, i as f32 * 0.085); } k.creak(36., 58., 900., 0.45, 0.22, 0.02); }
        GrateBreak => { for (i, f) in [390., 530., 870., 640.].into_iter().enumerate() { k.hit(Iron, f, 0.7, 0.6, 0.27, i as f32 * 0.07); } k.thump(130., 50., 0.2, 0.6); k.grit(70., 3400., 0.3, 0.5, 0.5, 0.06); }
        SpikesArm => { k.hit(Stone, 380., 0.4, 0.08, 0.35, 0.); for i in 0..4 { k.hit(Iron, 1300. + 90. * i as f32, 0.4, 0.05, 0.14, 0.06 + i as f32 * 0.06); } }
        SpikesUp => {
            for (i, f) in [1650., 2080., 2590.].into_iter().enumerate() { k.hit(Iron, f, 0.8, 0.45, 0.17, i as f32 * 0.014); }
            k.whoosh(1700., 5200., 0.04, 0.4); k.thump(150., 55., 0.14, 0.55);
        }
        Dart => { k.t(Tone { src: Pluck(0.9), f: 185., d: 0.18, amp: 0.4, ..T }); k.whoosh(2400., 4200., 0.05, 0.42); k.hit(Wood, 610., 0.5, 0.05, 0.25, 0.); }
        FlagCrack => { k.hit(Stone, 420., 0.9, 0.16, 0.5, 0.); k.hit(Stone, 560., 0.8, 0.1, 0.3, 0.09); k.grit(120., 1900., 0.12, 0.3, 0.6, 0.03); }
        FlagFall => {
            k.grit(170., 900., 0.25, 0.5, 0.8, 0.); k.hit(Stone, 150., 0.6, 0.35, 0.6, 0.);
            k.t(Tone { src: Noise, pass: Some(Low), c: 500., cto: 110., ct: 0.5, a: 0.03, h: 0.15, d: 0.7, amp: 0.7, ..T });
            k.t(Tone { f: 85., to: 34., d: 0.4, amp: 0.6, at: 0.52, ..T }); k.hit(Iron, 1500., 0.4, 0.3, 0.08, 0.55);
        }
        BombLit => { k.hiss(High, 2600., 5200., 0.8, 0.004, 0.5, 0.26); k.hit(Stone, 1900., 0.8, 0.04, 0.3, 0.); k.grit(200., 5000., 0.2, 0.3, 0.4, 0.02); }
        BombTick => { k.hit(Wood, 1500. - 170. * m.n.clamp(0., 3.), 0.6, 0.05, 0.4, 0.); k.t(Tone { f: 300., to: 180., d: 0.05, amp: 0.2, ..T }); }
        Boom => {
            k.t(Tone { f: 120., to: 27., slide: 0.12, d: 1.5, amp: 1.1, drive: 0.7, send: 0.6, ..T });
            k.t(Tone { src: Noise, pass: Some(Low), c: 7000., cto: 130., ct: 0.35, q: 0.8, d: 1.3, amp: 1.2, drive: 0.7, crush: 12000., ..T });
            k.t(Tone { src: Noise, pass: Some(High), c: 1800., d: 0.05, amp: 0.7, ..T });
            k.t(Tone { src: Noise, pass: Some(Band), c: 190., cto: 60., ct: 1., q: 1.1, a: 0.1, h: 0.3, d: 2.2, amp: 0.9, ..T });
            k.grit(90., 1300., 0.6, 1.1, 0.7, 0.18); k.grit(40., 3200., 0.7, 0.9, 0.4, 0.3);
        }
        // Knocked in. Most of its pieces are heard as each comes down (`PieceDown`); here are only the splinters.
        Smash => {
            let t = Touch::of(m.n);
            touch::strike(k, t, 0.6, 0.);
            crate::shower::apart(k, Touch { force: 0.7, state: touch::State::Whole, ..t }, m.run);
        }
        WallOpen => {
            k.t(Tone { src: Noise, pass: Some(Low), c: 260., cto: 420., ct: 0.7, q: 1.4, a: 0.08, h: 0.7, d: 0.6, amp: 0.9, ..T });
            k.grit(150., 1100., 0.7, 0.7, 0.7, 0.03); k.thump(95., 38., 0.4, 0.6); k.hit(Stone, 170., 0.6, 0.3, 0.5, 0.75);
            for (i, n) in [74., 81., 88.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.35, 2., 0.08, 0.95 + i as f32 * 0.12); }
        }
        // The same without the promise in it: it gives, and then it is all over the floor.
        WallFall => {
            crate::knock::rumble(k, Touch::of(m.n), 0.6);
            crate::shower::apart(k, Touch::of(m.n), m.run);
            touch::tumble(k, Touch { size: 0.7, by: Stuff::Stone, ..Touch::of(m.n) }, 3, 0.45, 0.45);
        }
        // Boards going one after another, and the straps with them.
        // One board, one bar or one stone after another.
        DoorFall => {
            let t = Touch::of(m.n);
            touch::tumble(k, Touch { size: 0.75, ..t }, 3, 0.32, 0.55); crate::shower::apart(k, Touch { size: 0.7, ..t }, m.run);
            k.thump(120., 44., 0.25, 0.8); k.hit(Iron, 640., 0.5, 0.35, 0.2, 0.22);
        }
        // More on it than it can carry; long enough to be out from under by the end.
        PillarGives | Creak => touch::gives(k, Touch::of(m.n)),
        // A gate in its grooves, and then the weight of what was behind it.
        Flood => {
            k.creak(58., 92., 420., 0.9, 0.5, 0.); k.hit(Iron, 210., 0.7, 0.4, 0.4, 0.1);
            k.t(Tone { src: Noise, pass: Some(Low), c: 160., cto: 900., ct: 1.4, q: 1.1, a: 0.5, h: 1.2, d: 1.4, amp: 0.9, at: 0.4, ..T });
            k.thump(80., 30., 0.6, 0.7);
        }
        RoofFall => {
            crate::knock::rumble(k, Touch::of(m.n), 1.1);
            // The blocks of it are heard as each comes down.
            crate::shower::apart(k, Touch { size: 1., ..Touch::of(m.n) }, m.run);
        }
        // The latch, and a breath let go; the air on its way out again; and the dark back in its place.
        HavenHolds => { k.hit(Stone, 160., 0.2, 0.2, 0.2, 0.); for (i, n) in [50., 57., 62.].into_iter().enumerate() { k.t(Tone { src: Tri, f: midi(n), a: 0.3, h: 0.3, d: 1.8, amp: 0.1, at: 0.1 + i as f32 * 0.12, ..T }); } }
        HavenWavers => { k.t(Tone { src: Noise, pass: Some(Band), c: 420., cto: 760., ct: 0.9, q: 7., a: 0.5, h: 0.3, d: 1.1, amp: 0.5, loose: 0.1, ..T }); k.hit(Crystal, midi(63.), 0.3, 1.2, 0.12, 0.1); }
        HavenGoes => k.t(Tone { src: Tri, f: midi(50.), to: midi(45.), slide: 0.8, a: 0.05, h: 0.2, d: 1.2, amp: 0.2, ..T }),
        Draft => k.t(Tone { src: Noise, pass: Some(Band), c: 520., cto: 830., ct: 0.7, q: 9., a: 0.45, h: 0.2, d: 0.9, amp: 0.55, loose: 0.1, ..T }),
        SnareSet => { for i in 0..3 { k.hit(Iron, 1700. + 180. * i as f32, 0.4, 0.05, 0.16, i as f32 * 0.07); } k.t(Tone { src: Pluck(0.8), f: 247., to: 330., slide: 0.2, d: 0.5, amp: 0.3, at: 0.24, ..T }); }
        SnareSprung => {
            k.t(Tone { src: Pluck(1.), f: 330., to: 196., slide: 0.08, d: 0.7, amp: 0.55, ..T }); k.t(Tone { src: Pluck(1.), f: 351., to: 175., slide: 0.1, d: 0.6, amp: 0.4, ..T });
            k.hit(Iron, 880., 0.9, 0.5, 0.35, 0.); k.hiss(High, 2500., 0., 0.7, 0.001, 0.04, 0.5); k.thump(180., 70., 0.12, 0.4);
        }
        WardSet => {
            k.hit(Stone, 210., 0.4, 0.16, 0.4, 0.);
            for (i, n) in [62., 69., 74.].into_iter().enumerate() { k.hit(Bell, midi(n), 0.3, 2.4, 0.15, 0.06 + i as f32 * 0.09); }
            k.t(Tone { src: Choir(0.1), f: midi(62.), a: 0.4, h: 0.3, d: 1.2, amp: 0.12, ..T });
        }
        Rattle => iron_rain(k, 9, 0.05, 0.3, 0.),
        Echo => for i in 0..3 { let amp = 0.3 * 0.55f32.powi(i); iron_rain(k, 4, 0.05, amp, i as f32 * 0.38); },

        // --- the puzzles ---
        Plate => { let n = PENTA[(m.n.max(0.) as usize) % PENTA.len()]; k.hit(Stone, 190., 0.3, 0.12, 0.35, 0.); k.hit(Crystal, midi(n + 12.), 0.5, 1.2, 0.24, 0.02); k.t(Tone { src: Tri, f: midi(n), d: 0.5, amp: 0.16, at: 0.02, loose: 0.001, ..T }); }
        PlateGood => for (i, n) in [81., 86.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.6, 1., 0.2, i as f32 * 0.08); k.chip(n, 0.02, 0.1, 0.05, i as f32 * 0.08); },
        PlateBad => { for n in [50., 51., 56.] { k.t(Tone { src: Pulse(0.4), f: midi(n), to: midi(n - 1.5), slide: 0.3, pass: Some(Low), c: 1200., h: 0.12, d: 0.35, amp: 0.18, crush: 9000., ..T }); } k.hit(Stone, 120., 0.3, 0.3, 0.6, 0.); k.thump(90., 45., 0.25, 0.4); }
        PuzzleWon => {
            // The call, answered in the major.
            for (i, n) in [62., 69., 74., 78., 81., 86.].into_iter().enumerate() { let at = i as f32 * 0.085; k.hit(Crystal, midi(n), 0.6, 1.8, 0.17, at); k.t(Tone { src: Pluck(0.5), f: midi(n - 12.), d: 1.6, amp: 0.22, at, loose: 0.002, ..T }); }
            k.hit(Bell, midi(62.), 0.3, 3., 0.2, 0.5);
        }

        // --- the ether: one voice, tuned to whatever the music is standing on. Falling, it comes apart; climbing, it gathers. ---
        Shed => {
            // A wet slice drawn the way the blade went, then what was cut raining on the floor.
            let (up, across) = if m.n.is_finite() { m.n.sin_cos() } else { (0., 1.) };
            for i in 0..3 {
                let (u, bend) = (i as f32 - 1., exp2(0.5 * up));
                k.t(Tone { src: Noise, pass: Some(Band), c: 1500. / bend, cto: 1500. * bend * bend, ct: 0.06, q: 2.4, a: 0.006, d: 0.075, amp: 0.75, at: 0.022 * i as f32, pan: 0.45 * across * u, ..T });
            }
            k.hit(Stone, 560., 0.8, 0.09, 0.55, 0.); k.hit(Stone, 390., 0.5, 0.12, 0.35, 0.05);
            k.t(Tone { f: 310., to: 720., slide: 0.03, a: 0.004, d: 0.07, amp: 0.3, at: 0.04, loose: 0.15, ..T });
            k.dust(cloud(9., 3., 75., 9.), (0.004, 0.1, 0.75), 0.42, 0.07, 0.4);
            for i in 0..3 { let f = 1500. + 1300. * k.roll(); k.hit(Stone, f, 0.5, 0.035, 0.16, 0.2 + 0.11 * i as f32); }
        }
        // Each one starts where the last left off: a full purse can be heard filling.
        // A long stream must not tire the ear: each handful leans another way, rings longer or shorter, climbs further or
        // less, and the stream as a whole steps back. Every third one plays a note of a little tune that goes on climbing.
        Unravel => {
            let i = m.run as f32;
            let (g, foot) = (0.4 + 0.6 * (m.n.max(0.).min(3.) / 3.).sqrt(), 2. + 8. * m.ether);
            let g = g * (1. / (1. + 0.04 * i).sqrt()).max(0.6);
            let (lean, span) = ((i * 2.4).sin() * 0.35, 3. + (m.run % 3) as f32 * 1.5);
            let flow = Cloud { ring: 0.07 + 0.09 * (0.5 + 0.5 * (i * 0.83).sin()), warp: 0.12 * (m.run % 4) as f32, ..cloud(foot - span + 1., foot + span, 14., 95.) };
            k.at.pan = (k.at.pan + lean).clamp(-1., 1.);
            k.dust(flow, (0.24, 0.02, 0.22), 0.5 * g, 0., 0.4 + 0.2 * (i * 1.7).cos().abs());
            k.t(Tone { src: Noise, pass: Some(High), c: 1800., cto: 6000., ct: 0.24, a: 0.24, d: 0.05, amp: 0.1 * g / (1. + 0.3 * i), ..T });
            // It arrives in the hand, not out in the room.
            k.at.pan *= 0.2;
            if m.run % 3 == 0 {
                const TUNE: [f32; 8] = [4., 6., 5., 7., 9., 8., 6., 10.];
                let r = foot + TUNE[(m.run / 3 % 8) as usize] + 4. * (m.run / 24) as f32;
                k.hit(Crystal, midi(rung(&m.chord, r.min(foot + 14.))), 0.35, 0.4 + 0.3 * (m.run % 2) as f32, 0.2 * g, 0.24);
            }
        }
        // The same thing backwards, a tritone out, and it stops as if a door had shut on it.
        Outfit | Knit | Crossed => {
            let sour = Cloud { chord: m.chord.map(|n| n + 6.), warp: 0.5, ..cloud(9., 0., 14., 85.) };
            k.dust(sour, (0.42, 0.02, 0.06), 0.55, 0., 0.45);
            k.t(Tone { src: Noise, pass: Some(Band), c: 2600., cto: 420., ct: 0.4, q: 2., a: 0.4, d: 0.03, amp: 0.45, ..T });
            k.hit(Stone, 210., 0.4, 0.09, 0.55, 0.43); k.t(Tone { f: 190., to: 92., d: 0.12, amp: 0.45, at: 0.43, ..T });
            k.t(Tone { src: Choir(0.2), f: midi(51.), to: midi(50.), slide: 0.3, a: 0.3, h: 0.1, d: 0.14, amp: 0.2, ..T });
        }
        // Scattered voices slide until they are all saying the same note.
        HuskRise => {
            let home = rung(&m.chord, 0.) - 24.;
            for (i, off) in [-7., -3.4, 4.6, 8.3, 13.7].into_iter().enumerate() {
                let i = i as f32;
                k.t(Tone { src: Choir(0.15 + 0.2 * i), f: midi(home + 12. + off), to: midi(home + 12.), slide: 0.75, a: 0.12 + 0.06 * i, h: 0.85, d: 0.7, amp: 0.3, pan: 0.3 * i - 0.6, vib: (4.1 + 0.7 * i, 0.35), loose: 0.004, ..T });
            }
            k.dust(cloud(-6., 5., 20., 110.), (0.7, 0.2, 0.3), 0.5, 0., 0.7);
            k.t(Tone { src: Saw(0.1), f: midi(home), pass: Some(Low), c: 120., cto: 900., ct: 0.9, a: 0.7, h: 0.3, d: 0.8, amp: 0.4, drive: 0.4, ..T });
            for i in 0..4 { let f = 700. - 90. * i as f32; k.hit(Bone, f, 0.6, 0.08, 0.3, 0.15 + 0.2 * i as f32); }
            k.t(Tone { f: 105., to: 38., d: 0.5, amp: 0.8, drive: 0.3, at: 0.95, ..T });
        }
        // One pixel of thousands: the sum of them is an `Unravel`.
        Grain => {}
        Ignite => {
            k.t(Tone { src: Noise, pass: Some(Low), c: 260., cto: 1900., ct: 0.12, q: 0.9, a: 0.07, d: 0.5, amp: 0.75, ..T });
            k.t(Tone { f: 70., to: 125., slide: 0.08, a: 0.04, d: 0.2, amp: 0.4, ..T });
            k.grit(170., 3300., 0.25, 0.5, 0.6, 0.05);
            k.dust(cloud(5., 10., 40., 8.), (0.03, 0.05, 0.4), 0.2, 0.05, 0.4);
        }
        Consumed => {
            let thing = m.n >= 0.;
            k.t(Tone { src: Noise, pass: Some(High), c: 5200., cto: 1700., ct: 0.4, a: 0.01, d: 0.55, amp: 0.22, ..T });
            k.grit(90., 2700., 0.15, 0.45, 0.45, 0.);
            k.dust(cloud(8., -2., 45., 4.), (0.02, 0.08, 0.6), 0.28, 0.03, 0.35);
            if thing { k.hit(Wood, 170., 0.5, 0.18, 0.5, 0.02); k.hit(Wood, 240., 0.4, 0.12, 0.35, 0.14); k.t(Tone { src: Noise, pass: Some(Low), c: 1100., cto: 200., ct: 0.2, a: 0.03, d: 0.45, amp: 0.45, ..T }); }
        }
        // It leaves from in front of your eyes and goes to him, thinning as it goes.
        Pull => {
            let to = k.at;
            for i in 0..4 {
                let u = i as f32 / 3.;
                k.at = Place { gain: trim(ev) * (0.75 - 0.35 * u), pan: to.pan * u, cut: 20000. + (to.cut - 20000.) * u, wet: 0.2 + (to.wet - 0.2) * u, late: to.late * u };
                let foot = 3. + 8. * m.ether - 2.5 * u;
                k.t(Tone { src: Dust(Cloud { warp: 0.3 * u, ..cloud(foot, foot - 2.5, 70., 25.) }), a: 0.03, h: 0.05, d: 0.2, amp: 0.55, at: 0.1 * i as f32, ..T });
                k.t(Tone { src: Noise, pass: Some(Band), c: 1500. - 300. * i as f32, cto: 700., ct: 0.1, q: 3., a: 0.07, d: 0.08, amp: 0.3, at: 0.1 * i as f32, ..T });
            }
            k.t(Tone { src: Saw(0.2), f: midi(38.), to: midi(39.), slide: 0.3, pass: Some(Low), c: 500., a: 0.15, h: 0.1, d: 0.2, amp: 0.3, at: 0.1, ..T });
        }
        // Every grain finds its place in the chord that `Heal` is made of, and the heart starts again.
        Mend => {
            let whole = |from, to, thin, thick| Cloud { chord: [62., 66., 69., 74.], ring: 0.3, ..cloud(from, to, thin, thick) };
            k.dust(Cloud { warp: 0.9, ..whole(-2., 6., 30., 100.) }, (0.4, 0.05, 0.25), 0.36, 0., 0.8);
            k.dust(whole(6., 6., 60., 12.), (0.2, 0.3, 1.3), 0.34, 0.42, 0.6);
            for (i, n) in [50., 57., 62., 66., 69., 74.].into_iter().enumerate() { k.t(Tone { src: Pluck(0.4), f: midi(n), d: 2.2, amp: 0.24, at: 0.55 + 0.012 * i as f32, loose: 0.002, ..T }); }
            for n in [50., 57., 66.] { k.t(Tone { src: Choir(0.5), f: midi(n), a: 0.4, h: 0.5, d: 1.3, amp: 0.09, at: 0.3, loose: 0.002, ..T }); }
            for at in [0.55, 0.76, 1.4, 1.61] { k.t(Tone { f: 66., to: 41., slide: 0.05, a: 0.006, d: 0.18, amp: if at < 1. { 0.7 } else { 0.4 }, at, drive: 0.3, ..T }); }
        }
        // The gun brings the weight; this is only what it was loaded with.
        EtherShot => {
            for (i, r) in [8., 11., 5.].into_iter().enumerate() { k.hit(Glass, midi(rung(&m.chord, r)), 0.9, 0.5, 0.3, 0.012 * i as f32); }
            k.t(Tone { src: Fm(2.32, 3., 0.12), f: midi(rung(&m.chord, 10.)), to: midi(rung(&m.chord, 2.)), slide: 0.12, d: 0.35, amp: 0.3, crush: 15000., ..T });
            k.dust(cloud(12., 4., 120., 12.), (0.002, 0.08, 0.9), 0.5, 0.02, 0.75);
        }
        // What the gun was loaded with finds water: one hard crack, then it runs about in the pool and spits, longer and
        // wider the more of it there is.
        Arc => {
            let big = (m.n.max(5.).min(300.) / 5.).ln() / 4.1;
            let tail = 0.35 + 1.1 * big;
            k.t(Tone { src: Noise, pass: Some(High), c: 3000., d: 0.03, amp: 0.7, send: 2.5, ..T });
            k.t(Tone { src: Fm(2.32, 5., 0.06), f: midi(rung(&m.chord, 13.)), to: midi(rung(&m.chord, 1.)), slide: 0.05, d: 0.16 + 0.12 * big, amp: 0.45, drive: 0.4, crush: 15000., ..T });
            k.t(Tone { f: 150., to: 48., slide: 0.03, d: 0.12 + 0.3 * big, amp: 0.3 + 0.35 * big, drive: 0.4, ..T });
            // The mains in it: a buzz that sags as it is spent, and spits out to both sides.
            k.t(Tone { src: Saw(0.3), f: midi(rung(&m.chord, 0.) - 12.), to: midi(rung(&m.chord, 0.) - 13.), slide: tail, pass: Some(Band), c: 2800., cto: 900., ct: tail, q: 1.4, a: 0.01, h: 0.25 * tail, d: tail, amp: 0.22 + 0.12 * big, drive: 0.5, vib: (23., 0.6), crush: 12000., at: 0.02, ..T });
            for pan in [-0.6, 0.6] { k.t(Tone { src: Grit(130. + 260. * big), pass: Some(High), c: 3600., a: 0.01, h: 0.4 * tail, d: tail, amp: 0.4, at: 0.03, pan: pan * (0.4 + 0.6 * big), loose: 0.1, ..T }); }
            for i in 0..2 + (3. * big) as i32 { let r = 6. + 7. * k.roll(); k.hit(Glass, midi(rung(&m.chord, r)), 0.9, 0.2, 0.16, 0.06 + i as f32 * tail * 0.2); }
            k.dust(cloud(12., 2., 60. + 60. * big, 6.), (0.004, 0.2 * tail, tail), 0.3 + 0.12 * big, 0.03, 0.4 + 0.5 * big);
        }
        // Two voices in it: the plate, short and flat, and the blade, which goes on ringing. What gets through is a tick on
        // the rim; what is stopped dead has the whole arm behind it. Never the same place on the plate twice running.
        Parried => {
            k.hit(Iron, 1060., 0.85, 0.07, 0.48, 0.);
            k.hit(Iron, 2330., 0.72, 0.16, 0.34, 0.005);
            k.hiss(High, 4450., 0., 0.75, 0.001, 0.038, 0.28);
        }
        Clang if m.n > 1. => touch::strike(k, Touch::of(m.n), 0.75, 0.),
        Clang => {
            let x = m.n.max(0.).min(1.);
            let g = (0.5 + 0.5 * x) / (1. + 0.2 * m.run.min(12) as f32).sqrt();
            if let Some(t) = k.told() && k.strikes(t, 1.4 * g, 0., false) { return; }
            let f = [1., 1.19, 0.89, 1.33, 1.06][(m.run % 5) as usize] * (0.94 + 0.12 * k.roll());
            k.hit(Iron, 455. * f, 0.8, 0.14 + 0.14 * x, 0.6 * g, 0.);
            k.hit(Iron, 1490. * f, 0.7, 0.3 + 0.55 * x, 0.24 * g, 0.002); k.hit(Iron, 2630. * f, 0.5, 0.25 + 0.3 * x, 0.12 * g, 0.006);
            k.hiss(High, 3800., 0., 0.7, 0.001, 0.03, 0.5 * g);
            if x > 0.35 { k.thump(200., 78., 0.12, 0.7 * g * x); }
            if x > 0.6 && m.run < 4 { k.grit(100., 4200., 0.05, 0.22, 0.4 * g, 0.03); }
        }
        // The knock that does it, and then a blade turning over in the air. Where it lands is a `Clang`.
        Disarm => {
            k.hit(Iron, 620., 0.9, 0.22, 0.5, 0.); k.hit(Bone, 830., 0.6, 0.07, 0.35, 0.01); k.hiss(High, 3200., 0., 0.7, 0.001, 0.04, 0.55);
            k.t(Tone { src: Strike(Iron, 0.6), f: 1318., to: 0., d: 1.2, amp: 0.26, at: 0.012, send: 1.8, loose: 0.03, ..T });
            for i in 0..5 { let u = i as f32; k.t(Tone { src: Noise, pass: Some(Band), c: 1500. + 260. * u, cto: 900. + 200. * u, ct: 0.05, q: 2.6, a: 0.03, d: 0.05, amp: 0.5 - 0.07 * u, at: 0.07 + 0.082 * u, pan: if i % 2 == 0 { -0.3 } else { 0.3 }, loose: 0.03, ..T }); }
        }
        // Dragged off the stone, and gripped.
        Rearm => {
            k.t(Tone { src: Noise, pass: Some(Band), c: 2100., cto: 4300., ct: 0.16, q: 2.2, a: 0.08, d: 0.1, amp: 0.55, crush: 18000., ..T });
            k.hit(Iron, 1760., 0.5, 0.12, 0.16, 0.); k.grit(120., 3000., 0.1, 0.08, 0.35, 0.);
            for i in 0..3 { k.hit(Bone, 700. + 90. * i as f32, 0.5, 0.06, 0.4, 0.17 + 0.028 * i as f32); }
            k.hit(Iron, 1175., 0.6, 0.7, 0.2, 0.2);
        }
        Chip => {
            let t = Touch::of(m.n);
            let g = (0.6 + 0.4 * t.force) / (1. + 0.12 * m.run.min(8) as f32).sqrt();
            touch::strike(k, t, 0.88 * g, 0.);
            k.t(Tone { src: Noise, pass: Some(Band), c: 2300., cto: 1000., ct: 0.04, q: 0.8, d: 0.07, amp: 0.6 * g, crush: 13000., ..T });
            // The splinters come down after it.
            touch::tumble(k, Touch { size: 0.12, ..t }, 2 + (2.9 * t.force) as usize, 0.17, 0.26 * g);
        }
        // Each thing that runs has a gait: water is quick and full of holes, oil comes in gulps, slag crawls and spits.
        Pour => {
            let (s, much) = apart(m.n);
            let g = (0.5 + 0.5 * much) / (1. + 0.25 * m.run.min(12) as f32);
            let long = 0.5 + 0.5 * much;
            match gem_matter::Stuff::ALL.get(s as usize) {
                Some(Stuff::Oil | Stuff::Tallow) => {
                    for i in 0..4 + (3. * much) as i32 {
                        let (f, u) = (105. + 45. * k.roll(), i as f32);
                        let (at, a) = (0.02 + (0.19 - 0.05 * much) * u, g * 0.88f32.powf(u));
                        k.t(Tone { f, to: f * 2.1, slide: 0.07, a: 0.02, d: 0.15, amp: 0.48 * a, at, loose: 0.08, ..T });
                        k.t(Tone { src: Noise, pass: Some(Band), c: 330., cto: 620., ct: 0.06, q: 3.2, a: 0.02, d: 0.09, amp: 0.5 * a, at: at + 0.01, loose: 0.08, ..T });
                    }
                    k.t(Tone { src: Noise, pass: Some(Low), c: 620., cto: 300., ct: long, q: 1.1, a: 0.08, h: 0.5 * long, d: 0.6, amp: 0.4 * g, ..T });
                }
                Some(Stuff::Slag | Stuff::Ember) => {
                    k.t(Tone { src: Noise, pass: Some(High), c: 3000., cto: 5600., ct: long, a: 0.03, h: 0.3 * long, d: 0.8 * long, amp: 0.3 * g, ..T });
                    k.t(Tone { src: Noise, pass: Some(Low), c: 210., cto: 420., ct: 0.3, q: 1.6, a: 0.06, h: 0.5 * long, d: 0.6, amp: 0.55 * g, ..T });
                    k.grit(220., 4300., 0.5 * long, 0.5, 0.8 * g, 0.03);
                    for i in 0..3 { let f = 380. + 420. * k.roll(); k.hit(Stone, f, 0.8, 0.06, 0.3 * g, 0.12 + 0.17 * i as f32); }
                }
                // Water, and whatever else is thin. What has run in somebody is thicker, and lower.
                s => {
                    let low = if matches!(s, Some(Stuff::Blood | Stuff::Bile)) { 0.68 } else { 1. };
                    k.t(Tone { src: Noise, pass: Some(Band), c: 1700. * low, cto: 520. * low, ct: 0.3 * long, q: 0.8, a: 0.008, h: 0.1 * much, d: 0.35 + 0.5 * much, amp: 0.75 * g, ..T });
                    k.t(Tone { src: Noise, pass: Some(High), c: 3600. * low, a: 0.01, d: 0.12 + 0.2 * much, amp: 0.16 * g, ..T });
                    if much > 0.4 { k.thump(190., 70., 0.14, 0.6 * g); }
                    for i in 0..5 + (4. * much) as i32 { let (f, pan) = ((430. + 900. * k.roll()) * low, k.roll() * 0.7 - 0.35); k.t(Tone { f, to: f * 1.9, slide: 0.03, a: 0.003, d: 0.08, amp: 0.26 * g * 0.92f32.powi(i), at: 0.06 + 0.075 * i as f32, pan, loose: 0.25, ..T }); }
                }
            }
        }
        // One great breath of steam; whatever goes on hissing after that is only breathing out.
        Quench => {
            let i = m.run as f32;
            let c = 4300. * (0.8 + 0.4 * k.roll());
            if m.run == 0 {
                k.t(Tone { src: Noise, pass: Some(Band), c: c * 1.3, cto: c * 0.4, ct: 0.5, q: 0.6, a: 0.012, h: 0.06, d: 0.95, amp: 0.62, ..T });
                k.t(Tone { src: Noise, pass: Some(Low), c: 700., cto: 170., ct: 0.12, q: 1., a: 0.01, d: 0.26, amp: 0.6, ..T });
                k.grit(190., 3300., 0.1, 0.35, 0.5, 0.02);
                for i in 0..3 { let f = 700. + 800. * k.roll(); k.hit(Stone, f, 0.7, 0.045, 0.2, 0.07 + 0.1 * i as f32); }
            } else {
                let g = 1. / (1. + 0.45 * i.min(8.));
                k.t(Tone { src: Noise, pass: Some(Band), c, cto: c * 0.55, ct: 0.25, q: 0.9, a: 0.05, d: 0.38, amp: 0.5 * g, pan: 0.4 * (i * 2.4).sin(), ..T });
                if m.run % 3 == 1 { k.grit(110., 2900., 0.05, 0.2, 0.4 * g, 0.02); }
            }
        }
        // It draws tight: small high creaks that run away from you.
        Freeze => {
            for i in 0..4 { let (f, late) = (1500. + 1700. * k.roll(), 0.04 * k.roll()); k.hit(Crystal, f, 0.35, 0.09, 0.2, 0.05 + 0.08 * i as f32 + late); }
            k.t(Tone { src: Noise, pass: Some(High), c: 5200., cto: 7600., ct: 0.4, a: 0.12, d: 0.35, amp: 0.12, ..T });
        }
        // A plate of it gives, and the bits skate off.
        // Leaves and stalks, and no iron in it.
        Reap => { k.hiss(Band, 2600., 900., 0.8, 0.004, 0.16, 0.3); k.grit(90., 3400., 0.1, 0.25, 0.2, 0.01); }
        Swell => { k.t(Tone { f: 90., to: 210., slide: 0.6, a: 0.08, d: 0.6, amp: 0.3, ..T }); k.grit(40., 700., 0.3, 0.5, 0.2, 0.05); }
        // A wet catch in a throat, and a breath let go.
        Sicken => { k.t(Tone { f: 170., to: 70., slide: 0.3, a: 0.02, d: 0.35, amp: 0.35, ..T }); k.grit(26., 520., 0.05, 0.3, 0.3, 0.02); }
        Soothe => { k.hiss(Band, 700., 1500., 0.7, 0.12, 0.5, 0.2); k.hit(Crystal, 880., 0.3, 0.1, 0.12, 0.08); }
        Cough => { for i in 0..2 { k.t(Tone { src: Noise, pass: Some(Band), c: 900., cto: 420., ct: 0.08, q: 0.8, a: 0.004, d: 0.1, amp: 0.4, at: 0.17 * i as f32, ..T }); } }
        Flash => { let g = 0.5 + 0.5 * (m.n / 30.).clamp(0., 1.); k.thump(90., 32., 0.25, 0.9 * g); k.hiss(Band, 500., 1900., 0.7, 0.03, 0.6, 0.7 * g); }
        Wake => { k.hit(Iron, 540., 0.6, 0.12, 0.35, 0.); k.t(Tone { f: 210., to: 330., slide: 0.25, a: 0.03, d: 0.3, amp: 0.2, ..T }); }
        Devour => { k.t(Tone { f: 95., to: 38., slide: 0.4, a: 0.06, d: 0.4, amp: 0.45, ..T }); k.hiss(Low, 420., 120., 0.7, 0.1, 0.35, 0.3); }
        Burst => { k.thump(150., 60., 0.1, 0.4); k.hiss(Band, 1400., 420., 0.8, 0.01, 0.7, 0.5); }
        IceBreaks => {
            let g = 0.6 + 0.4 * (m.n / 40.).clamp(0., 1.);
            k.t(Tone { src: Noise, pass: Some(High), c: 3200., cto: 1500., ct: 0.05, d: 0.09, amp: 0.6 * g, ..T });
            k.hit(Stone, 620., 0.7, 0.07, 0.6 * g, 0.); k.thump(170., 80., 0.09, 0.35 * g);
            for i in 0..5 { let f = 1300. + 2200. * k.roll(); k.hit(Crystal, f, 0.4, 0.07, 0.22 * g, 0.05 + 0.06 * i as f32); }
        }
        BladeLit => {
            k.t(Tone { src: Noise, pass: Some(Band), c: 350., cto: 1600., ct: 0.15, q: 0.9, a: 0.1, d: 0.5, amp: 0.7, ..T });
            k.hit(Iron, midi(86.), 0.7, 1., 0.12, 0.05); k.grit(150., 3600., 0.2, 0.4, 0.4, 0.08);
            k.dust(cloud(2., 9., 25., 70.), (0.12, 0.05, 0.5), 0.3, 0.02, 0.4);
            for (i, r) in [0., 2.].into_iter().enumerate() { k.t(Tone { src: Saw(0.08), f: midi(rung(&m.chord, r)), pass: Some(Low), c: 400., cto: 1500., ct: 0.2, a: 0.1, h: 0.1, d: 0.6, amp: 0.13, at: 0.04 * i as f32, loose: 0.002, ..T }); }
        }

        ArenaStart => {
            k.t(Tone { src: Noise, pass: Some(Low), c: 180., cto: 700., ct: 1.4, q: 1.8, a: 0.9, h: 0.5, d: 0.8, amp: 0.9, ..T });
            k.grit(60., 2100., 1.2, 0.6, 0.5, 0.1);
            for n in [38., 45., 51.] { k.t(Tone { src: Saw(0.15), f: midi(n), pass: Some(Low), c: 180., cto: 1500., ct: 1.2, a: 0.7, h: 0.6, d: 0.9, amp: 0.24, drive: 0.4, ..T }); }
        }
        ArenaEnd => { k.t(Tone { src: Noise, pass: Some(Low), c: 600., cto: 120., ct: 0.9, q: 1.4, a: 0.05, h: 0.3, d: 1., amp: 0.7, ..T }); k.hit(Stone, 105., 0.5, 0.4, 0.6, 0.85); k.hit(Bell, midi(62.), 0.4, 2.5, 0.24, 0.9); k.hit(Bell, midi(69.), 0.3, 2.5, 0.16, 1.0); }
        BossBeat => { k.thump(82., 40., 0.5, 0.8); k.hit(Skin, 74., 0.4, 0.5, 0.6, 0.); k.hit(Bell, midi(38.), 0.35, 2.4, 0.25, 0.); }
        BossStrike => {
            k.t(Tone { f: 130., to: 32., slide: 0.09, d: 0.8, amp: 1., drive: 0.5, ..T });
            k.t(Tone { src: Noise, pass: Some(Low), c: 5000., cto: 200., ct: 0.2, d: 0.6, amp: 0.8, drive: 0.5, crush: 11000., ..T });
            k.hit(Iron, 185., 0.8, 1.4, 0.4, 0.); k.hit(Bell, midi(39.), 0.6, 1.8, 0.3, 0.);
        }
        // A plate as big as a door comes off it and rings; stone dragged over stone, and what stops it.
        // It tears, and a moment later what it lost is on the floor.
        CrownLoses => { k.creak(58., 150., 900., 0.4, 1., 0.); k.grit(90., 1300., 0.2, 0.3, 0.6, 0.05); k.hit(Bone, 420., 0.9, 0.12, 0.7, 0.32); k.t(Tone { f: 110., to: 36., slide: 0.05, d: 0.5, amp: 0.8, drive: 0.3, at: 0.5, ..T }); k.hit(Iron, 150., 0.8, 1.8, 0.4, 0.5); }
        CrownReels => { k.grit(60., 900., 0.6, 0.6, 0.6, 0.); growl(k, 38., 52., 0.5, 0.45); if m.n > 0.5 { k.thump(110., 28., 0.9, 1.); k.hit(Stone, 88., 0.9, 0.5, 0.6, 0.02); k.hit(Iron, 170., 0.6, 1.2, 0.35, 0.03); } }
        BossDead => {
            k.t(Tone { f: 110., to: 26., slide: 0.5, d: 2.2, amp: 0.9, drive: 0.4, ..T });
            iron_rain(k, 6, 0.13, 0.2, 0.1);
            k.t(Tone { src: Choir(0.9), f: midi(57.), to: midi(38.), slide: 1.2, a: 0.05, h: 0.8, d: 1.8, amp: 0.3, vib: (5., 0.4), ..T });
            for (i, n) in [50., 57., 62., 66.].into_iter().enumerate() { k.hit(Bell, midi(n), 0.4, 5., 0.2, 1.3 + i as f32 * 0.14); }
        }

        // --- the Warden: iron, weight and breath, always the lowest thing on the floor ---
        WardenSpots => {
            // The one sound that must never be mistaken for anything else.
            for (n, a) in [(38., 0.4), (45., 0.3), (51., 0.28), (56., 0.2)] { k.t(Tone { src: Saw(0.18), f: midi(n - 1.), to: midi(n), slide: 0.08, pass: Some(Low), c: 500., cto: 3000., ct: 0.12, a: 0.012, h: 0.55, d: 0.9, amp: a, drive: 0.6, vib: (6.5, 0.25), ..T }); }
            k.t(Tone { src: Choir(1.), f: midi(63.), to: midi(62.), slide: 0.5, a: 0.02, h: 0.4, d: 1., amp: 0.26, vib: (6., 0.5), ..T });
            k.hit(Iron, 147., 0.9, 1.6, 0.5, 0.); k.thump(120., 34., 0.7, 0.9);
            k.hiss(Band, 900., 3000., 0.8, 0.02, 0.5, 0.3);
        }
        WardenLoses => { growl(k, 45., 33., 0.6, 0.4); k.hiss(Band, 700., 220., 1.2, 0.15, 0.8, 0.5); k.hit(Iron, 900., 0.3, 0.3, 0.1, 0.5); }
        WardenSwing => { k.whoosh(170., 760., 0.22, 1.3); k.thump(80., 40., 0.3, 0.5); iron_rain(k, 4, 0.06, 0.13, 0.05); growl(k, 41., 38., 0.2, 0.25); }
        WardenStagger => { iron_rain(k, 6, 0.055, 0.22, 0.); growl(k, 48., 34., 0.45, 0.45); k.thump(100., 40., 0.35, 0.7); }
        WardenRout => { growl(k, 50., 26., 1.2, 0.5); iron_rain(k, 8, 0.11, 0.2, 0.15); k.thump(100., 30., 0.8, 0.8); k.hit(Bell, midi(57.), 0.3, 3., 0.2, 1.); k.hit(Bell, midi(62.), 0.3, 3.5, 0.22, 1.25); }
        WardenReturns => {
            for n in [38., 39.] { k.t(Tone { src: Saw(0.1), f: midi(n - 2.), to: midi(n), slide: 0.4, pass: Some(Low), c: 160., cto: 700., ct: 0.9, a: 0.6, h: 0.7, d: 1.6, amp: 0.35, drive: 0.3, ..T }); }
            k.hit(Bell, midi(38.), 0.35, 5., 0.4, 0.1); iron_rain(k, 4, 0.14, 0.1, 0.8);
        }

        // --- those that are only rows: see `gem_core::beings` for what n is ---
        Grind => match m.n as i32 {
            4 => { k.thump(72., 38., 0.22, 0.6); k.hit(Stone, 130., 0.4, 0.12, 0.35, 0.); k.grit(60., 900., 0.08, 0.15, 0.3, 0.02); }
            1 => { k.whoosh(90., 420., 0.3, 1.); k.thump(90., 30., 0.5, 1.); k.hit(Stone, 105., 0.5, 0.3, 0.7, 0.04); k.grit(120., 1700., 0.1, 0.5, 0.6, 0.06); }
            2 => { for i in 0..7 { let f = 320. - 28. * i as f32; k.hit(Stone, f, 0.5, 0.18, 0.4, i as f32 * (0.05 + 0.008 * i as f32)); } k.thump(80., 28., 0.7, 0.9); k.grit(90., 1100., 0.5, 0.8, 0.6, 0.05); }
            // It gets up, or puts itself together: one long scrape with stones set down in it.
            _ => { k.grit(46., 700., 0.7, 0.5, 0.8, 0.); k.creak(30., 46., 420., 0.6, 0.25, 0.1); for i in 0..4 { let f = 150. + 40. * k.roll(); k.hit(Stone, f, 0.4, 0.16, 0.4, 0.12 + 0.2 * i as f32); } }
        },
        Ratchet => match m.n as i32 {
            4 => { let f = 1250. + 300. * k.roll(); k.hit(Iron, f, 0.5, 0.05, 0.13, 0.); k.hit(Stone, 210., 0.5, 0.05, 0.22, 0.01); k.hit(Iron, 2300., 0.4, 0.03, 0.08, 0.07); }
            1 => { for i in 0..4 { k.hit(Iron, 1500. + 160. * i as f32, 0.5, 0.04, 0.22, 0.045 * i as f32); } k.whoosh(380., 1500., 0.14, 0.9); }
            2 => { for i in 0..9 { let f = 2100. - 150. * i as f32; k.hit(Iron, f, 0.5, 0.06, 0.26, 0.03 * i as f32 * (1. + 0.16 * i as f32)); } k.creak(120., 40., 1300., 0.6, 0.2, 0.2); iron_rain(k, 5, 0.09, 0.16, 0.5); k.thump(110., 45., 0.3, 0.6); }
            // The train of wheels is stopped by the teeth.
            3 => { k.creak(210., 60., 1900., 0.3, 0.35, 0.); k.hit(Iron, 420., 0.7, 0.3, 0.45, 0.12); k.hit(Iron, 640., 0.6, 0.2, 0.25, 0.16); }
            _ => { for i in 0..7 { k.hit(Iron, 1300. + 90. * i as f32, 0.5, 0.05, 0.22, 0.07 * i as f32); } k.hit(Bell, midi(81.), 0.5, 1.2, 0.18, 0.52); }
        },
        Slosh => {
            let (long, g, low) = match m.n as i32 { 4 => (0.4, 0.35, 0.7), 1 => (0.6, 0.9, 1.1), 2 => (1.4, 0.9, 0.55), 3 => (0.9, 1., 1.25), _ => (1., 0.6, 0.6) };
            k.t(Tone { src: Noise, pass: Some(Band), c: 900. * low, cto: 260. * low, ct: 0.25 * long, q: 1.4, a: 0.02, d: 0.4 * long, amp: 0.7 * g, ..T });
            k.t(Tone { f: 210. * low, to: 90. * low, slide: 0.12, a: 0.01, d: 0.2 * long, amp: 0.45 * g, ..T });
            for i in 0..(5. * long) as i32 + 1 { let f = (260. + 420. * k.roll()) * low; k.t(Tone { f, to: f * 1.8, slide: 0.04, a: 0.004, d: 0.09, amp: 0.24 * g, at: 0.05 + 0.08 * i as f32, loose: 0.002, ..T }); }
        }
        // Stone parting under a weight: the further gone, the lower and the longer.
        GroundCracks => {
            let g = m.n.clamp(0., 1.);
            for i in 0..2 + (3. * g) as i32 { let f = 620. - 300. * g + 120. * k.roll(); k.hit(Stone, f, 0.8, 0.05, 0.45, i as f32 * 0.06); }
            k.creak(70. - 25. * g, 48., 340., 0.25 + 0.5 * g, 0.4, 0.05); k.grit(60., 1500., 0.25 + 0.4 * g, 0.25, 0.5, 0.08);
        }
        // It goes, and what went is a good while on the way down.
        // The boards or the flags of it, and then they get to the bottom.
        GroundGives => { k.thump(120., 34., 0.4, 0.8); crate::shower::apart(k, Touch::of(m.n), m.run); }
        Lands => { k.thump(150., 38., 0.35, 0.9); k.grit(150., 1300., 0.4, 0.6, 0.7, 0.02); for i in 0..4 { let f = 180. + 220. * k.roll(); k.hit(Stone, f, 0.6, 0.12, 0.35, 0.06 + i as f32 * 0.08); } }
        TrapBreaks => { k.hit(Iron, 520., 0.8, 0.25, 0.4, 0.); iron_rain(k, 5, 0.06, 0.2, 0.5); k.creak(190., 70., 1500., 0.2, 0.25, 0.04); }
        // The spring pulls, and something holds it.
        TrapJams => { k.hit(Iron, 760., 0.7, 0.07, 0.35, 0.); k.creak(130., 95., 1100., 0.35, 0.35, 0.03); k.hit(Iron, 300., 0.8, 0.12, 0.35, 0.3); }
        BarsGive => { for i in 0..4 { let f = 480. + 210. * k.roll(); k.hit(Iron, f, 0.7, 0.2, 0.3, i as f32 * 0.07); } k.thump(120., 50., 0.2, 0.5); }
        // The weight goes down a tooth at a time and the wood takes it; the latch catches; the string goes with nothing before it; the wheel by hand.
        BowDraws => match m.n as i32 {
            0 => { for i in 0..9 { k.hit(Iron, 1150. + 40. * i as f32, 0.35, 0.03, 0.18, 0.14 * i as f32); } k.creak(80., 150., 900., 1.2, 0.3, 0.05); }
            1 => { k.hit(Iron, 900., 0.5, 0.04, 0.3, 0.); k.hit(Wood, 420., 0.4, 0.05, 0.25, 0.03); }
            // Something broad goes by, and the pin it turns on.
            6 => { k.whoosh(140., 420., 0.5, 0.25 + 0.6 * (m.n - 6.).clamp(0., 1.)); k.creak(70., 55., 700., 0.5, 0.2, 0.); }
            // A small bell, that swings back and is struck again, softer.
            5 => { for (at, g) in [(0., 0.4), (0.24, 0.26), (0.5, 0.14)] { k.hit(Bell, midi(86.), 0.6, 1.5, g, at); k.hit(Bell, midi(93.), 0.6, 0.8, g * 0.5, at); } }
            2 if m.n >= 2.5 => {
                let draw = ((m.n - 2.5) / 0.4).clamp(0., 1.);
                k.t(Tone { src: Pluck(0.89), f: 130. + 44. * draw, to: 108. + 24. * draw, d: 0.19 + 0.1 * draw, amp: 0.31 + 0.26 * draw, ..T });
                k.hit(Wood, 460., 0.62, 0.06, 0.15 + 0.16 * draw, 0.);
                k.whoosh(440. + 260. * draw, 900., 0.06 + 0.07 * draw, 0.13 + 0.15 * draw);
            }
            2 => { k.t(Tone { src: Pluck(0.9), f: 150., d: 0.3, amp: 0.4, ..T }); k.hit(Wood, 380., 0.6, 0.05, 0.3, 0.); }
            _ => { for i in 0..5 { k.hit(Iron, 1000. + 90. * i as f32, 0.45, 0.04, 0.24, 0.09 * i as f32); } k.creak(120., 90., 1000., 0.4, 0.25, 0.); }
        },
        PanMoves => { k.creak(if m.n > 0.5 { 90. } else { 60. }, if m.n > 0.5 { 60. } else { 90. }, 500., 0.3, 0.35, 0.); k.hit(Stone, 240., 0.8, 0.08, 0.45, 0.28); }
        Cry => { let p = match m.n as i32 { 0 => 1.25, 1 => 1., 2 => 0.8, 3 => 0.9, _ => 1.1 }; squeak(k, 1900. * p, 0.14, 0.); squeak(k, 2300. * p, 0.1, 0.12); }
        Click => { let (n, f) = match m.n as i32 { 0 => (3, 1700.), 1 => (6, 2300.), _ => (2, 700.) }; for i in 0..n { k.hit(Bone, f + 60. * i as f32, 0.4, 0.03, 0.3, 0.055 * i as f32); } }
        Clamp => { k.hit(Stone, if m.n > 0.5 { 380. } else { 560. }, 0.6, 0.07, 0.4, 0.); k.grit(70., 1100., 0.2, 0.18, 0.3, 0.); }
        // --- those that change: each a line of its own ---
        Seethe => match m.n as i32 {
            // A foot that sticks, and spits.
            4 => { k.thump(64., 36., 0.2, 0.4); k.hiss(Band, 1500., 500., 1.2, 0.02, 0.22, 0.18); }
            1 => { k.whoosh(120., 520., 0.28, 0.8); k.hiss(Band, 1900., 420., 0.9, 0.05, 0.6, 0.5); k.thump(92., 34., 0.35, 0.8); }
            2 => { k.hiss(Band, 1400., 180., 0.8, 0.05, 1.4, 0.6); k.thump(80., 28., 0.7, 0.8); for i in 0..6 { let f = 190. + 160. * k.roll(); k.t(Tone { f, to: f * 1.7, slide: 0.05, a: 0.004, d: 0.1, amp: 0.2, at: 0.15 + 0.14 * i as f32, ..T }); } }
            // It has set, or broken where it had: stone that ticks as it cools.
            3 => { for i in 0..6 { let f = 900. - 90. * i as f32 + 120. * k.roll(); k.hit(Stone, f, 0.5, 0.08, 0.34, 0.05 * i as f32 * (1. + 0.2 * i as f32)); } k.grit(80., 1200., 0.05, 0.3, 0.45, 0.); k.thump(120., 50., 0.2, 0.5); }
            _ => { k.hiss(Band, 380., 1500., 1.1, 0.25, 0.7, 0.45); k.creak(34., 60., 420., 0.5, 0.2, 0.05); for i in 0..4 { let f = 150. + 130. * k.roll(); k.t(Tone { f, to: f * 1.8, slide: 0.05, a: 0.004, d: 0.1, amp: 0.2, at: 0.1 + 0.13 * i as f32, ..T }); } }
        },
        Shiver => match m.n as i32 {
            // On points: two small glasses set down.
            4 => { let f = midi(91.) * (1. + 0.06 * k.roll()); k.hit(Crystal, f, 0.5, 0.12, 0.12, 0.); k.hit(Glass, f * 1.5, 0.4, 0.06, 0.07, 0.03); }
            1 => { k.whoosh(900., 3200., 0.12, 0.8); k.hit(Crystal, midi(86.), 0.6, 0.35, 0.25, 0.05); }
            2 => { for i in 0..12 { let f = midi(98. - 2.5 * i as f32) * (1. + 0.05 * k.roll()); k.hit(if i % 3 == 0 { Glass } else { Crystal }, f, 0.6, 0.3, 0.3, 0.04 * i as f32 * (1. + 0.12 * i as f32)); } k.grit(90., 4200., 0.4, 0.6, 0.4, 0.1); }
            // It cannot bear it: a crack, and then all of a plate on the floor.
            3 => { k.hit(Glass, midi(74.), 0.9, 0.5, 0.8, 0.); k.hit(Crystal, midi(75.), 0.9, 0.9, 0.5, 0.01); for i in 0..9 { let f = midi(88.) * (1. + 0.7 * k.roll()); k.hit(Glass, f, 0.6, 0.12, 0.26, 0.10 + 0.05 * i as f32); } k.grit(120., 5200., 0.2, 0.4, 0.5, 0.05); }
            // A plate is whole: three notes up, each let ring.
            5 => { for (i, n) in [79., 83., 86.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.5, 0.9, 0.24, 0.09 * i as f32); } }
            // One stops a blow: a wineglass struck with a knife.
            6 => { k.hit(Crystal, midi(81.), 0.8, 1.6, 0.5, 0.); k.hit(Crystal, midi(81.) * 1.007, 0.6, 1.6, 0.3, 0.); k.hit(Glass, midi(93.), 0.7, 0.2, 0.3, 0.); }
            _ => { for (i, n) in [74., 81., 85.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.4, 1.1, 0.2, 0.16 * i as f32); } }
        },
        Rustle => match m.n as i32 {
            // Stems through the air, or a root through the floor: dry wood, and what it throws up.
            1 => { k.whoosh(520., 2400., 0.12, 0.8); k.hit(Bone, 240., 0.5, 0.09, 0.4, 0.03); k.grit(110., 2200., 0.12, 0.3, 0.5, 0.05); k.thump(120., 48., 0.2, 0.5); }
            2 => { k.creak(90., 34., 700., 0.7, 0.35, 0.); for i in 0..6 { let f = 420. - 45. * i as f32; k.hit(Bone, f, 0.4, 0.08, 0.3, 0.06 + 0.07 * i as f32); } k.grit(80., 1800., 0.4, 0.6, 0.5, 0.1); }
            // The floor heaves for as long as this lasts.
            3 => { k.grit(55., 800., 0.6, 0.3, 0.7, 0.); k.creak(38., 92., 620., 0.6, 0.35, 0.); k.thump(58., 74., 0.5, 0.45); }
            _ => { k.grit(60., 2400., 0.35, 0.35, 0.4, 0.); k.creak(60., 48., 900., 0.4, 0.16, 0.12); }
        },
        Clatter => match m.n as i32 {
            // One corner after the other.
            4 => { k.hit(Bone, 190., 0.5, 0.07, 0.3, 0.); k.hit(Bone, 230., 0.5, 0.06, 0.2, 0.09); k.grit(50., 700., 0.1, 0.1, 0.2, 0.); }
            1 => { k.whoosh(260., 900., 0.12, 0.7); k.hit(Bone, 340., 0.6, 0.12, 0.7, 0.05); k.thump(130., 55., 0.15, 0.7); }
            2 => { for i in 0..6 { let f = 420. - 45. * i as f32; k.hit(Bone, f, 0.5, 0.1, 0.4, i as f32 * 0.06); } k.thump(100., 40., 0.3, 0.6); }
            3 => { for i in 0..4 { k.hit(Bone, 260. + 30. * i as f32, 0.5, 0.06, 0.35, 0.045 * i as f32); } }
            _ => { k.creak(60., 130., 1200., 0.5, 0.4, 0.); for i in 0..3 { k.hit(Bone, 280. + 50. * i as f32, 0.5, 0.08, 0.4, 0.25 + 0.07 * i as f32); } }
        },
        // --- everything else that lives down here ---
        BoneRise => { for i in 0..7 { let f = 420. + 95. * i as f32; k.hit(Bone, f, 0.6, 0.08, 0.3, i as f32 * 0.07); } k.grit(80., 1300., 0.3, 0.3, 0.6, 0.); k.creak(38., 66., 900., 0.4, 0.2, 0.1); }
        // Bone dragged back over stone, and a breath held.
        // A creak and a rattle going up, then a held breath: over before the blow, and nothing else climbs like it.
        // An empty strap: it creaks, and its buckle knocks twice against nothing.
        Satchel if m.n >= 3. => { k.creak(70., 120., 900., 0.45, 0.3, 0.); for i in 0..2 { k.hit(Iron, 520. - 90. * i as f32, 0.5, 0.09, 0.45, 0.22 + 0.16 * i as f32); } }
        Satchel => { k.hiss(Low, 500., 260., 0.8, 0.004, 0.13, 0.3); }
        Thrown => { k.whoosh(520., 1500., 0.11, 0.5); k.hiss(Low, 700., 300., 0.7, 0.002, 0.07, 0.2); }
        Looms => { for i in 0..4 { k.hit(Bone, 380. + 130. * i as f32, 0.6, 0.06, 0.4, i as f32 * 0.055); } k.grit(60., 1100., 0.25, 0.3, 0.45, 0.); k.whoosh(260., 620., 0.3, 0.55); }
        Gather => { k.whoosh(420., 180., 0.3, 0.45); k.grit(90., if m.n > 0.5 { 900. } else { 1500. }, 0.25, 0.2, 0.5, 0.); k.hit(Bone, 520., 0.5, 0.08, 0.35, 0.02); }
        // Stone with nothing behind it: low, and it goes on a moment, with crumbs running down inside. Beside the place only the low of it.
        Hollow => {
            let g = m.n.clamp(0.2, 1.);
            k.thump(128., 74., 0.38, 0.9 * g); k.hit(Wood, 104., 0.35, 0.42, 0.7 * g, 0.01);
            k.t(Tone { src: Noise, pass: Some(Band), c: 190., cto: 140., ct: 0.4, q: 5., a: 0.01, h: 0.08, d: 0.5, amp: 0.7 * g, at: 0.03, ..T });
            if m.n > 0.7 { k.grit(38., 2400., 0.9, 0.5, 0.45, 0.22); }
        }
        // Weight going over on stone; and then, if there is anything in it, that going over as well.
        Shift => {
            k.t(Tone { src: Noise, pass: Some(Low), c: 300., cto: 190., ct: 0.2, q: 1.8, a: 0.03, h: 0.08, d: 0.16, amp: 0.7, ..T }); k.thump(120., 62., 0.12, 0.45);
            if m.n > 0.5 { for (i, f) in [1480., 1130., 1610., 980.].into_iter().enumerate() { k.hit(if i % 2 == 0 { Crystal } else { Iron }, f, 0.5, 0.13, 0.3 / (1. + 0.4 * i as f32), 0.13 + 0.075 * i as f32); } }
        }
        // As a piece of what it wants would ring if one had it by the ear, twice, and breathed on rather than struck.
        Hum => {
            let r = gem_matter::Stuff::ALL.get(m.n as usize).copied().unwrap_or(gem_matter::Stuff::Stone).ring();
            for i in 0..2 { k.hit(crate::touch::body(r.timbre), r.pitch, 0.1, 0.5 + r.decay * 2., 0.16, 0.45 * i as f32); }
        }
        // Down, if it liked it; and up again if not.
        Gulp => { let (a, b) = if m.n > 0.5 { (260., 90.) } else { (110., 300.) }; k.t(Tone { f: a, to: b, slide: 0.16, a: 0.01, d: 0.2, amp: 0.4, ..T }); }
        // The stroke, the hum an octave under it, and a third that is a little flat, which is how one knows a bell.
        // Only the hum of it, when something else was loud.
        Toll if m.n < 0.5 => for (n, d, g) in [(33., 6., 0.3), (45., 5., 0.2), (48., 4., 0.09)] { k.hit(Bell, midi(n), 0.12, d, g, 0.25); },
        Toll => {
            k.hit(Iron, 210., 0.7, 0.5, 0.35, 0.); k.thump(74., 40., 0.6, 0.6);
            for (n, d, g) in [(33., 9., 0.5), (45., 7., 0.4), (48., 5.5, 0.26), (52., 4.5, 0.18), (57., 3.5, 0.14)] { k.hit(Bell, midi(n), 0.35, d, g, 0.01); }
            if m.n > 1. { k.hit(Bell, midi(46.), 0.4, 6., 0.3, 0.2); }
        }
        // It runs in, and drips a long way down behind the stone.
        Seep => {
            k.t(Tone { src: Noise, pass: Some(Band), c: 900., cto: 520., ct: 0.5, q: 3., a: 0.12, h: 0.2, d: 0.4, amp: 0.3, ..T });
            for i in 0..3 { let f = 420. + 260. * k.roll(); k.t(Tone { f, to: f * 1.8, slide: 0.05, a: 0.004, d: 0.09, amp: 0.22, at: 0.1 + 0.17 * i as f32, loose: 0.08, ..T }); }
        }
        // Two stuffs and nothing between them; or not quite nothing.
        // The faster the heat went, the louder and shorter; and then the iron says what it is now.
        Tempered => {
            let t = gem_matter::temper::Temper::from_word(m.n as u8);
            let (up, on) = t.rings();
            let fast = m.n / 100.;
            k.hiss(High, 1800. + 2200. * fast, 6200., 0.8, 0.01, 1.3 - 0.8 * fast, 0.15 + 0.5 * fast);
            k.hit(Iron, 880. * up, 0.8, 1.4 * on, 0.3, 0.45);
        }
        Idle => touch::dull(k, Touch::of(m.n)),
        Nearly => if m.n < 1.5 { let g = 0.12 + 0.3 * m.n.max(0.); k.hiss(High, 3400., 5200., 0.8, 0.01, 0.16 + 0.2 * m.n.max(0.), g); } else { for i in 0..2 { let f = 620. - 170. * i as f32; k.t(Tone { f, to: f * 1.7, slide: 0.03, d: 0.06, amp: 0.2, at: 0.09 * i as f32, loose: 0.1, ..T }); } },
        BoneSwing => { k.whoosh(650., 1900., 0.11, 0.7); for i in 0..2 { k.hit(Bone, 760., 0.6, 0.07, 0.26, i as f32 * 0.05); } }
        BoneDown => { for i in 0..8 { let f = 1100. - 90. * i as f32; k.hit(Bone, f, 0.6, 0.09, 0.3, i as f32 * (0.035 + 0.006 * i as f32)); } k.thump(140., 60., 0.14, 0.4); k.grit(70., 1700., 0.2, 0.3, 0.4, 0.1); }
        HarrierCome => { shriek(k, 1050., 1650., 0.35, 0.3, 0.); shriek(k, 1500., 1150., 0.3, 0.2, 0.34); flaps(k, 5, 0.09, 0.4); }
        HarrierDive => { shriek(k, 2300., 620., 0.4, 0.26, 0.); k.t(Tone { src: Noise, pass: Some(Band), c: 700., cto: 2600., ct: 0.35, q: 2., a: 0.3, d: 0.3, amp: 0.7, ..T }); }
        HarrierDown => { shriek(k, 1500., 380., 0.25, 0.3, 0.); k.t(Tone { f: 150., to: 50., d: 0.2, amp: 0.6, at: 0.24, ..T }); flaps(k, 4, 0.06, 0.35); k.grit(60., 2600., 0.15, 0.3, 0.3, 0.25); }
        ThiefCome => giggle(k, &[79., 82., 79., 84.], 0.),
        ThiefTakes => { k.whoosh(1500., 3800., 0.05, 0.5); for (i, n) in [86., 81., 75.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.6, 0.5, 0.17, i as f32 * 0.05); } giggle(k, &[84., 87., 84.], 0.2); }
        ThiefCaught => { k.t(Tone { src: Pulse(0.3), f: 900., to: 420., slide: 0.1, d: 0.2, amp: 0.2, crush: 9000., ..T }); k.thump(170., 60., 0.15, 0.5); for (i, n) in [81., 86.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.6, 0.9, 0.18, 0.1 + i as f32 * 0.06); } }
        ThiefAway => giggle(k, &[87., 84., 82., 79., 75.], 0.),
        SentrySees => for (i, n) in [81., 87.].into_iter().enumerate() { k.t(Tone { src: Fm(1.41, 1.8, 0.3), f: midi(n), h: 0.05, d: 0.35, amp: 0.24, at: i as f32 * 0.09, crush: 16000., loose: 0.002, ..T }); },
        SentryAlarm => {
            for i in 0..4 { let n = if i % 2 == 0 { 81. } else { 75. }; k.t(Tone { src: Pulse(0.35), f: midi(n), pass: Some(Band), c: 1500., q: 0.8, a: 0.004, h: 0.11, d: 0.08, amp: 0.4, at: i as f32 * 0.16, crush: 11000., loose: 0.002, ..T }); }
            k.hit(Bell, midi(69.), 0.8, 2.2, 0.32, 0.); k.hit(Bell, midi(63.), 0.8, 2., 0.2, 0.02);
        }
        BatsStir => { flaps(k, 3, 0.11, 0.2); for i in 0..2 { squeak(k, 4300., 0.05, i as f32 * 0.17); } }
        BatsBurst => { flaps(k, 10, 0.045, 0.55); for i in 0..8 { squeak(k, 4800., 0.11, i as f32 * 0.07); } k.hiss(Band, 900., 1900., 0.7, 0.05, 0.9, 0.5); }
        RatSqueak => { squeak(k, 3000., 0.16, 0.); squeak(k, 3500., 0.12, 0.1); }
        ToadCroak => {
            // Each toad has a pitch of its own, so a room of them is a room and not one loud toad.
            let f = 78. + 60. * k.roll();
            for i in 0..2 { k.t(Tone { src: Pulse(0.1), f: f * (1. + 0.12 * i as f32), to: f * 0.9, slide: 0.15, pass: Some(Band), c: 420. + 3. * f, q: 4., a: 0.02, h: 0.12, d: 0.09, amp: 0.85, at: i as f32 * 0.21, vib: (28., 1.5), ..T }); }
        }
        // Thick and slow, and lower than a frog's: it comes up through something that is not water.
        Bubble => { let g = 0.25 + 0.3 * m.n.clamp(0., 1.); for (f, at) in [(120., 0.), (165., 0.13)] { k.t(Tone { f, to: f * 2.6, slide: 0.09, d: 0.13, amp: g, at, loose: 0.2, ..T }); } k.hiss(Band, 380., 240., 1.2, 0.01, 0.2, g * 0.4); }
        ToadPlop => { k.t(Tone { f: 260., to: 950., slide: 0.05, d: 0.09, amp: 0.45, ..T }); k.t(Tone { f: 480., to: 1300., slide: 0.03, d: 0.06, amp: 0.2, at: 0.07, ..T }); k.hiss(Band, 900., 420., 1., 0.004, 0.18, 0.3); }
        MothSettles => { flaps(k, 4, 0.05, 0.14); k.t(Tone { src: Fm(2., 0.5, 0.3), f: midi(81.), to: midi(80.), slide: 0.4, a: 0.1, d: 0.9, amp: 0.06, ..T }); }
        WispCalls => for (i, n) in [86., 93., 88.].into_iter().enumerate() { k.t(Tone { src: Sine, f: midi(n), to: midi(n + 0.4), slide: 0.4, a: 0.09, h: 0.12, d: 0.9, amp: 0.13, at: i as f32 * 0.21, vib: (5.5, 0.35), send: 2., loose: 0.004, ..T }); },
        KeeperSwing => { k.whoosh(130., 620., 0.3, 1.5); k.hit(Iron, 172., 0.4, 1., 0.3, 0.2); k.thump(74., 36., 0.4, 0.6); }
        KeeperKneels => { iron_rain(k, 5, 0.07, 0.24, 0.); k.thump(86., 34., 0.5, 0.9); k.hit(Stone, 88., 0.4, 0.3, 0.5, 0.02); growl(k, 43., 31., 0.9, 0.35); }
        KeeperRises => { iron_rain(k, 4, 0.1, 0.18, 0.); growl(k, 33., 43., 0.7, 0.42); k.hit(Bell, midi(45.), 0.4, 2., 0.2, 0.5); }
        ReaperComes => {
            for (i, n) in [62., 63., 69., 70.].into_iter().enumerate() { k.t(Tone { src: Choir(0.25 + 0.2 * i as f32), f: midi(n), a: 1., h: 0.6, d: 2., amp: 0.2, vib: (4. + i as f32 * 0.4, 0.3), pan: i as f32 * 0.4 - 0.6, ..T }); }
            k.t(Tone { src: Noise, pass: Some(Band), c: 300., cto: 1400., ct: 1., q: 4., a: 0.9, h: 0.2, d: 1.2, amp: 0.8, ..T });
            k.hit(Bell, midi(51.), 0.4, 5., 0.3, 0.);
        }
        ReaperStrikes => { k.whoosh(900., 4200., 0.09, 0.8); k.hit(Iron, 1320., 0.9, 1.2, 0.3, 0.07); for n in [63., 68.] { k.t(Tone { src: Choir(1.), f: midi(n), to: midi(n - 5.), slide: 0.5, a: 0.02, h: 0.15, d: 0.8, amp: 0.24, ..T }); } k.thump(130., 38., 0.4, 0.7); }

        // --- the floor's temper, and the run ---
        AlarmUp => { let n = 38. + m.n.clamp(0., 6.).floor(); k.hit(Bell, midi(n), 0.25, 2.4, 0.26, 0.28); k.t(Tone { f: midi(n), a: 0.05, d: 0.9, amp: 0.2, at: 0.28, vib: (5., 0.2), ..T }); }
        HeatUp => {
            let hot = m.n.clamp(1., 4.);
            k.hit(Bell, midi(38.), 0.2 + 0.15 * hot, 4., 0.2 + 0.08 * hot, 0.); k.thump(70., 32., 0.9, 0.3 + 0.12 * hot);
            for n in [62., 63.] { k.t(Tone { src: Saw(0.1), f: midi(n), pass: Some(Low), c: 400., cto: 700. * hot, ct: 0.8, a: 0.7, h: 0.2, d: 1.3, amp: 0.035 * hot, vib: (8. + hot, 0.3), ..T }); }
        }
        Descend => {
            for i in 0..5 { let g = 0.5 * 0.78f32.powi(i); k.t(Tone { src: Strike(Stone, 0.3), f: 170. - 12. * i as f32, d: 0.14, amp: g, at: i as f32 * 0.24, ..T }); k.t(Tone { f: 90., to: 48., d: 0.1, amp: g, at: i as f32 * 0.24, ..T }); }
            k.hiss(Low, 900., 140., 1., 0.3, 1.8, 0.4);
        }
        FloorStart => { k.hit(Bell, midi(38.), 0.4, 5., 0.32, 0.); k.thump(64., 34., 0.8, 0.5); k.hiss(Band, 220., 160., 0.9, 0.4, 1.4, 0.35); }
        Win => { k.thump(90., 44., 0.6, 0.6); k.hit(Bell, midi(62.), 0.6, 4., 0.24, 0.); for i in 0..6 { let n = PENTA[4 + i] + 12.; k.hit(Crystal, midi(if n == 89. { 90. } else { n }), 0.4, 1.2, 0.06, 0.1 + i as f32 * 0.09); } }
        Lose => { k.thump(80., 26., 1.4, 0.8); k.hit(Bell, midi(38.), 0.5, 6., 0.42, 0.05); k.hiss(Low, 600., 90., 0.8, 0.01, 1.8, 0.4); }
        DeedDone => for (i, n) in [74., 78., 81., 86., 90.].into_iter().enumerate() { let at = i as f32 * 0.07; k.chip(n, 0.03, 0.16, 0.09, at); k.hit(Crystal, midi(n), 0.5, 1.3, 0.12, at); },
        // A chip out of an edge: thin, high, and the wrong note for a blade.
        Nick => { k.hit(Iron, 3350., 0.8, 0.07, 0.3, 0.); k.grit(90., 5200., 0.02, 0.09, 0.3, 0.01); }
        // Something rubbed into an edge until it stays there.
        Tilt => { k.t(Tone { src: Fm(2., 0.6, 0.4), f: midi(45.), to: midi(52.), slide: 0.5, a: 0.05, d: 1., amp: 0.25, ..T }); k.thump(60., 34., 0.3, 0.4); }
        Remade => { k.grit(70., 1800., 0.05, 0.35, 0.3, 0.); k.hit(Wood, 260., 0.7, 0.1, 0.4, 0.3); }
        Flinch => { k.hiss(Low, 700., 180., 0.9, 0.005, 0.2, 0.5); k.t(Tone { f: 130., to: 84., slide: 0.2, a: 0.01, d: 0.3, amp: 0.25, ..T }); }
        Throb => { k.thump(66., 40., 0.16, 0.45); k.thump(58., 36., 0.2, 0.3); }
        Slack => { k.t(Tone { f: 120., to: 40., slide: 1.2, a: 0.04, d: 1.5, amp: 0.4, ..T }); k.hiss(Low, 600., 90., 0.9, 0.02, 1.2, 0.4); }
        IceGives => { k.creak(700., 1500., 2600., 0.16, 0.4, 0.); if m.n > 0. { k.hit(Stone, 1900., 0.9, 0.12, 0.5, 0.05); k.hiss(Low, 900., 200., 0.8, 0.01, 0.5, 0.5); } }
        Thawed => { for i in 0..4 { let f = 1500. + 900. * k.roll(); k.hit(Stone, f, 0.9, 0.12, 0.35, i as f32 * 0.05); } k.grit(110., 3200., 0.2, 0.4, 0.4, 0.02); }
        Jet => { k.hiss(Band, 700., 2600., 0.7, 0.03, 0.9, 0.7); k.thump(90., 40., 0.3, 0.5); }
        Rumble => { k.thump(52., 34., 0.9, 0.6); k.grit(30., 300., 0.6, 0.7, 0.3, 0.); }
        Breach => { k.thump(110., 28., 0.8, 0.9); k.hit(Stone, 240., 0.8, 0.3, 0.6, 0.); k.grit(70., 1200., 0.8, 0.8, 0.6, 0.04); }
        Bound => { k.grit(120., 1900., 0.05, 0.3, 0.4, 0.); k.hit(Iron, 1240., 0.6, 0.5, 0.25, 0.28); }
        // It goes all at once, like a dropped cup.
        EdgeGoes => { k.hit(Crystal, 2100., 0.6, 0.35, 0.4, 0.); k.grit(140., 3600., 0.02, 0.25, 0.45, 0.02); k.hit(Iron, 520., 0.5, 0.12, 0.3, 0.); }
        // Ether going out instead of in, and what it does there. n: which, in the order of `powers::Verb`.
        Worked => match m.n as usize {
            // Set: it falls, and stops dead at a hard tick.
            0 => { k.hiss(Band, 1500., 230., 1.6, 0.02, 0.2, 0.6); k.thump(110., 60., 0.22, 0.3); k.hit(Stone, 1150., 0.7, 0.07, 0.38, 0.19); }
            // Draw: it rises, and something wet comes along with it.
            1 => {
                k.hiss(Band, 200., 820., 1.6, 0.3, 0.16, 0.6);
                for (i, f) in [250., 330., 440.].into_iter().enumerate() { k.t(Tone { f, to: f * 2.1, slide: 0.03, a: 0.004, d: 0.1, amp: 0.32, at: 0.2 + 0.08 * i as f32, ..T }); }
            }
            // Mend: a note from below and one from above close on the same one.
            2 => {
                for n in [57., 69.] { k.t(Tone { src: Fm(2., 0.4, 0.4), f: midi(n), to: midi(62.), slide: 0.22, a: 0.05, h: 0.24, d: 0.8, amp: 0.13, loose: 0.002, ..T }); }
                k.hit(Crystal, midi(74.), 0.3, 0.9, 0.09, 0.36);
            }
            // Stoke: a breath, and it crackles.
            3 => { k.hiss(Low, 240., 1900., 0.9, 0.22, 0.4, 0.55); k.grit(110., 3400., 0.3, 0.35, 0.75, 0.12); }
            // Thrust: a low shove, and air going with it.
            4 => { k.thump(105., 38., 0.32, 0.45); k.hiss(Low, 300., 110., 0.8, 0.05, 0.32, 0.7); }
            // Loose: a snap, and the pieces come down further and further apart.
            _ => {
                k.hit(Stone, 2300., 0.9, 0.05, 0.5, 0.); k.hiss(High, 3600., 0., 0.7, 0.001, 0.04, 0.35);
                for (i, f) in [1750., 1420., 1980., 1240.].into_iter().enumerate() { let i = i as f32; k.hit(Stone, f, 0.8, 0.06, 0.36 - 0.05 * i, 0.07 + 0.055 * i + 0.012 * i * i); }
            }
        },
        PowerTurns => k.hit(Crystal, midi(74. + 4. * m.n), 0.3, 0.3, 0.16, 0.),
        // The first two notes of a deed.
        Tried => for (i, n) in [74., 78.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.4, 0.8, 0.1, i as f32 * 0.09); },
        // Over the coals, along the stone, and it sings again.
        Whet => {
            for i in 0..3 { let at = i as f32 * 0.17; k.t(Tone { src: Noise, pass: Some(Band), c: 2300., cto: 5200., ct: 0.12, q: 2.4, a: 0.03, d: 0.09, amp: 0.42, at, loose: 0.04, ..T }); }
            k.hiss(High, 2600., 5200., 0.7, 0.02, 0.5, 0.16); k.hit(Iron, 1760., 0.8, 1.1, 0.2, 0.52);
        }
        // A blow on a chest with iron over it, and flakes of it going across the floor. The thinner it is, the higher.
        Plated => {
            let thin = 1. - m.n.clamp(0., 1.);
            k.thump(150., 52., 0.2, 0.7); k.hit(Iron, 300. + 190. * thin, 0.7, 0.26, 0.6, 0.); k.hit(Iron, 1120. + 500. * thin, 0.8, 0.3, 0.24, 0.004);
            k.hiss(High, 3400., 0., 0.7, 0.001, 0.04, 0.4); iron_rain(k, 4, 0.06, 0.12, 0.12);
        }
        // Plates knocking together. n: 1 at a run, and after the point how much of a suit there is.
        Clink => { let (run, suit) = apart(m.n); touch::mail(k, 0.3 + 0.7 * suit, 0.45 + 0.2 * run.min(1.), 0.4); }
        // One pane, and what it held running down the outside.
        Crack => {
            for (i, f) in [2350., 3100., 4200.].into_iter().enumerate() { let f = f * (0.95 + 0.1 * k.roll()); k.hit(Glass, f, 0.9, 0.16, 0.34, i as f32 * 0.018); }
            k.hiss(High, 4200., 0., 0.7, 0.001, 0.05, 0.4); k.grit(60., 3900., 0.08, 0.2, 0.25, 0.05); k.hiss(Band, 700., 380., 1.4, 0.08, 0.3, 0.2);
        }
        // Under the breath: something low and wet, and lower the worse it is. And let go again.
        Wound => { let bad = m.n.clamp(0., 1.); k.thump(120. - 40. * bad, 50., 0.18, 0.3 + 0.2 * bad); k.hiss(Low, 500., 200., 0.8, 0.03, 0.3, 0.16); }
        Eased => k.hiss(Band, 420., 900., 0.8, 0.12, 0.5, 0.14),
        // Boards with a rim round them, and duller the less there is of it.
        Blocked => { let left = m.n.clamp(0., 1.); k.hit(Wood, 150. + 90. * left, 0.6, 0.2, 0.7, 0.); k.hit(Iron, 620., 0.6, 0.18, 0.24, 0.004); k.thump(140., 60., 0.12, 0.5); }
        Splits => { for i in 0..4 { let f = 210. + 130. * k.roll(); k.hit(Wood, f, 0.7, 0.14, 0.42, 0.03 * i as f32); } k.grit(50., 1500., 0.05, 0.25, 0.4, 0.); }
        // The ring of it stops short, and the rest rings on the floor.
        Snaps => { k.hit(Iron, 1900., 0.9, 0.09, 0.6, 0.); k.hit(Iron, 1240., 0.8, 0.7, 0.3, 0.18); iron_rain(k, 4, 0.06, 0.2, 0.18); }
        // Bone, with iron and cloth between it and you: dull, close together, and lower the more of it there was.
        Crunch => { let x = m.n.clamp(0., 1.); k.thump(150. - 50. * x, 52., 0.14, 0.5 + 0.4 * x); for i in 0..3 { let f = 520. - 140. * x + 160. * k.roll(); k.hit(Bone, f, 0.8, 0.07, 0.5, 0.014 + 0.021 * i as f32); } k.grit(70., 1100., 0.03, 0.12, 0.35, 0.02); }
        // A point drawn across a plate, and off the end of it.
        Skids => { k.hiss(Band, 2600., 5200., 3.2, 0.012, 0.16, 0.5); k.grit(190., 4600., 0.02, 0.15, 0.35, 0.); k.hit(Iron, 3150., 0.6, 0.42, 0.2, 0.12); }
        // Overhead it cracks and then rolls; a long way off it only rolls, and later.
        LimbSets => { k.grit(120., 1500., 0.1, 0.6, 0.5, 0.); k.hit(Iron, 210., 0.9, 1.1, 0.6, 0.35); k.thump(90., 40., 0.3, 0.6); }
        LimbChips => { k.hit(Iron, 480., 0.6, 0.25, 0.4, 0.); k.grit(90., 2400., 0.02, 0.15, 0.3, 0.); }
        LimbGoes => { k.hit(Iron, 300., 0.9, 0.5, 0.6, 0.); iron_rain(k, 5, 0.06, 0.3, 0.25); }
        Thunder => {
            let (near, at) = if m.n > 0.5 { (1., 0.) } else { (0.45, 1.6) };
            if near > 0.9 { k.hiss(High, 2400., 900., 0.7, 0.001, 0.12, 0.6); k.thump(120., 30., 0.5, 1.); }
            for i in 0..4 { let w = 0.35 * i as f32 + 0.2 * k.roll(); k.t(Tone { src: Noise, pass: Some(Low), c: 260. * near + 90., cto: 60., ct: 1.6, q: 0.8, a: 0.05 + 0.1 * i as f32, h: 0.3, d: 1.5, amp: near * (0.9 - 0.18 * i as f32), at: at + w, ..T }); }
        }
        // Iron with more on it than it can hold: two tones so close that they beat, higher and faster the more there is, and a crackle over them.
        IronHums => {
            let x = m.n.clamp(0., 1.);
            for (i, f) in [118., 118. + 3. + 9. * x].into_iter().enumerate() { k.t(Tone { src: Choir(0.1), f: f * (1. + 0.5 * x), a: 0.15, h: 0.5, d: 0.7, amp: 0.1 + 0.16 * x, pan: i as f32 * 0.5 - 0.25, ..T }); }
            k.grit(30. + 130. * x, 5200., 0.01, 0.4 + 0.5 * x, 0.08 + 0.3 * x * x, 0.2);
        }
        // What breaks says so itself; this is only what flies.
        Off => {}
        Notice => k.t(Tone { src: Noise, pass: Some(Band), c: 3200., q: 1.2, a: 0.006, d: 0.035, amp: 0.1, ..T }),
    }
}

/// The signature. Two grace notes make the leap the whole score is built on, the chord lands under them, glitter falls
/// off it, and beneath, something low leans on the wrong note, harder for every gem already taken.
fn gem(alarm: f32, amp: f32, k: &mut Kit) {
    let a = (alarm.clamp(0., 6.)) as usize;
    let chord = GEM[a];
    k.chip(chord[0], 0.02, 0.07, 0.08 * amp, 0.); k.chip(chord[1], 0.03, 0.14, 0.08 * amp, 0.055);
    for (i, n) in chord.into_iter().enumerate() {
        k.t(Tone { src: Strike(Crystal, 0.75), f: midi(n), d: 2.6 - 0.25 * i as f32, amp: amp * (0.3 - 0.035 * i as f32), at: 0.052 * i as f32, pan: i as f32 * 0.24 - 0.36, send: 1.6, loose: 0.001, ..T });
    }
    k.t(Tone { src: Pluck(0.6), f: midi(chord[0] - 12.), d: 1.8, amp: 0.26 * amp, at: 0.1, loose: 0.001, ..T });
    for i in 0..5 {
        let (n, pan) = (chord[k.pool.dice.below(4)] + 12., k.roll() * 1.6 - 0.8);
        k.t(Tone { src: Strike(Crystal, 0.3), f: midi(n), d: 0.5, amp: 0.05 * amp, at: 0.22 + 0.085 * i as f32, pan, send: 2., loose: 0.04, ..T });
    }
    let lean = 0.05 + 0.022 * a as f32;
    k.t(Tone { src: Choir(0.15 + 0.1 * a as f32), f: midi(50.), a: 0.35, h: 0.35, d: 1.5, amp: lean * amp, at: 0.12, ..T });
    k.t(Tone { src: Choir(0.1), f: midi(51.), to: midi(50.8), slide: 0.6, a: 0.5, h: 0.2 + 0.1 * a as f32, d: 1.2, amp: lean * 0.8 * amp, at: 0.2, ..T });
}

/// Underfoot: weight, material, scuff. Walking is most of the game, so it is quiet and never twice the same.
fn iron_rain(k: &mut Kit, n: usize, gap: f32, amp: f32, at: f32) {
    for i in 0..n { let (f, a, w) = (620. + 2100. * k.roll(), 0.6 + 0.4 * k.roll(), k.roll()); k.hit(Iron, f, 0.55, 0.3, amp * a, at + (i as f32 + 0.5 * w) * gap); }
}
fn growl(k: &mut Kit, from: f32, to: f32, h: f32, amp: f32) {
    k.t(Tone { src: Fm(0.503, 3.2, 9.), f: midi(from), to: midi(to), slide: h, pass: Some(Low), c: 900., cto: 320., ct: h, q: 1.2, a: 0.06, h, d: 0.5, amp, drive: 0.7, vib: (17., 0.7), crush: 13000., ..T });
    k.t(Tone { src: Choir(0.5), f: midi(from), to: midi(to), slide: h, a: 0.08, h: h * 0.8, d: 0.5, amp: amp * 0.6, ..T });
}
fn shriek(k: &mut Kit, f: f32, to: f32, h: f32, amp: f32, at: f32) {
    k.t(Tone { src: Fm(1.51, 2.4, 2.), f, to, slide: h, pass: Some(High), c: 500., a: 0.02, h, d: 0.14, amp, at, vib: (31., 0.9), crush: 18000., loose: 0.05, ..T });
}
fn flaps(k: &mut Kit, n: usize, gap: f32, amp: f32) {
    for i in 0..n { k.t(Tone { src: Noise, pass: Some(Band), c: 620., cto: 330., ct: 0.04, q: 1.1, a: 0.018, d: 0.07, amp, at: i as f32 * gap, loose: 0.13, ..T }); }
}
fn squeak(k: &mut Kit, f: f32, amp: f32, at: f32) {
    k.t(Tone { src: Fm(2.02, 0.8, 0.2), f, to: f * 1.35, slide: 0.03, a: 0.006, h: 0.015, d: 0.05, amp, at, loose: 0.13, ..T });
}
fn giggle(k: &mut Kit, notes: &[f32], from: f32) {
    for (i, n) in notes.iter().enumerate() { k.t(Tone { src: Pulse(0.2), f: midi(*n - 0.7), to: midi(*n), slide: 0.02, pass: Some(Band), c: 1900., q: 1.3, a: 0.006, h: 0.03, d: 0.06, amp: 0.3, at: from + i as f32 * 0.085, crush: 10000., ..T }); }
}

/// 0 move, 1 accept, 2 back, 3 refused.
pub fn ui(kind: u8, k: &mut Kit) {
    match kind {
        0 => { k.chip(74., 0.004, 0.03, 0.09, 0.); k.hit(Wood, 900., 0.3, 0.03, 0.12, 0.); }
        1 => { k.chip(74., 0.02, 0.05, 0.1, 0.); k.chip(81., 0.03, 0.12, 0.11, 0.055); k.hit(Crystal, midi(86.), 0.4, 0.7, 0.1, 0.055); }
        2 => { k.chip(74., 0.02, 0.05, 0.09, 0.); k.chip(69., 0.03, 0.1, 0.09, 0.055); }
        _ => for (i, n) in [51., 50.].into_iter().enumerate() { k.chip(n, 0.05, 0.07, 0.15, i as f32 * 0.09); },
    }
}

/// The whole screen running from one picture into another, told in `s` seconds. `back` is a pause ending.
/// 0 boot, 1 menu, 2 into the run, 3 a new floor, 4 pause, 5 death, 6 victory.
pub fn pour(kind: u8, s: f32, chord: [f32; 4], back: bool, k: &mut Kit) {
    // Long ones are heard over music, and must not lean on it.
    k.at.gain *= if matches!(kind, 2 | 5 | 6) { 0.6 } else { 0.75 };
    let cloud = |from, to, thin, thick| Cloud { chord, from, to, thin, thick, ring: 0.2, warp: 0. };
    let wash = |c: f32, cto: f32, a: f32, amp: f32| Tone { src: Noise, pass: Some(Band), c, cto, ct: s * 0.8, q: 0.9, a: s * a, d: s * (1.05 - a), amp, ..T };
    match kind {
        // Out of nothing: a few grains, then all of them, and they are the first two notes of the tune.
        0 => {
            k.dust(cloud(-5., 8., 6., 120.), (s * 0.7, s * 0.1, s * 0.5), 0.34, 0., 0.85);
            k.dust(cloud(-7., 2., 15., 60.), (s * 0.5, s * 0.2, s * 0.5), 0.3, 0., 0.4);
            k.t(wash(220., 1500., 0.8, 0.2));
            k.t(Tone { src: Saw(0.1), f: midi(38.), pass: Some(Low), c: 90., cto: 600., ct: s * 0.8, a: s * 0.8, h: s * 0.1, d: 0.9, amp: 0.22, ..T });
            for (i, n) in [74., 81.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.4, 1.8, 0.2, s * (0.72 + 0.16 * i as f32)); }
        }
        // Down through the floor.
        2 => {
            k.dust(cloud(11., -5., 100., 45.), (s * 0.12, s * 0.5, s * 0.5), 0.36, 0., 0.8);
            k.t(wash(3200., 170., 0.35, 0.5));
            k.t(Tone { f: 170., to: 36., slide: s * 0.8, a: s * 0.3, h: s * 0.4, d: 0.35, amp: 0.28, ..T });
            k.t(Tone { f: 92., to: 34., d: 0.55, amp: 0.6, drive: 0.3, at: s * 0.86, ..T }); k.hit(Bell, midi(50.), 0.35, 2.4, 0.2, s * 0.86);
        }
        // From every side at once, into the chord the floor will be standing on.
        3 => {
            for (from, wide) in [(-6., 0.9), (12., 0.5)] { k.dust(Cloud { warp: 0.4, ..cloud(from, 4., 25., 90.) }, (s * 0.6, s * 0.1, s * 0.35), 0.3, 0., wide); }
            k.t(wash(400., 1200., 0.7, 0.28));
            for i in 0..4 { k.hit(Crystal, midi(rung(&chord, 4. + i as f32)), 0.35, 1.5, 0.13, s * (0.8 + 0.03 * i as f32)); }
            k.t(Tone { f: 80., to: 48., a: 0.01, d: 0.45, amp: 0.4, at: s * 0.8, ..T });
        }
        // The picture slumps; or picks itself up.
        4 => {
            let (from, to, lo, hi) = if back { (0., 6., 130., 260.) } else { (6., 0., 260., 130.) };
            k.dust(cloud(from, to, 90., 60.), (0.008, s * 0.6, s * 0.7), 0.26, 0., 0.5);
            k.t(Tone { src: Tri, f: lo, to: hi, slide: s * 0.7, pass: Some(Low), c: 900., a: 0.01, h: s * 0.6, d: s * 0.6, amp: 0.24, ..T });
        }
        // All of you comes apart, and there is less and less of it to hear.
        5 => {
            k.dust(Cloud { warp: 0.6, ring: 0.3, ..cloud(9., -8., 130., 3.) }, (0.01, s * 0.8, s * 0.6), 0.42, 0., 0.9);
            k.dust(cloud(2., -8., 60., 4.), (0.02, s * 0.7, s * 0.6), 0.34, s * 0.08, 0.4);
            k.t(wash(2400., 110., 0.06, 0.45));
            for n in [50., 51.] { k.t(Tone { src: Choir(0.4), f: midi(n), to: midi(n - 12.), slide: s, a: 0.05, h: s * 0.6, d: s * 0.8, amp: 0.2, ..T }); }
        }
        // Everything there is goes up.
        6 => {
            let won = [62., 66., 69., 74.];
            k.dust(Cloud { chord: won, ring: 0.35, ..cloud(-4., 10., 50., 130.) }, (s * 0.15, s * 0.6, s * 0.9), 0.36, 0., 0.9);
            k.dust(Cloud { chord: won, ..cloud(-6., 4., 30., 70.) }, (s * 0.2, s * 0.5, s * 0.6), 0.32, 0., 0.4);
            k.t(wash(500., 4200., 0.75, 0.24));
            for (i, n) in [62., 69., 74., 78., 81., 86.].into_iter().enumerate() { k.hit(Crystal, midi(n), 0.45, 1.8, 0.14, s * (0.2 + 0.13 * i as f32)); }
        }
        // A menu bending: over before it is noticed.
        _ => k.dust(cloud(3., 5., 80., 50.), (s * 0.15, s * 0.3, s * 0.6), 0.13, 0., 0.5),
    }
}

/// Every event there is a sound for, for tests and the bench.
pub fn every() -> impl Iterator<Item = Ev> {
    const { assert!(size_of::<Ev>() == 1) };
    // Safety: a fieldless enum with no explicit numbers has a member for every index below COUNT.
    (0..Ev::COUNT).map(|i| unsafe { std::mem::transmute::<u8, Ev>(i as u8) }).filter(|e| !matches!(e, Ev::Grain | Ev::Off))
}
