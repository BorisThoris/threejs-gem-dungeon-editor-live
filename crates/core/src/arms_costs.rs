//! Time in seconds, distances in tiles and stock in grains.
use crate::data::Weapon::{self, *};

/// Windup, recovery, reach, half arc and harm of a deliberate blow.
pub fn stroke(w: Weapon) -> (f32, f32, f32, f32, i32) {
    match w {
        Maul => (0.78, 1.10, 2.05, 14., 5),
        Greatsword => (0.65, 1.05, 2.35, 42., 5),
        Sword => (0.32, 0.62, 2.2, 14., 3),
        Spear => (0.38, 0.8, 2.9, 12., 3),
        Axe => (0.55, 1., 1.9, 31., 5),
        Bill => (0.43, 0.82, 2.65, 20., 2),
        Knife => (0.22, 0.35, 1.1, 10., 2),
        Pick => (0.42, 0.75, 1.65, 16., 3),
        Staff => (0.26, 0.48, 1.85, 51., 2),
        Flail => (0.6, 0.91, 2.45, 37., 4),
        _ => (0.23, 0.55, 1.35, 46., 1),
    }
}
/// A held primary attack carries the weapon through its ordinary line with more commitment.
pub const CHARGE_REACH: f32 = 1.12;
pub const CHARGE_WIND: f32 = 1.35;
pub const CHARGE_SET: f32 = 0.09;
pub const CHARGE_RETURN: f32 = 1.2;
/// How far to either side of the aim a held blow from above can strike, in degrees. It has the force of the full cut, and all of it for one.
pub const FELL_ARC: f32 = 20.;
pub struct Charged {
    pub arc: f32, pub harm: i32, pub room: usize, pub point: bool,
}
pub fn charge(w: Weapon) -> Charged {
    let (arc, harm, room, point) = match w {
        Sword => (72., 1, 2, false),
        Axe => (76., 1, 2, false),
        Greatsword => (15., 2, 1, true),
        Maul => (65., 2, 2, false),
        Spear => (14., 1, 1, true),
        Bill => (52., 1, 2, false),
        Knife => (12., 1, 1, true),
        Pick => (38., 1, 1, false),
        Staff => (47., 1, 2, false),
        Flail => (64., 1, 2, false),
        _ => (45., 1, 1, false),
    };
    Charged { arc, harm, room, point }
}
/// How much of whoever swings goes along with a blow that was not drawn back, of 0 to 1, and from which weight of the head on, in
/// grains of stone, that comes through the haft whole.
pub const BODY_BEHIND: f32 = 0.35;
pub const HEAD_BACKED: f32 = 1900.;
/// A windup longer than this many seconds only gathers, and so many more go by before the head is there.
pub const GATHERS: f32 = 0.32;
pub const COMES: f32 = 0.1;
/// How much of the windup of a light blow only draws the weapon back, in seconds. The rest is what brings its head forward, and that alone says
/// how hard it lands. Whoever begins sooner is home sooner: as much is gone from the recovery, and from one blow to the next it is as long as
/// without it.
///
/// Reckoned with an arm of measured strength: a cut takes the square root of twice the angle by what has to be turned, against the pull. That is
/// 0.23 seconds for a sword of 1.1 kg, and 0.34 for a maul as heavy as its own grains, 3 kg. A thrust only pushes a weapon along itself. Two arms
/// put the point of a greatsword out within 0.14 seconds, so its windup was long enough as it was.
pub fn drawn_back(w: Weapon) -> f32 { match w { Sword => 0.09, Maul => 0.10, _ => 0. } }
/// From one blow to the next for an arm so many times as `slow` as a whole one, where `drawn` of the windup only draws back. That part is made up
/// for as it is, and is no slower.
pub fn between(windup: f32, recovery: f32, drawn: f32, slow: f32) -> f32 { windup + (recovery + drawn) * slow - drawn }
/// No head comes faster, in tiles a second. How far one falls that was raised overhead, in degrees.
pub const HEAD_FASTEST: f32 = 12.;
pub const FALLS: f32 = 110.;
/// Grains of stone at a tile a second for each grain of dust that a blow stirs up, the most there may be, and how many tiles a
/// second faster it flies for each.
pub const DUST_FOR: f32 = 1500.;
pub const DUST_MOST: f32 = 90.;
pub const DUST_FLIES: f32 = 0.03;
/// How much more of a sound brittle wall a blunt head crushes, for each sword's weight of it that lands square.
pub const SOUND_CRUSH: f32 = 1.;
/// From how many tiles past the hand a weapon is a long one, and up to how many a blade is so short that the hand is back at once.
pub const LONG_ARM: f32 = 1.3;
pub const HANDY_ARM: f32 = 0.8;
/// From how many times the weight of a sword's blade a blunt head crushes; and how far beside the haft one hangs that swings on a chain,
/// as a share of the length of the haft.
pub const CRUSHES_FROM: f32 = 2.;
pub const HANGS_OFF: f32 = 0.2;
pub const LEVER: f32 = 0.45;
/// From one click of a gun with no load in it to the next.
pub const CLICK: f32 = 0.2;
pub const RECOVER: f32 = 0.35;
/// Seconds for a grip to travel between a carry point and its ready position.
pub const DRAW_HAND: f32 = 0.29;
pub const DRAW_BACK: f32 = 0.46;
pub const DRAW_FLOOR: f32 = 0.38;
pub const DRAW_PASS: f32 = 0.32;
/// Seconds to move both grips to the other side.
pub const DRAW_LONG_PASS: f32 = 0.52;
/// Fraction of the inward draw spent reaching for the grip.
pub const DRAW_REACH: f32 = 0.55;
pub const BUFFER: f32 = 0.30;
pub const LOAD: f32 = 1.05;
pub const CROSSBOW_LOAD: f32 = 1.28;
pub const BOLT_SPEED: f32 = 42.;
pub const DRAW: f32 = 0.75;
pub const ARROWS: u8 = 6;
pub const SHAFT_COST: u16 = 40;
pub const WEIGHT_COST: u16 = 120;
pub const STEP: f32 = 0.085;
pub const LOFT: f32 = 2.15;
pub const BRACE: f32 = 1.25;
pub const SWAT: f32 = 6.;
pub const LIFT: f32 = 4.;
pub const FALL: f32 = 12.;
pub const NEAR: f32 = 0.55;
pub const SHOT: f32 = 18.;
/// Tiles per second of a bow shaft from the shortest draw to a full one.
pub const BOW_SPEED: (f32, f32) = (18., 34.);
/// How much of a shaft sits in the material it struck.
pub const EMBED: f32 = 0.07;
/// The narrow point takes this fraction of a normal stroke out of wood.
pub const SHAFT_WOOD_BITE: f32 = 0.18;
/// An old shaft works loose, even if the material still holds it.
pub const LODGED: f32 = 35.;
pub const BULB: f32 = 3.;
pub const BUSY: f32 = 0.2;
pub const POCKET: f32 = 1.45;
pub const WIDE: f32 = 0.38;
pub const SHAFTS: usize = 16;
pub const MEMORY: f32 = 4.;
pub const SNAP_ARC: f32 = 12.;
pub const TOW: f32 = 1.;
pub const STAND: f32 = 0.1;
pub const LAST_LOAD: f32 = 1.05;
pub const CACHE: f32 = 0.33;
pub const LOW: f32 = 1.94;
pub const HOIST: f32 = 3.2;
pub const DRY_LIME: f32 = 18.;
pub const BACK_OUT: f32 = 0.45;
pub const RECEIVE: f32 = 1.5;
pub const RECEIVE_MAX: f32 = 3.;
pub const CLEAVE_COST: i32 = 2;
pub const STEPS: usize = 12;

/// Extra time to link a click after recovery. Two more clicks can complete a three-blow sequence.
pub const LINK: f32 = 0.44;
pub const HAMMER_THROW: f32 = 2.2;
/// Name, windup, recovery, reach, half arc, damage and number of bodies the stroke can cross.
pub fn follow(w: Weapon, beat: u8) -> Option<(&'static str, f32, f32, f32, f32, i32, usize)> {
    match (w, beat) {
        (Greatsword, 2) => Some(("Back sweep", 0.26, 0.38, 2.12, 86., 3, 3)),
        (Greatsword, 3) => Some(("Whirlwind", 0.48, 0.94, 2.42, 180., 4, 8)),
        (Maul, 2) => Some(("Haft sweep", 0.30, 0.41, 1.82, 78., 2, 3)),
        (Maul, 3) => Some(("Hammer wheel", 0.60, 1.12, 2.16, 180., 3, 6)),
        (Sword, 2) => Some(("Back cut", 0.16, 0.26, 1.69, 54., 2, 2)),
        (Sword, 3) => Some(("Cross cut", 0.28, 0.58, 1.94, 83., 3, 3)),
        (Axe, 2) => Some(("Raking cut", 0.22, 0.36, 1.62, 68., 2, 2)),
        (Axe, 3) => Some(("Felling cut", 0.38, 0.74, 1.88, 98., 4, 3)),
        (Bill | Flail, 2) => Some(("Return sweep", 0.25, 0.38, 2.04, 71., 2, 2)),
        (Bill | Flail, 3) => Some(("Wide reap", 0.39, 0.76, 2.36, 112., 3, 4)),
        (Spear, 2) => Some(("Butt sweep", 0.17, 0.32, 2.6, 68., 2, 2)),
        (Spear, 3) => Some(("Long thrust", 0.33, 0.57, 2.95, 10., 4, 1)),
        (Knife, 2) => Some(("Reverse cut", 0.09, 0.19, 1.10, 48., 1, 2)),
        (Knife, 3) => Some(("Heart stab", 0.15, 0.40, 1.26, 13., 3, 1)),
        (Pick, 2) => Some(("Hook", 0.22, 0.32, 1.45, 50., 2, 2)),
        (Pick, 3) => Some(("Spike", 0.31, 0.63, 1.72, 12., 4, 1)),
        _ => None,
    }
}
