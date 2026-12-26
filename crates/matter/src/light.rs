//! What light a stuff gives, and of what colour. There are three ways to give any: to burn with a flame, to be hot, and to shine
//! cold. A flame and a hot thing have the colour of their warmth, whatever they are made of, but for what salts are in it; what
//! shines cold has its own. How far light goes is not said here, nor who is seen by it.

use crate::same::Same;
use crate::same::Alike;
use crate::{Figure, Stuff, plan};
use std::sync::OnceLock;

/// A colour in linear light, with its strongest part 1.
pub type Hue = [f32; 3];
pub fn hue(rgb: [u8; 3]) -> Hue { let c = rgb.map(|c| (c as f32 / 255.).power_of(2.2)); let top = c.iter().fold(1e-6f32, |a, b| a.larger(*b)); c.map(|c| c / top) }

/// The colour of whatever is so many degrees hot: dull red at 760, embers at 900, a camp fire at 1100, a clean lamp at 1400.
pub fn hot(degrees: f32) -> Hue { let g = ((degrees - 480.) / 1400.).clamp(0., 1.); [1., g, 0.012 + 0.75 * g * g] }
/// How bright a flame as large as a torch's is, when it is so hot.
pub fn bright(degrees: f32) -> f32 { degrees / 216. }
/// Below this a flame is no more to be seen: what goes up from it is smoke.
pub const DARK: f32 = 700.;

/// How a stuff burns: how hot its flame is in degrees, with no more air than it can hardly live on and with all it can use, and what
/// its salts take from the colour of that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flame { pub low: f32, pub high: f32, pub salts: Hue }
impl Flame {
    /// So hot, with so much of the air it could use, 0 to 1.
    pub fn with(&self, air: f32) -> f32 { self.low + (self.high - self.low) * air.clamp(0., 1.) }
    /// The light of so hot a flame of it, in linear light.
    pub fn rgb(&self, degrees: f32) -> Hue { let h = hot(degrees); std::array::from_fn(|i| h[i] * self.salts[i]) }
    /// What a flame that breaks out so hot looks like where it is still `k` of the way above `DARK`: thick at the root and pale. What
    /// is thin has let its blue go first, then its green.
    pub fn body(&self, start: f32, k: f32) -> Hue {
        let c = self.rgb(DARK + (start - DARK) * k);
        [c[0] * (0.34 + 0.75 * k), c[1].power_of(1.95 - 0.8 * k) * (0.1 + 0.95 * k.power_of(1.5)), c[2].power_of(1.9 - 0.9 * k) * 0.75 * k.raised(4)].map(|c| c.clamp(0., 1.))
    }
    /// How hot it breaks out: what a flame is said to burn at is the middle of what it goes through.
    pub fn root(&self, air: f32) -> f32 { DARK + (self.with(air) - DARK) * 1.55 }
}
/// None for what never burns.
pub fn flame(s: Stuff) -> Option<Flame> {
    let f = |low, high| Some(Flame { low, high, salts: [1.; 3] });
    match s {
        // It only smokes where it lies; on a wick, behind glass, nothing burns whiter.
        Stuff::Oil => f(1040., 1404.),
        Stuff::Tallow => f(1010., 1350.),
        Stuff::Sap => f(1020., 1264.),
        Stuff::Venom => Some(Flame { low: 1000., high: 1250., salts: [0.42, 1.64, 1.3] }),
        // What burns the better for being dry and thin burns the hotter for it.
        _ => { let t = s.row().tinder; if t > 0. { f(960. + 80. * t, 1090. + 90. * t) } else { None } }
    }
}

/// How a stuff burns on a wick behind glass, against lamp oil, which is 1 throughout and leaves the glass clean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wick {
    /// How far its light goes, and how long the same measure of it lasts.
    pub far: f32, pub lasts: f32,
    /// The smoke it gives, where a burning tile gives 1.
    pub soots: f32,
    /// In linear light, the strongest part 1, but for what soot takes away.
    pub rgb: Hue,
}
/// None for what no wick draws up, or does not burn there.
pub fn wick(s: Stuff) -> Option<Wick> {
    // How far, how long, how dirty, and how much of the air it can use a wick brings to it.
    let (far, lasts, soots, air) = match s {
        Stuff::Oil => (1., 1., 0., 1.),
        // Kitchen fat: it burns low and brown, and hangs under the ceiling behind whoever carries it.
        Stuff::Tallow => (0.78, 1.15, 0.1, 0.3),
        Stuff::Venom => (0.85, 0.8, 0.03, 1.),
        // Resin: a bright yellow light, long, under a rope of black smoke.
        Stuff::Sap => (0.92, 1.5, 0.2, 1.),
        _ => return None,
    };
    let f = flame(s)?;
    // Soot takes light before it takes sight.
    Some(Wick { far, lasts, soots, rgb: f.rgb(f.with(air)).map(|c| c * (1. - 1.4 * soots)) })
}

/// The colour that the grains of a figure which shine have together: of those that are embers by their heat, of the others by
/// themselves. Black where none do.
pub fn shown(f: Figure) -> Hue {
    static ALL: [OnceLock<Hue>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut sum = [0f32; 3];
        for s in plan(f).slots.iter().filter(|s| s.glow > 0) {
            let k = (s.glow as f32 / 255.).raised(2);
            let c = if s.stuff == Stuff::Ember { hot(s.stuff.row().warmth.comes) } else { s.rgb.map(|c| (c as f32 / 255.).power_of(2.2)) };
            for i in 0..3 { sum[i] += c[i] * k; }
        }
        let top = sum.iter().fold(0f32, |a, b| a.larger(*b));
        if top > 0. { sum.map(|c| c / top) } else { sum }
    })
}

/// How far from their middle the grains of a figure that shine lie, as it stands. 0 where none do.
pub fn across(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        crate::pose(f, crate::Act::Idle, 0., &mut parts);
        let at: Vec<crate::V> = plan(f).slots.iter().filter(|s| s.glow > 0).map(|s| parts[s.part as usize].put(s.at)).collect();
        if at.is_empty() { return 0.; }
        let mid = at.iter().fold(crate::V::default(), |a, p| a + *p) * (1. / at.len() as f32);
        at.iter().map(|p| (*p - mid).len()).sum::<f32>() / at.len() as f32
    })
}

/// Where in a figure the embers lie that its flame stands on. The number of each and its place, as the figure stands. Empty where there are none.
pub fn bed(f: Figure) -> &'static [(usize, crate::V)] {
    static ALL: [OnceLock<Vec<(usize, crate::V)>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        crate::pose(f, crate::Act::Idle, 0., &mut parts);
        plan(f).slots.iter().enumerate().filter(|(_, s)| s.stuff == Stuff::Ember && !s.core && s.normal.2 > 0.2).map(|(i, s)| (i, parts[s.part as usize].put(s.at))).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotter_is_whiter_and_brighter() {
        for t in (600..1500).step_by(50) {
            let (a, b) = (hot(t as f32), hot(t as f32 + 50.));
            assert!(b[1] > a[1] && b[2] > a[2] && b[1] <= 1. && a[1] > a[2], "{t}: {a:?} {b:?}");
            assert!(bright(t as f32 + 50.) > bright(t as f32));
        }
        // What only glows is told from a flame by its red.
        let ember = Stuff::Ember.row().warmth.comes;
        for s in Stuff::ALL { if let Some(f) = flame(s) { assert!(f.low < f.high && hot(f.low)[1] > hot(ember)[1] + 0.03, "{s:?} {f:?}"); } }
    }
    #[test]
    fn whatever_takes_fire_has_a_flame() { for s in Stuff::ALL { assert_eq!(flame(s).is_some(), s.row().tinder > 0., "{s:?}"); } }
    #[test]
    fn whatever_runs_and_burns_burns_on_a_wick() {
        // The same cells hold heaps and liquids. A wick only draws up what runs.
        for s in Stuff::ALL { assert_eq!(wick(s).is_some(), crate::bank::runs(s) > 0. && s.row().flow.is_some_and(|f| f.fuel > 0.), "{s:?}"); }
        assert!(flame(Stuff::Coal).is_some() && wick(Stuff::Coal).is_none());
    }
    #[test]
    fn what_stands_alight_has_embers_to_stand_on() {
        for f in [Figure::Torch, Figure::Brazier] { assert!(bed(f).len() > 5 && bed(f).iter().all(|b| b.1.2 > 0.6), "{f:?} {:?}", bed(f)); }
        for f in [Figure::Wisp, Figure::Ward, Figure::Moth, Figure::Font, Figure::Sac, Figure::Glim, Figure::Warden] { let c = shown(f); if c[0] + c[1] + c[2] > 0. { println!("{f:?} {c:.2?}"); } }
    }
}
