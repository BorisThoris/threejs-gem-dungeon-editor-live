//! Odds at the forge. Each row gives the chances in a thousand of at least the second, third, fourth and fifth grades.
pub const ODDS: [[i32; 4]; 3] = [[390, 105, 23, 3], [615, 265, 85, 15], [820, 480, 210, 55]];
/// Low and high marks out of a hundred. A fine piece of common work can beat a poor piece of the next grade.
pub const MARKS: [(i32, i32); 5] = [(1, 44), (25, 62), (42, 80), (60, 94), (82, 100)];
pub const INSCRIBED: [f32; 5] = [0., 0.06, 0.23, 0.55, 1.];
pub const RARE_STOCK: [f32; 5] = [0., 0.12, 0.36, 0.65, 1.];
pub const SIGNED: [f32; 5] = [0., 0., 0., 0.55, 1.];
/// The part that changes stuff as a share of the weight of an iron weapon.
pub const SHARE: f32 = 0.30;
pub const SWING: f32 = 0.48;
pub const RETURN: f32 = 0.33;
pub const RING: f32 = 0.28;
pub const SPLIT: f32 = 0.32;
pub const STRAIN: f32 = 0.23;
pub const FINISH: f32 = 0.27;
pub const KEEN: u8 = 86;
pub const SPEED: f32 = 0.11;
pub const FIT: f32 = 0.19;
/// Working end. Length, opening, time to start, time to recover, weight and wear, as shares of an ordinary one.
pub const CUT: [[f32; 6]; 5] = [
    [1.18, 0.75, 1.16, 1.10, 1.10, 1.12],
    [0.83, 1.12, 0.75, 0.87, 0.90, 1.03],
    [1.01, 0.86, 1.22, 1.18, 1.18, 1.18],
    [0.92, 1.37, 1.04, 1.15, 1.06, 0.91],
    [1.06, 0.88, 0.89, 0.80, 0.80, 1.36],
];
/// A bore or a pair of limbs. Speed, scatter, time to start, time to recover, weight and report.
pub const SHOT: [[f32; 6]; 5] = [
    [1.14, 0.63, 1.22, 1.10, 1.11, 1.12],
    [0.87, 1.35, 0.74, 0.82, 0.90, 1.07],
    [1.29, 1.11, 1.31, 1.15, 1.16, 1.30],
    [0.92, 0.81, 1.08, 1.14, 1.04, 0.59],
    [1.06, 1.22, 0.89, 0.82, 0.83, 0.86],
];
/// Grip. Time to start, time to recover, report, kick, scatter and wear.
pub const GRIP: [[f32; 6]; 5] = [
    [1.13, 0.79, 1.04, 0.80, 0.96, 0.94],
    [0.84, 1.15, 1.08, 1.28, 1.14, 1.02],
    [1.02, 1.09, 0.68, 0.98, 1.06, 1.10],
    [1.09, 1.04, 1.10, 0.92, 0.72, 0.78],
    [0.92, 0.89, 1.25, 1.04, 1.02, 1.23],
];
pub const HUSH: f32 = 0.36;
pub const HASTE: f32 = 0.66;
pub const AIM: f32 = 0.52;
pub const STEP: f32 = 1.19;
pub const LAST: f32 = 0.70;
pub const BRIGHT: f32 = 1.34;
/// A smith can shift the balance a little as well as choosing a pattern. Three passes on the wheel, then no metal left to spare.
pub const BALANCE: f32 = 0.045;
pub const PASSES: u8 = 3;
pub const POLISH: u8 = 5;
pub const FINING: u16 = 30;
pub const HEAT: f32 = 5.;
