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
pub const LEVER: f32 = 0.45;
/// From one click of a gun with no load in it to the next.
pub const CLICK: f32 = 0.2;
pub const RECOVER: f32 = 0.35;
pub const BUFFER: f32 = 0.30;
pub const LOAD: f32 = 1.05;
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
