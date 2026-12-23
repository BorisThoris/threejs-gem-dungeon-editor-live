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
/// What hangs there for a deed.
pub fn keepsake(d: Deed) -> Figure {
    use Deed::*;
    match d {
        Escape => Figure::Key, Haul => Figure::Gem, Routed => Figure::Spikes, Wirework => Figure::Snare, NotToday => Figure::RChit, Reclaimed => Figure::Urn, ShutOut => Figure::Grate, DarkRunner => Figure::RHood,
        Unspent => Figure::Potion1, EveryDelver => Figure::RTally, ThroughWall => Figure::Rubble1, Bombed => Figure::Bomb, LastBreath => Figure::Rattle, Spiked => Figure::DartBolt, Slipped => Figure::RCant,
        EveryDraught => Figure::Potion3, Crowned => Figure::WAxe,
    }
}
/// Where the `k`th hangs: in two rows on the wall across from the door, and how high.
pub fn peg(k: usize) -> (f32, f32, f32) { (HOUSE.0 as f32 + 1.3 + (k % 9) as f32 * 0.425, HOUSE.1 as f32 + 1.18, if k < 9 { 1.35 } else { 0.75 }) }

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
        // A deed is a deed, roof or none. Before there is a wall to hang them on they are not seen.
        if stage > 0 { for (k, d) in Deed::ALL.iter().enumerate().filter(|(_, d)| s.deeds.contains(d)) {
            let (x, y, _) = peg(k);
            let t = self.add_thing(ThingKind::Keepsake, x, y, Spot::Village as usize);
            (t.n, t.face) = (*d as i32, std::f32::consts::FRAC_PI_2);
        } }
    }
}
