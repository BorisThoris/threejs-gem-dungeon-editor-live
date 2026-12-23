//! A house in the old village that is whoever's goes down. Nobody builds at it by hand and nothing is paid for it: it is a
//! ruin, and stands up again as more is known of what the world is made of. On its wall hangs one thing for each deed. All of it
//! follows from the machine's records and is never written down a second time, and none of it does anything below.

use crate::data::Deed;
use crate::land::Spot;
use crate::map::*;
use crate::state::*;
use gem_matter::Figure;

/// Its walls: x, y, width, depth. And its door, in the south one.
pub const HOUSE: (i32, i32, i32, i32) = (90, 76, 6, 5);
pub const DOOR: (i32, i32) = (93, 80);
/// So many stuffs known, and the walls are up; they are as high as they were; there is a roof on it.
pub const STANDS: [usize; 3] = [4, 8, 12];

/// What there is to show for everything that was ever done.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shown { pub stuffs: usize, pub deeds: Vec<Deed> }
impl Shown {
    pub fn of(r: &Records) -> Shown { Shown { stuffs: r.learnt.stuffs.len(), deeds: r.deeds.clone() } }
    /// How far the house has come, 0 to 3.
    pub fn stage(&self) -> usize { STANDS.iter().filter(|n| self.stuffs >= **n).count() }
}
/// What hangs there for a deed: something a hand could have carried up.
pub fn keepsake(d: Deed) -> Figure {
    use Deed::*;
    match d {
        Escape => Figure::Key, Haul => Figure::Gem, Routed => Figure::RCut, Wirework => Figure::Snare, NotToday => Figure::RChit, Reclaimed => Figure::Charges, ShutOut => Figure::RRod, DarkRunner => Figure::RHood,
        Unspent => Figure::Potion1, EveryDelver => Figure::RTally, ThroughWall => Figure::Scroll, Bombed => Figure::Bomb, LastBreath => Figure::Rattle, Spiked => Figure::DartBolt, Slipped => Figure::RCant,
        EveryDraught => Figure::Potion3, Crowned => Figure::Ward,
        Unscathed => Figure::Bones0, ThreeWays => Figure::Potion2, Conductor => Figure::WPistol, Doused => Figure::TorchStub, Assayer => Figure::Potion0,
    }
}
/// Where the `k`th hangs, how high, and which way it faces: in two rows, on the wall across from the door, then on either side,
/// and the last of them by the door and over the table.
pub fn peg(k: usize) -> (f32, f32, f32, f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let ((x0, y0, w, deep), h) = (HOUSE, if k % 2 == 0 { 1.35 } else { 0.65 });
    match k / 2 {
        n @ 0..5 => (x0 as f32 + 1.4 + n as f32 * 0.8, y0 as f32 + 1.18, h, FRAC_PI_2),
        n @ 5..7 => ((x0 + w) as f32 - 1.18, y0 as f32 + 1.8 + (n - 5) as f32 * 0.7, h, PI),
        n @ 7..9 => (x0 as f32 + 1.18, y0 as f32 + 1.8 + (n - 7) as f32 * 0.7, h, 0.),
        9 => (x0 as f32 + 2.4, (y0 + deep) as f32 - 1.18, h, -FRAC_PI_2),
        // Nothing hangs lower here: the table is in the way.
        _ if k == 20 => ((x0 + w) as f32 - 1.18, y0 as f32 + 3.2, 1.35, PI),
        _ => (x0 as f32 + 4.35, (y0 + deep) as f32 - 1.18, 1.35, -FRAC_PI_2),
    }
}

impl Floor {
    pub(crate) fn raise_house(&mut self, s: &Shown) {
        let (x0, y0, w, h) = HOUSE;
        let stage = s.stage();
        if stage > 0 {
            let top = [0., 1.4, 2.8, 2.8][stage];
            let at = |x: i32, y: i32| (y * W + x) as usize;
            const W: i32 = crate::land::W;
            let floor = self.ground[at(DOOR.0, DOOR.1)];
            for y in y0..y0 + h { for x in x0..x0 + w {
                let i = at(x, y);
                let side = x == x0 || x == x0 + w - 1 || y == y0 || y == y0 + h - 1;
                if side && (x, y) != DOOR { self.wall(x, y, self.ground[i].min(floor) - 0.25, floor + top); }
                else if stage > 2 { let g = self.ground[i]; self.plot(x, y, Spot::Village, g, floor + 2.5); }
            } }
            let room = Spot::Village as usize;
            self.add_thing(ThingKind::Brazier, x0 as f32 + 1.5, y0 as f32 + 3.5, room).on = true;
            if stage > 1 { self.add_thing(ThingKind::Table, x0 as f32 + 4.5, y0 as f32 + 3.5, room); }
        }
        // Before there is a whole wall to hang them on they are not seen.
        if stage > 1 { for (k, d) in Deed::ALL.iter().enumerate().filter(|(_, d)| s.deeds.contains(d)) {
            let (x, y, _, face) = peg(k);
            let t = self.add_thing(ThingKind::Keepsake, x, y, Spot::Village as usize);
            (t.n, t.face) = (*d as i32, face);
        } }
    }
}
