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
