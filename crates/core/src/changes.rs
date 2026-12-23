//! Bodies that do not stay as they were: slag that sets where it is wetted and runs again in a fire, crystal that grows plates
//! out of loose ether, what stands on roots and spreads by them, and what passes for a crate. Each is a row in `beings`, a
//! figure and an anatomy; what comes over it is one file here, and is asked for by the anatomy and never by the name. This
//! file only asks which of them it is to be.

pub(crate) mod briar;
mod cinder;
mod mimic;
mod prism;

use crate::ether::{Cut, figure};
use crate::map::MobKind;
use crate::rng::Rng;
use crate::state::*;
use gem_matter::anatomy;

/// What has become of one. A creature uses the lines that are its own; all of it goes into a save.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    /// Cinder: how much of it has set, 0 to 1.
    pub set: f32,
    /// Prism: when it may take in more, and when a noise may crack it again.
    pub grows_at: f32, pub cracks_at: f32,
    /// Briar: where a root is about to come up, and when.
    pub root: Option<(f32, f32)>, pub root_at: f32,
    /// It has taken root, and said so to the player; the cells it may ever have, and those that hang together with it.
    pub(crate) rooted: bool, pub(crate) told: bool, pub(crate) may: briar::Mat, pub(crate) mat: briar::Mat,
    /// Whoever it is, a root has hold of it.
    pub(crate) held: bool,
    /// Whom it last felt, and when; runners it has sent out, and when it may send another or mend a little more.
    pub(crate) felt: Option<(f32, f32)>, pub(crate) felt_at: f32, pub(crate) shoots: u32, pub(crate) runs_at: f32, pub(crate) mends_at: f32,
    /// Mimic: it has been seen for what it is.
    pub known: bool,
}
/// Those that are to be met with, one to a line.
const KINDS: &[MobKind] = &[
    MobKind::Briar,
];
/// There is nothing in it that burns.
pub(crate) fn fireproof(kind: MobKind) -> bool { let a = anatomy(figure(kind)); a.sets || a.plates }

impl World {
    /// Ten times a second for each that is alive. `cold`: something that freezes is by.
    pub(crate) fn change_step(&mut self, m: &mut Mob, cold: bool) {
        let a = anatomy(m.figure());
        if a.sets { self.cinder_step(m, cold); }
        if a.plates { self.prism_step(m); }
        if a.roots.is_some() { self.briar_step(m); }
    }
    /// Its turn to act. None: as any other would. Otherwise whether it has seen to itself.
    pub(crate) fn change_acts(&mut self, m: &mut Mob, d: f32, dir: f32, speed: f32) -> Option<bool> {
        let a = anatomy(m.figure());
        if a.roots.is_some() { return self.briar_acts(m, d, dir); }
        if a.shams.is_some() { return self.mimic_acts(m, d, dir, speed); }
        None
    }
    /// A noise reaches it. True: it has taken it in its own way.
    pub(crate) fn change_hears(&mut self, m: &mut Mob, n: &crate::sim::Noise, d: f32) -> bool {
        let a = anatomy(m.figure());
        // It has no ears.
        if a.roots.is_some() { return true; }
        a.plates && self.prism_hears(m, n, d) || a.shams.is_some() && self.mimic_hears(m, n, d)
    }
    /// A blow is about to land. True: whatever it is, it goes to pieces.
    pub(crate) fn change_struck(&mut self, m: &mut Mob, damage: i32, cut: &Cut) -> bool {
        let a = anatomy(m.figure());
        a.sets && self.cinder_struck(m, damage, cut) || a.plates && self.prism_struck(m, damage, cut)
    }
    /// A few of them, in rooms where nobody else out of the ordinary is. Dice of their own again.
    pub(crate) fn change_settle(&mut self, walk: &[u16], full: &mut Vec<usize>) {
        let d = self.depth as usize - 1;
        let mut rng = Rng::named(self.seed, &format!("changes{d}:{}", self.cycle));
        let mut kinds: Vec<MobKind> = KINDS.iter().copied().filter(|k| crate::beings::nature(*k).is_some_and(|n| n.most[d] > 0)).collect();
        for _ in 0..crate::tuning::changes::MOST[d] {
            if kinds.is_empty() || !rng.chance(crate::tuning::beings::TURNS_UP) { continue; }
            let k = rng.int(0, kinds.len() as i32 - 1) as usize;
            let kind = kinds.swap_remove(k);
            self.being_put_down(kind, walk, &mut rng, full);
        }
    }
}
