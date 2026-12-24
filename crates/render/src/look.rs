//! What each light is like round about, and how each kind of place is graded. All linear light.

use gem_core::LightKind;
use gem_core::map::Biome;

/// What a light is but for its colour, which is of what burns or shines there: see `gem_core::burning`.
pub struct Burn { /// How wide the source is, and so how soft its shadows are.
    pub size: f32, /// How restless what gives it is, 0..1.
    pub waver: f32, /// Strength of the haze around it. What burns oil or wood has none: the air it lights is the haze (`air.wgsl`), and the flame has a body.
    pub haze: f32 }

pub fn burn(k: LightKind) -> Burn {
    let b = |size, waver, haze| Burn { size, waver, haze };
    match k {
        LightKind::Fire => b(0.2, 0.24, 0.35),
        LightKind::Lamp => b(0.1, 0.05, 0.0),
        LightKind::Brazier => b(0.2, 0.16, 0.),
        LightKind::Torch => b(0.14, 0.18, 0.),
        LightKind::Shop => b(0.2, 0.04, 0.),
        LightKind::Wisp => b(0.16, 0.2, 0.6),
        LightKind::Warden => b(0.12, 0.22, 0.4),
        LightKind::Sentry => b(0.08, 0.05, 0.5),
        LightKind::Ward => b(0.2, 0.08, 0.35),
        LightKind::Moth => b(0.05, 0.3, 0.2),
        LightKind::Font => b(0.2, 0.1, 0.25),
        LightKind::Sac => b(0.25, 0.22, 0.4),
        LightKind::Glow => b(0.25, 0.08, 0.15),
        LightKind::Day => b(0.1, 0., 0.),
        // It neither wavers nor smokes: nobody is to take it for a torch.
        LightKind::Glim => b(0.12, 0., 0.),
        LightKind::Glass => b(0.08, 0.03, 0.0),
        LightKind::Boss => b(0.3, 0.12, 0.2),
        LightKind::Bomb => b(0.05, 0.5, 0.4),
    }
}

/// Ambient, tint of the shadows, tint of the lights, saturation.
#[derive(Clone, Copy)]
pub struct Grade { pub amb: [f32; 3], pub low: [f32; 3], pub high: [f32; 3], pub sat: f32 }
pub fn grade(b: Biome) -> Grade {
    match b {
        Biome::Timber => Grade { amb: [0.091, 0.101, 0.156], low: [0.88, 0.92, 1.16], high: [1.06, 1.0, 0.92], sat: 1.08 },
        Biome::Stone => Grade { amb: [0.082, 0.106, 0.173], low: [0.82, 0.94, 1.24], high: [1.03, 1.0, 0.96], sat: 1.04 },
        Biome::Moss => Grade { amb: [0.065, 0.122, 0.127], low: [0.78, 1.06, 1.02], high: [1.03, 1.04, 0.88], sat: 1.12 },
        Biome::Cistern => Grade { amb: [0.055, 0.118, 0.173], low: [0.7, 1.02, 1.24], high: [0.99, 1.02, 1.0], sat: 1.08 },
        Biome::Ember => Grade { amb: [0.146, 0.077, 0.091], low: [1.12, 0.84, 0.96], high: [1.09, 0.98, 0.86], sat: 1.14 },
        Biome::Bone => Grade { amb: [0.110, 0.101, 0.146], low: [0.96, 0.92, 1.14], high: [1.05, 1.02, 0.9], sat: 0.98 },
    }
}
/// Where several meet, so much of each.
pub fn mixed(m: &gem_core::place::Blend) -> Grade {
    let mut all = Biome::ALL.into_iter().filter(|b| m.share(*b) > 0.);
    let first = all.next().unwrap_or(Biome::Stone);
    let (mut g, mut sum) = (grade(first), m.share(first));
    for b in all { sum += m.share(b); g.toward(&grade(b), m.share(b) / sum); }
    g
}
/// Above ground what palette.txt says is nearly what one sees; only greens are a little fresher, for leaves have no row there yet
/// and came out olive. Under a roof the dark stays the biome's own.
pub fn above(b: Biome) -> Grade { Grade { low: [0.92, 1.03, 1.], high: [0.99, 1.03, 0.94], sat: 1.12, ..grade(b) } }
impl Grade {
    pub fn toward(&mut self, o: &Grade, k: f32) {
        for i in 0..3 {
            self.amb[i] += (o.amb[i] - self.amb[i]) * k;
            self.low[i] += (o.low[i] - self.low[i]) * k;
            self.high[i] += (o.high[i] - self.high[i]) * k;
        }
        self.sat += (o.sat - self.sat) * k;
    }
}
