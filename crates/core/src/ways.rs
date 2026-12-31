//! The ways between the place above and what is under it. Each comes out somewhere of its own, so which one somebody takes is a
//! choice of how to begin; and a stair one came down by is there to be gone up again.
//!
//! Only a run that began above has an above to go back to (`Ways::above`): in any other there are no stairs up, and every floor is
//! what its seed always made of it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::{self, START, Spot, WAYS};
use crate::map::*;
use crate::state::*;
use crate::data::Delver;

/// Added to `Thing::n` of a stair that goes up; the rest of it is which of `land::WAYS` it comes out at.
pub const UP: i32 = 8;
/// How deep each way down leads: through the gate, by the cave, and down the shaft under the old cellar.
pub const DEEP: [u32; 3] = [1, 1, 2];
/// Tiles round the foot of a back stair where nothing that fights begins.
const LANDING: f32 = 5.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ways {
    /// There is an above.
    pub above: bool,
    /// The way last gone by, up or down; and how often somebody went down.
    pub by: u8, pub dives: u32,
    /// By bits: the cracked wall, the crates and the statue are out of the way, and stay out of it.
    pub open: u8,
    /// What is left stays as it is, and who goes down again is still on the same run: see `crate::stays`.
    pub stays: bool,
}
crate::pack::pack!(Ways { above, by, dives, open, stays });
impl Ways {
    pub(crate) fn sane(&self) -> bool { (self.by as usize) < WAYS.len() && self.open < 8 }
    pub(crate) fn to_text(self) -> String { if self.above { format!(" ways={},{},{}{}", self.by, self.dives, self.open, if self.stays { " stays=1" } else { "" }) } else { String::new() } }
    pub(crate) fn from_text(s: Option<&str>, stays: bool) -> Ways {
        let v: Vec<u32> = s.unwrap_or("").split(',').filter_map(|n| n.parse().ok()).collect();
        match v[..] { [by, dives, open] if (by as usize) < WAYS.len() => Ways { above: true, by: by as u8, dives, open: open as u8 & 7, stays }, _ => Ways::default() }
    }
}

/// The tiles that shut each way out of the yard.
fn shut() -> [[(i32, i32); 2]; 3] { let t = |p: (f32, f32)| (p.0 as i32, p.1 as i32); [land::CRACKED, land::STACKED.map(t), [t(land::STATUE); 2]] }

/// The foot of a stair: where it is in its wall, which way it lets out, and into which room.
#[derive(Clone, Copy)]
struct Foot { x: f32, y: f32, out: (f32, f32), room: usize }

impl Floor {
    /// A bare stretch of a room's wall for a stair to come out of, as far from the start as the room allows if `far`, else as near.
    /// Where there is no such stretch, a narrow one with things beside it will do.
    fn bare_wall(&self, room: usize, far: bool) -> Option<Foot> {
        let from = self.steps(self.start);
        let clear = |x: i32, y: i32| { let i = (y * self.w + x) as usize; self.room_at[i] == room as i16 && self.tiles[i] == Tile::Floor && self.flags[i] & SOLID == 0 };
        let r = &self.rooms[room];
        [true, false].into_iter().find_map(|wide| {
            let mut best: Option<(i32, Foot)> = None;
            for y in r.y.max(2)..(r.y + r.h).smaller(self.h - 2) { for x in r.x.max(2)..(r.x + r.w).smaller(self.w - 2) {
                let d = from[(y * self.w + x) as usize];
                if d == u16::MAX || !clear(x, y) { continue; }
                let d = if far { -(d as i32) } else { d as i32 };
                if best.is_some_and(|b| d >= b.0) { continue; }
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (things, doors) = if wide { (1.7, 2.6) } else { (1., 1.6) };
                if self.things.iter().any(|t| !t.gone && (t.x - cx).hypotenuse(t.y - cy) < things) || self.doors.iter().any(|d| d.tiles().any(|t| (t.0 as f32 + 0.5 - cx).hypotenuse(t.1 as f32 + 0.5 - cy) < doors)) { continue; }
                // Out of a wall in the north first: that is the one it is looked at from everywhere.
                let side = [(0, 1), (1, 0), (-1, 0), (0, -1)].into_iter().find(|&(ox, oy)| clear(x + ox, y + oy)
                    && (-1..=1).all(|k| !wide && k != 0 || self.tiles[((y - oy + k * ox) * self.w + x - ox + k * oy) as usize] == Tile::Wall && clear(x + k * oy, y + k * ox)));
                if let Some((ox, oy)) = side { best = Some((d, Foot { x: cx - ox as f32 * 0.48, y: cy - oy as f32 * 0.48, out: (ox as f32, oy as f32), room })); }
            } }
            best.map(|b| b.1)
        })
    }
    fn front_foot(&self) -> Option<Foot> {
        usize::try_from(self.room_of(self.start.0, self.start.1)).ok().and_then(|r| self.bare_wall(r, false))
    }

    /// The return stair is added during world setup, after the landing survey.
    pub(crate) fn front_stair_tile(&self) -> Option<(i32, i32)> {
        let placed = self.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == UP && !t.gone);
        let (x, y) = if let Some(t) = placed { (t.x, t.y) } else { let f = self.front_foot()?; (f.x, f.y) };
        Some((x.floor() as i32, y.floor() as i32))
    }

    /// Lets the stair of a way out of a wall, and says where one stands at its foot and which way one looks there.
    fn cut_foot(&mut self, by: usize) -> Option<(f32, f32, f32)> {
        let Foot { x, y, out, room } = if by == 0 { self.front_foot() } else { self.back_room() }?;
        let t = self.add_thing(ThingKind::Stairs, x, y, room);
        (t.n, t.face) = (UP + by as i32, out.1.arctangent2(out.0));
        let face = t.face;
        self.lay_stair_lining();
        Some((x + out.0 * 1.48, y + out.1 * 1.48, face))
    }
    /// The same of the stair that is there. A way nobody has come by yet is let out of the wall now.
    pub(crate) fn foot_of_way(&mut self, by: usize) -> Option<(f32, f32, f32)> {
        let stair = self.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == UP + by as i32 && !t.gone);
        stair.map(|t| (t.x + t.face.cosine() * 1.48, t.y + t.face.sine() * 1.48, t.face)).or_else(|| self.cut_foot(by))
    }
    /// The room somebody comes into who did not come by the front: an ordinary one, well away from the start and from whatever
    /// waits on this floor, with a wall to come out of.
    fn back_room(&self) -> Option<Foot> {
        let from = self.steps(self.start);
        let off = |s: &Spawn, f: &Foot| (s.x - f.x).hypotenuse(s.y - f.y);
        self.rooms.iter().filter(|r| r.kind == RoomKind::Normal).filter_map(|r| {
            let f = self.bare_wall(r.id, true)?;
            // Rather a room that nobody is in.
            let held = self.spawns.iter().any(|s| s.room == r.id && s.kind != MobKind::Moth);
            let warden = self.spawns.iter().filter(|s| s.kind == MobKind::Warden).map(|s| off(s, &f)).fold(20., Alike::smaller);
            let score = from[self.idx(f.x + f.out.0 * 0.5, f.y + f.out.1 * 0.5)].min(60) as f32 + 2. * warden - 40. * held as u8 as f32 - 200. * (warden < 15.) as u8 as f32;
            Some((score, f))
        }).max_by(|a, b| a.0.against(&b.0).then(b.1.room.cmp(&a.1.room))).map(|b| b.1)
    }
}

impl Ways {
    /// The foot of the stair somebody came by, on the floor where it comes out.
    pub(crate) fn comes_out(self, depth: u32, f: &mut Floor) {
        let by = self.by as usize;
        if !self.above || DEEP[by] != depth { return; }
        if let Some((x, y, _)) = f.cut_foot(by) && by > 0 { f.start = (x, y); }
    }
}

impl World {
    /// In the yard, about to begin.
    pub fn above(seed: u32, delver: Delver) -> World { World::above_with(seed, delver, 0) }
    /// The same, with these ways out of it open from another time.
    pub fn above_with(seed: u32, delver: Delver, open: u8) -> World { World::above_knowing(seed, delver, open, None) }
    /// The same for somebody who has found odd places before: see `crate::odd`.
    pub fn above_knowing(seed: u32, delver: Delver, open: u8, known: Option<crate::odd::Known>) -> World { World::raised(seed, delver, open, known, Default::default(), Default::default()) }
    /// The same, in a place that has seen something already, with this to show for it.
    pub fn above_as(seed: u32, delver: Delver, open: u8, home: crate::home::Home, shown: crate::house::Shown) -> World { World::raised(seed, delver, open, None, home, shown) }
    /// All of these.
    pub(crate) fn raised(seed: u32, delver: Delver, open: u8, known: Option<crate::odd::Known>, home: crate::home::Home, shown: crate::house::Shown) -> World {
        let mut w = World::arriving(seed, delver, Floor::land(seed));
        w.odds = crate::odd::Odds::begun(seed, known);
        w.depth = 0;
        w.ways = Ways { above: true, open: open & 7, ..Default::default() };
        (w.home, w.shown) = (home, shown);
        w.home.lockers.forgets_outfits();
        let f = std::mem::replace(&mut w.floor, blank(0, 0, 1, 1, vec![]));
        w.open(f);
        w
    }
    /// A floor as it is for somebody who comes by the way they came.
    pub(crate) fn cut_ways(&self, mut f: Floor) -> Floor {
        let Ways { above, by, open, dives, stays: _ } = self.ways;
        if !above { return f; }
        let by = by as usize;
        if self.depth == 0 {
            for (k, tiles) in shut().iter().enumerate().filter(|(k, _)| open >> k & 1 == 1) { for &(x, y) in tiles {
                let i = (y * f.w + x) as usize;
                f.things.iter_mut().filter(|t| (t.x as i32, t.y as i32) == (x, y)).for_each(|t| t.gone = true);
                f.flags[i] = 0;
                if k == 0 { (f.tiles[i], f.room_at[i], f.ceil[i], f.ground[i]) = (Tile::Floor, Spot::Yard as i16, land::SKY, land::YARD_H); }
            } }
            f.raise_lodge();
            f.raise_house(&self.shown);
            f.hang_hooks(&self.home.gone);
            if self.home.road {
                crate::worksite::lay(&mut f);
                crate::west::lay(&mut f);
                crate::prospect::lay(&mut f);
            }
            if f.is_country() && self.east_surveyed() { f.lay_cave_return(); }
            f.start = if dives == 0 { START } else { land::ways(f.seed)[by] };
            return f;
        }
        self.ways.comes_out(self.depth, &mut f);
        f
    }
    /// Whoever comes in by a back way finds nobody standing at the foot of the stair.
    pub(crate) fn clear_landing(&mut self) {
        if !self.ways.above || self.ways.by == 0 || self.depth == 0 || DEEP[self.ways.by as usize] != self.depth { return; }
        let (x, y) = self.floor.start;
        self.mobs.retain(|m| m.kind == MobKind::Warden || !m.fightable() || (m.x - x).hypotenuse(m.y - y) > LANDING);
    }
    /// Which ways out of the yard have been opened, to be open from now on.
    pub(crate) fn note_open(&mut self) {
        // The lab has other open places than the one the ways are in.
        if self.floor.w != land::W || self.floor.h != land::H { return; }
        let was = self.ways.open;
        for (k, tiles) in shut().iter().enumerate() {
            if tiles.iter().any(|&(x, y)| { let i = (y * self.floor.w + x) as usize; self.floor.tiles[i].open() && self.floor.flags[i] & SOLID == 0 }) { self.ways.open |= 1 << k; }
        }
        if self.ways.open != was { self.write_checkpoint(); }
    }
    /// Begin the descent with the delver's loadout and whatever they have prepared for it in the yard.
    /// It is the same lantern and the same blades, so what was done to those up here stays done. Nobody goes down with worse than new.
    pub(crate) fn carried(&self) -> Player {
        let mut p = World::arriving(self.seed, self.delver, blank(0, 0, 1, 1, vec![])).player;
        let had = &self.player;
        if self.ways.dives == 0 { p.outfit(had.arms.kit); p.loot = had.loot.clone(); p.weapons.clone_from(&had.weapons); p.weapons.retain(|w| *w != crate::data::Weapon::Found); p.craft.spell = had.craft.spell; p.arms.conserve = had.arms.conserve; p.arms.head = had.arms.head; }
        // The locker is a place to prepare the next loadout. Bring the gear chosen at the gate.
        let packed = self.home.lockers.opened() || self.satchel_left().is_some() || self.ways.dives == 0 && had.has_loadout();
        if packed {
            p.weapons.clone_from(&had.weapons);
            p.weapon = had.weapon;
            p.wield = had.wield.clone();
            p.loot = had.loot.clone();
            p.gear = had.gear.clone();
            p.gear.irons.held = None;
            p.arms.lining = had.arms.lining;
        }
        // In a funded yard the items made or collected above are supplies for the next trip.
        // Replacing the whole satchel also keeps empty belt slots and leaves spent supplies spent.
        if packed || self.village_jobs_here() {
            (p.items, p.gaps, p.slots) = (had.items.clone(), had.gaps, had.slots);
        }
        // The weapon one begins with may lie in the yard. Then in hand is what was in hand up there, and nothing if that was nothing.
        if !p.weapon_selection_sane() { (p.weapon, p.wield) = (had.weapon, had.wield.clone()); }
        p.holds_only_own();
        // A coat fitted in the yard goes with its wearer. The Bearer's original plates were given at the counter.
        use crate::arsenal::outfit::{KILN, MIRROR, QUILT, QUIET_WATCH, REED, ROOT, WATCH};
        if matches!(had.arms.lining, QUIET_WATCH | REED | ROOT) || matches!(had.arms.lining, KILN | MIRROR | QUILT | WATCH) && self.village_jobs_here()
            || self.ways.dives == 0 && had.arms.kit == 25 {
            p.gear.plates = had.gear.plates.clone();
            p.arms.lining = had.arms.lining;
        }
        if p.arms.kit != 21 { p.gear.cracked &= had.gear.cracked; }
        if !matches!(p.arms.kit, 26 | 27 | 29) { p.oil = p.oil.larger(had.oil); }
        for w in p.weapons.iter().map(|w| *w as usize) {
            let (new, own) = (&mut p.gear.bound.edges[w], had.gear.bound.edges[w]);
            if own.is_some_and(|o| new.is_none_or(|n| o.left >= n.left)) { *new = own; }
        }
        p
    }
    /// Walking onto the sill at the foot of the gatehouse flight takes the same way as using its stair.
    pub(crate) fn walks_down_gate(&mut self) {
        let p = &self.player;
        if self.depth != 0 || self.breaks() || !self.ways.above || p.y >= p.py || p.vz != 0. { return; }
        let i = self.floor.idx(p.x, p.y);
        if self.floor.room_at[i] != Spot::Gate as i16 || self.floor.steps_in(i).is_none() { return; }
        if self.floor.things.iter().any(|t| t.kind == ThingKind::Stairs && t.n == 0 && !t.gone
            && (t.x - p.x).abs() <= 0.6 && (0. ..=0.46).contains(&(p.y - t.y))) { self.go_under(0); }
    }

    /// The main gate of a connected run is crossed on foot.
    pub(crate) fn yard_stair(&mut self, by: usize) {
        if self.breaks() && by == 0 {
            let from = self.floor.place;
            let to = crate::places::PlaceId::of(1, self.cycle);
            if self.links().joins(from, to) { self.say("Walk down into the shaft."); }
            else { self.say("The stair has no opening below."); }
        } else { self.go_under(by); }
    }

    /// Down from above. The first time it is the run that was begun; after that, another one, from the beginning, unless what was
    /// left down there stays: then it is the same run, with all one has.
    pub(crate) fn go_under(&mut self, by: usize) {
        if !self.party_leaves() { return; }
        self.note_open();
        let by = by.smaller(WAYS.len() - 1);
        // What is awake under the yard is the same run, as is what stays.
        let stays = self.ways.stays || self.links().awake().any(|p| p == crate::places::PlaceId::of(DEEP[by], self.cycle));
        let (again, seed) = (self.ways.dives > 0, if stays { self.seed } else { self.seed_under() });
        if again && !stays {
            self.notes_outfits();
            let fresh = World::arriving(seed, self.delver, blank(0, 0, 1, 1, vec![]));
            (self.seed, self.cycle, self.stats, self.lore) = (seed, 0, fresh.stats, fresh.lore);
            self.sim.lore_seed = seed;
            self.odds.again(seed);
        }
        if !again || !stays { let mut gems = 0;
        self.each(|w| { w.player = w.carried(); gems += w.player.gems; });
        self.player.gems = gems; }
        if self.home.lockers.has_packed_stock() { self.each(World::load_packed_stock); }
        self.home_left();
        (self.ways.by, self.ways.dives) = (by as u8, self.ways.dives + 1);
        if self.is_above() && self.keeps_place(0) { self.star_cools_when_left(); }
        self.sky.goes_on();
        self.emit(Ev::Descend, self.player.x, self.player.y, 0.);
        self.enter(DEEP[by]);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }
    /// The seed of what is under the yard the next time somebody goes down.
    pub(crate) fn seed_under(&self) -> u32 { if self.ways.dives > 0 && !self.ways.stays { self.seed.wrapping_mul(1664525).wrapping_add(1013904223 + self.ways.dives) } else { self.seed } }
    /// Down through the gate, from wherever one is.
    pub fn lab_under(&mut self) { self.go_under(0); }
    /// The same by any of the ways.
    pub fn lab_under_by(&mut self, by: usize) { self.go_under(by); }
    /// Up by the way one came, from wherever one is.
    pub fn lab_up(&mut self) { self.go_up(UP + self.ways.by as i32); }
    /// Up into the open, by the stair with this number.
    pub(crate) fn go_up(&mut self, n: i32) {
        if !self.party_leaves() { return; }
        self.home_hears(crate::home::Fate::Back, None);
        self.ways.by = (n - UP).clamp(0, WAYS.len() as i32 - 1) as u8;
        self.emit(Ev::Descend, self.player.x, self.player.y, self.depth as f32);
        self.enter(0);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Weapon, data::Delver};

    /// Whoever leaves a weapon in the yard goes down without it, by the stair as well as through the shaft, and takes up the run there again.
    #[test]
    fn a_weapon_left_in_the_yard_is_in_no_hand_below() {
        for left in [&[Weapon::Sword][..], &[Weapon::Sword, Weapon::Pistol]] {
            let mut w = World::above(3, Delver::ALL[0]);
            for a in left {
                if !w.player.weapon_selection_sane() || w.player.weapon != *a { assert_eq!(w.equip(*a), ""); }
                for _ in 0..60 { w.step(&crate::Input::default()); }
                assert_eq!(w.throw_held_arm(), "", "{a:?}");
            }
            w.lab_under();
            let p = &w.player;
            assert!(p.weapon_selection_sane() && p.wield_sane() && p.loadout_sane(), "{:?} in hand, of {:?}", p.weapon, p.weapons);
            assert!(left.iter().all(|a| !p.weapons.contains(a)));
            assert_eq!(w.audit(), Ok(()));
            let again = World::resume(w.checkpoint()).expect("the floor from its first step");
            assert!(again.player.weapon_selection_sane());
            let again = World::resume(&w.save_exact()).expect("the run as it was left");
            assert_eq!(w.save_differs(&again), None);
        }
    }

    /// The same for everybody of a party: whoever left theirs goes down without it, whoever did not has it in hand, and the party that is read back
    /// is the one that was written.
    #[test]
    fn a_weapon_a_guest_left_in_the_yard_is_in_none_of_their_hands_below() {
        for off in [vec![0], vec![1], vec![0, 1]] {
            let mut w = World::above(3, Delver::ALL[0]);
            assert!(w.joins_courtyard(1, Delver::ALL[0]));
            for &k in &off {
                w.by(k, |w| assert_eq!(w.equip(Weapon::Sword), "", "{k} takes it in hand"));
                for _ in 0..60 { w.step_party(&[crate::Input::default(); 2]); }
                w.by(k, |w| assert_eq!(w.throw_held_arm(), "", "{k} throws it down"));
            }
            w.lab_under();
            let fair = |w: &World, what: &str| for k in 0..2 {
                let p = w.seat(k);
                assert!(p.weapon_selection_sane() && p.wield_sane() && p.loadout_sane(), "{off:?}, {what}: {k} has {:?} in hand, of {:?}", p.weapon, p.weapons);
                assert_eq!(p.weapons.contains(&Weapon::Sword), !off.contains(&k), "{off:?}, {what}: {k}");
            };
            fair(&w, "below");
            assert_eq!(w.audit(), Ok(()));
            fair(&World::party_unpack(&w.party_pack()).expect("the party for a guest"), "for a guest");
            fair(&World::party_again(&w.party_whole()).expect("the party as it was left"), "a save");
        }
    }

    /// A party whose seats hold what they do not own opens, whichever seat it is, and each of them has something of their own in hand.
    #[test]
    fn a_party_with_a_weapon_in_hand_that_is_not_its_own_opens() {
        for off in [vec![0], vec![1], vec![0, 1]] {
            let mut w = World::party(5, &[Delver::ALL[0]; 2]);
            for &k in &off {
                w.by(k, |w| {
                    w.player.weapons.retain(|a| *a != Weapon::Sword);
                    assert!(w.player.weapon == Weapon::Sword && !w.player.weapon_selection_sane());
                });
            }
            let back = World::party_unpack(&w.party_pack()).expect("the party opens");
            for k in 0..2 {
                let (p, had) = (back.seat(k), w.seat(k));
                assert_eq!((&p.weapons, p.weapon), (&had.weapons, if off.contains(&k) { had.weapons[0] } else { Weapon::Sword }), "{off:?}: {k}");
                assert!(p.weapon_selection_sane() && p.wield_sane());
            }
            assert_eq!(back.audit(), Ok(()));
        }
    }

    /// Builds up to 2.1.10 wrote runs that hold what they no longer own.
    #[test]
    fn a_run_with_a_weapon_in_hand_that_is_not_its_own_opens() {
        let mut w = World::above(3, Delver::ALL[0]);
        w.lab_under();
        w.player.weapons.retain(|a| *a != Weapon::Sword);
        assert!(w.player.weapon == Weapon::Sword && !w.player.weapon_selection_sane());
        let back = World::save_unpack(&w.save_pack()).0.expect("the run opens");
        assert_eq!((back.player.weapon, &back.player.weapons), (Weapon::Pistol, &vec![Weapon::Pistol]));
        assert_eq!(back.audit(), Ok(()));
    }
}
