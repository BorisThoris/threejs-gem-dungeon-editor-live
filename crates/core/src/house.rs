//! A house in the old village that is whoever's goes down. Nobody builds at it by hand and nothing is paid for it: it is a
//! ruin, and stands up again as more has been seen of what one stuff does to another. What it still wants can be seen in it: a fire basket
//! without coals, a shelf with nothing on it. On its walls stands one thing for each deed. All of it
//! follows from the machine's records and is never written down a second time, and none of it does anything below.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Deed;
use crate::land::Spot;
use crate::map::*;
use crate::state::*;
use gem_matter::{Figure, V};

/// Its walls: x, y, width, depth. And its door, in the south one.
pub const HOUSE: (i32, i32, i32, i32) = (90, 76, 6, 5);
pub const DOOR: (i32, i32) = (93, 80);
/// So many meetings of two stuffs seen, and the walls are up; they are as high as they were; there is a roof on it.
pub const STANDS: [usize; 3] = [3, 9, 16];
/// How much stands on a whole shelf, half of it on either board, as it is drawn.
const ON_SHELF: usize = 12;
/// `n` of a fire basket that nobody has put coals in.
const EMPTY: i32 = 1;
pub fn no_coals(t: &Thing) -> bool { t.kind == ThingKind::Brazier && t.n == EMPTY }

/// What there is to show for everything that was ever done.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shown { /// Rows of `MEETINGS` that somebody has seen come true.
    pub meetings: usize, pub deeds: Vec<Deed> }
crate::pack::pack!(Shown { meetings, deeds });
impl Shown {
    pub fn of(r: &Records) -> Shown { Shown { meetings: r.learnt.met.len(), deeds: r.deeds.clone() } }
    /// What stands on the shelf: one thing for each meeting seen since there was a wall to put it up on.
    pub fn on_shelf(&self) -> usize { self.meetings.saturating_sub(STANDS[0]).smaller(ON_SHELF) }
    /// How far the house has come, 0 to 3.
    pub fn stage(&self) -> usize { STANDS.iter().filter(|n| self.meetings >= **n).count() }
}
/// What stands there for a deed: something a hand could have carried up.
pub fn keepsake(d: Deed) -> Figure {
    use Deed::*;
    match d {
        Escape => Figure::Key, Haul => Figure::Gem, Routed => Figure::RCut, Wirework => Figure::Snare, NotToday => Figure::RChit, Reclaimed => Figure::Charges, ShutOut => Figure::RHook, DarkRunner => Figure::RGlove,
        Unspent => Figure::Potion1, EveryDelver => Figure::RFlint, ThroughWall => Figure::Scroll, Bombed => Figure::Bomb, LastBreath => Figure::Rattle, Spiked => Figure::DartBolt, Slipped => Figure::RCant,
        EveryDraught => Figure::Potion3, Crowned => Figure::Ward,
        Unscathed => Figure::Bones0, ThreeWays => Figure::Potion2, Conductor => Figure::Oil, Doused => Figure::TorchStub, Assayer => Figure::Potion0,
    }
}
/// How big one is there, beside what it was below: what lies about down there is made to be seen from across a room.
pub const SMALL: f32 = 0.34;
/// So many stand side by side on a ledge.
pub const ABREAST: usize = 3;
/// Where the `n`th ledge hangs, and which way it faces: along the wall across from the door, over the bed, over the table and
/// beside the shelf.
pub fn ledge(n: usize) -> (f32, f32, f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let ((x0, y0, w, deep), n) = (HOUSE, n as f32);
    let (x0, y0, far, low) = (x0 as f32, y0 as f32, (x0 + w) as f32 - 1.02, (y0 + deep) as f32 - 1.02);
    if n < 4. { (x0 + 1.5 + n, y0 + 1.02, FRAC_PI_2) } else if n < 6. { (far, y0 + 1.6 + (n - 4.), PI) } else if n < 7. { (x0 + 4.5, low, -FRAC_PI_2) } else { (x0 + 1.02, y0 + 2.5, 0.) }
}
/// Where the `k`th stands.
pub fn stands(k: usize) -> (f32, f32, f32) {
    let (x, y, face) = ledge(k / ABREAST);
    let (out, along) = ((face.cosine(), face.sine()), ((k % ABREAST) as f32 - 1.) * 0.3);
    (x + out.0 * 0.11 - out.1 * along, y + out.1 * 0.11 + out.0 * along, face)
}

/// The lamplighter's: its walls, its door, which is on the path through the village (south of it the terrace stands), the gap in its west wall, and the fire indoors.
pub const LODGE: (i32, i32, i32, i32) = (79, 70, 6, 6);
pub const LODGE_DOOR: (i32, i32) = (84, 73);
pub const WINDOW: (i32, i32) = (79, 72);
pub const HEARTH: (f32, f32) = (81.5, 72.5);

impl Floor {
    /// Four walls and a roof on them, as high as a room below. Its door is open to the weather.
    fn roofed(&mut self, (x0, y0, w, h): (i32, i32, i32, i32), door: (i32, i32)) -> f32 {
        let floor = self.ground[(door.1 * self.w + door.0) as usize];
        for y in y0..y0 + h { for x in x0..x0 + w {
            let g = self.ground[(y * self.w + x) as usize];
            let side = x == x0 || x == x0 + w - 1 || y == y0 || y == y0 + h - 1;
            if side && (x, y) != door { self.wall(x, y, g.smaller(floor) - 0.25, floor + 2.8, Biome::Timber); } else { self.plot(x, y, Spot::Village, g, floor + 2.5); }
        } }
        floor
    }
    /// Where one of the people lives. The light in the window is the fire's, so it is dark when that is out.
    pub(crate) fn raise_lodge(&mut self) {
        let floor = self.roofed(LODGE, LODGE_DOOR);
        // Level the sill with the room where the street allows it. On a steep
        // approach keep the intermediate step already graded by land::settle.
        let door = (LODGE_DOOR.1 * self.w + LODGE_DOOR.0) as usize;
        let (room, street) = (self.ground[door - 1], self.ground[door + 1]);
        if (room - street).abs() <= crate::heights::CLIMB { self.ground[door] = room; }
        // The street may fall away from the hearth. Lower the sill with it, leaving the room dry.
        let street = self.ground[(WINDOW.1 * self.w + WINDOW.0 - 4) as usize];
        let sill = (0.8 - (room - street).larger(0.) * 0.5).clamp(0.25, 0.8);
        self.plot(WINDOW.0, WINDOW.1, Spot::Village, room + sill, floor + 2.);
        // Light goes through it, and nobody.
        self.flags[(WINDOW.1 * self.w + WINDOW.0) as usize] = SOLID;
        // He keeps what grows from standing in the light.
        let before = (WINDOW.0 as f32, WINDOW.1 as f32 + 0.5);
        for t in &mut self.things { if t.kind == ThingKind::Bush && t.x < before.0 && (t.x - before.0).hypotenuse(t.y - before.1) < 4. { t.gone = true; } }
        let room = Spot::Village as usize;
        self.add_thing(ThingKind::Brazier, HEARTH.0, HEARTH.1, room);
        self.add_thing(ThingKind::Bed, 83.55, 72.1, room).face = std::f32::consts::FRAC_PI_2;
        self.add_thing(ThingKind::Table, 80.5, 74.5, room);
        self.add_thing(ThingKind::Shelf, 82.5, 71.02, room).face = std::f32::consts::FRAC_PI_2;
    }
    pub(crate) fn raise_house(&mut self, s: &Shown) {
        let (x0, y0, w, h) = HOUSE;
        let stage = s.stage();
        if stage > 0 {
            if stage > 2 { self.roofed(HOUSE, DOOR); } else {
                let at = |x: i32, y: i32| (y * crate::land::W + x) as usize;
                let floor = self.ground[at(DOOR.0, DOOR.1)];
                // One stretch is whole from the first: the shelf hangs on it.
                let holds = |x: i32, y: i32| x == x0 && y <= y0 + 2;
                for y in y0..y0 + h { for x in x0..x0 + w {
                    let side = x == x0 || x == x0 + w - 1 || y == y0 || y == y0 + h - 1;
                    if side && (x, y) != DOOR { self.wall(x, y, self.ground[at(x, y)].smaller(floor) - 0.25, floor + if holds(x, y) { 2.8 } else { [0., 1.4, 2.8][stage] }, Biome::Timber); }
                } }
            }
            let room = Spot::Village as usize;
            if stage > 1 { self.add_thing(ThingKind::Table, x0 as f32 + 4.5, y0 as f32 + 3.5, room); }
        }
        let room = Spot::Village as usize;
        let t = self.add_thing(ThingKind::Brazier, x0 as f32 + 1.5, y0 as f32 + 3.5, room);
        (t.on, t.n) = (stage > 0, if stage > 0 { 0 } else { EMPTY });
        if stage > 0 { self.add_thing(ThingKind::Shelf, x0 as f32 + 1.02, y0 as f32 + 1.5, room).face = 0.; }
        if stage < 2 { return; }
        self.add_thing(ThingKind::Bed, x0 as f32 + 4.55, y0 as f32 + 2., room).face = std::f32::consts::FRAC_PI_2;
        // Before there is a whole wall to put them up on they are not seen, and no ledge is put up for nothing.
        for (k, d) in Deed::ALL.iter().enumerate().filter(|(_, d)| s.deeds.contains(d)) {
            let n = (k / ABREAST) as i32;
            if !self.things.iter().any(|t| t.kind == ThingKind::Ledge && t.n == n) {
                let (x, y, face) = ledge(n as usize);
                let t = self.add_thing(ThingKind::Ledge, x, y, room);
                (t.n, t.face) = (n, face);
            }
            let (x, y, face) = stands(k);
            let t = self.add_thing(ThingKind::Keepsake, x, y, room);
            (t.n, t.face) = (*d as i32, face);
        }
    }
    /// How far off the floor a keepsake is: on its ledge, or under where that was.
    pub fn keepsake_lies(&self, t: &Thing) -> f32 {
        let n = t.n / ABREAST as i32;
        if self.things.iter().any(|l| l.kind == ThingKind::Ledge && l.n == n && !l.gone) { gem_matter::props::LEDGE } else { 0.02 }
    }
}

/// Whether it stands in the house.
fn at_home(t: &Thing) -> bool { let (x0, y0, w, h) = HOUSE; t.x > x0 as f32 && t.x < (x0 + w) as f32 && t.y > y0 as f32 && t.y < (y0 + h) as f32 }

impl World {
    /// Takes off the shelf what nobody has put there yet.
    pub(crate) fn house_wants(&mut self) {
        let there = self.shown.on_shelf();
        if there >= ON_SHELF { return; }
        let Some(i) = self.floor.things.iter().position(|t| t.kind == ThingKind::Shelf && at_home(t)) else { return };
        let mut p = self.unprop(i);
        let mut parts = vec![];
        gem_matter::pose(Figure::Shelf, gem_matter::Act::Idle, 0., &mut parts);
        for (k, s) in gem_matter::plan(Figure::Shelf).slots.iter().enumerate() {
            let V(_, along, z) = parts[s.part as usize].put(s.at);
            // The boards and what holds them up stay. The lower one is filled first.
            let lower = z > 0.918 && z < 1.21;
            if !lower && z <= 1.438 { continue; }
            let n = ((along + 0.36) / 0.13).round().clamp(0., 5.) as usize;
            if (if lower { n } else { n + ON_SHELF / 2 }) >= there { p.body.drop(s, k); }
        }
        p.body.rev += 1;
        self.props.push(p);
    }
    /// What the house wants, said of the thing that is empty for the want of it.
    pub(crate) fn house_says(&self, t: &Thing) -> Option<&'static str> {
        if self.depth != 0 || !at_home(t) { return None; }
        match t.kind {
            ThingKind::Brazier if no_coals(t) => Some("A fire basket, and no coals in it. They come of seeing what one stuff does to another"),
            ThingKind::Shelf if self.shown.on_shelf() == 0 => Some("An empty shelf. It is for what you see come of two stuffs that meet"),
            ThingKind::Shelf if self.shown.on_shelf() < ON_SHELF => Some("One of these for each time you saw what two stuffs do to each other. There is room for more"),
            ThingKind::Shelf if self.shown.stage() < STANDS.len() => Some("The shelf is full. It wants a roof over it, and that is one more such thing away"),
            _ => None,
        }
    }
}
