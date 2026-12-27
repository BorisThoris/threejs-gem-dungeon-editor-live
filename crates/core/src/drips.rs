//! Water that has gone up comes down again: over open water a roof is damp, and what hangs from it falls, always from the same
//! places and nearly on the beat. A drop is a grain of water like any other, so it can be seen, it wets what it lands on, and
//! what waters a leaf waters it here too. Whatever runs and falls far enough is heard where it lands, whoever let it go; if
//! somebody stands there it is heard on them instead.
//!
//! The clocks are worked out from the place and the world's own count of steps: no dice are thrown for them.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Grain;
use crate::map::*;
use crate::state::*;
use crate::tuning::{EYE_H, drips::*};
use crate::wet::whim;
use gem_matter::{Stuff, plan};

/// A damp place in a roof that drips: where, how high over what is under it, and how many steps from one drop to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub at: usize, pub x: f32, pub y: f32, pub h: f32, pub every: u32 }
#[derive(Clone, Default, Debug)]
pub struct Drips { pub spots: Vec<Spot>, of: Option<(u32, u32, u32)> }
crate::pack::pack!(Spot { at, x, y, h, every });
crate::pack::pack!(Drips { spots, of });
impl Drips { /// Its tiles are among so many, and it drips now and then.
    pub(crate) fn sane(&self, tiles: usize) -> bool { self.spots.iter().all(|s| s.at < tiles && s.every > 0) } }

/// How damp the roof over a tile is, 0 to 1; of a wall, that beside the dampest of the tiles it faces. The one place that says so,
/// until what is built keeps its own damp. What drinks lets little hang: that is how hard a face it has.
pub fn roof_damp(f: &Floor, i: usize) -> f32 {
    let (x, y) = (i as i32 % f.w, i as i32 / f.w);
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w && y < f.h;
    if !f.tiles[i].open() {
        return [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter(|d| inside(x + d.0, y + d.1)).map(|d| ((y + d.1) * f.w + x + d.0) as usize).filter(|j| f.tiles[*j].open()).map(|j| roof_damp(f, j)).fold(0., Alike::larger);
    }
    if f.is_land() && f.ceil[i] >= crate::land::SKY { return 0.; }
    // A river goes over that one.
    if f.is_land() && crate::country::on_shelf(x, y) { return 0.9; }
    let mut wet = 0.;
    for dy in -REACH..=REACH { for dx in -REACH..=REACH {
        let far = dx * dx + dy * dy;
        if far > REACH * REACH || !inside(x + dx, y + dy) { continue; }
        let j = ((y + dy) * f.w + x + dx) as usize;
        if f.tiles[j] == Tile::Water && f.room_at[j] == f.room_at[i] { wet += 1. / (1 + far) as f32; }
    } }
    (wet / FULL).smaller(1.) * f.faced(i).ring().hard
}
/// Every place that drips on a floor.
pub fn spots(f: &Floor) -> Vec<Spot> {
    let mut wet = vec![false; f.rooms.len()];
    for i in 0..f.tiles.len() { if f.tiles[i] == Tile::Water && let Some(w) = usize::try_from(f.room_at[i]).ok().and_then(|r| wet.get_mut(r)) { *w = true; } }
    let of = |i: usize, salt: u32| whim((i as u32 ^ f.seed.wrapping_mul(0x85eb_ca6b)).wrapping_add(salt.wrapping_mul(0x01f1_23bb)));
    (0..f.tiles.len()).filter(|&i| f.tiles[i].open() && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && usize::try_from(f.room_at[i]).is_ok_and(|r| wet.get(r) == Some(&true))).filter_map(|i| {
        // The dampest hang fullest, so fewer and nearer places run first.
        let damp = roof_damp(f, i);
        if of(i, 1) >= damp * OFTEN { return None; }
        let (x, y) = ((i as i32 % f.w) as f32 + 0.3 + 0.4 * of(i, 2), (i as i32 / f.w) as f32 + 0.3 + 0.4 * of(i, 3));
        let secs = (EVERY.0 + (EVERY.1 - EVERY.0) * of(i, 4)) / damp.larger(0.2);
        Some(Spot { at: i, x, y, h: f.ceil[i] - f.ground[i], every: (secs * 60.) as u32 })
    }).collect()
}
impl Spot {
    /// Whether it lets one go at this step: nearly on the beat, a shade early or late.
    pub fn falls(&self, beat: u32) -> bool {
        let t = beat.wrapping_add((whim(self.at as u32 ^ 0x55) * self.every as f32) as u32);
        let (n, step) = (t / self.every, t % self.every);
        step == (whim(self.at as u32 ^ n.wrapping_mul(977)) * WANDERS * self.every as f32) as u32
    }
}

impl World {
    pub(crate) fn drips_step(&mut self) {
        let f = &self.floor;
        let of = Some((f.seed, f.depth, self.sim.rev));
        if self.sim.drips.of != of { self.sim.drips = Drips { spots: spots(f), of }; }
        let beat = self.sim.beat;
        for k in 0..self.sim.drips.spots.len() {
            let s = self.sim.drips.spots[k];
            // What nobody is near enough to hear or see nobody misses.
            if !s.falls(beat) || !self.anybody(|p| (s.x - p.x).hypotenuse(s.y - p.y) <= NEAR) || self.kept(s.x, s.y) || self.untold(s.x, s.y) { continue; }
            self.free(Grain::dust(s.x, s.y, s.h - 0.06, (0., 0., 0.), Stuff::Water, WATER));
        }
    }
    /// Whoever is under something that falls, if it is their head or shoulders it comes down on: how high that is and what of.
    pub(crate) fn drop_meets(&self, g: &Grain) -> Option<(Stuff, f32, bool)> {
        let p = self.seat(self.party_where(|p| (g.x - p.x).hypotenuse(g.y - p.y) < WIDE));
        if g.h < EYE_H + 0.15 && g.h > EYE_H * 0.7 && (g.x - p.x).hypotenuse(g.y - p.y) < WIDE { return Some((if p.gear.armour() > 0.3 { Stuff::Iron } else { Stuff::Cloth }, g.h, true)); }
        self.mobs.iter().filter(|m| !m.gone && (m.x - g.x).hypotenuse(m.y - g.y) < WIDE).find_map(|m| {
            let (f, top) = (m.figure(), m.h + plan(m.figure()).size.1);
            (g.h < top && g.h > m.h + (top - m.h) * 0.7 && top - m.h > 0.4).then(|| (m.body.mostly(f), g.h, false))
        })
    }
    /// Whether it adds nothing to what lies there. Only of what fell from high up, a drop at a time: what is poured out stays poured.
    pub(crate) fn runs_off(&self, g: &Grain) -> bool { !g.is_shaft_drop() && !self.links().over(self.floor.place, g.x, g.y) && g.vh < -LOUD && g.stuff == Stuff::Water && self.pools.at(g.x, g.y).is_some_and(|p| p.0 == g.stuff && p.1 > PUDDLE) }
    /// It has come down. `on`: whom it met, if not the ground.
    pub(crate) fn drop_lands(&mut self, g: &Grain, on: Option<(Stuff, f32, bool)>) {
        let ground = self.underfoot(g.x, g.y);
        let (what, h) = on.map_or((ground.wet.unwrap_or(ground.stuff), 0.), |o| (o.0, o.1));
        self.events.push(Event { kind: Ev::Drip, x: g.x, y: g.y, h, n: what as usize as f32, cells: g.stuff as u64, mob: None });
        // It is heard to land on somebody, by everybody.
        if on.is_some_and(|o| o.2) { self.noise(g.x, g.y, HEARD, true); }
    }
}
const WATER: [u8; 3] = [150, 190, 204];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::Made;

    fn drops(w: &mut World, secs: f32) -> Vec<(u32, Event)> {
        let mut out = vec![];
        for _ in 0..(secs * 60.) as usize { w.events.clear(); w.mobs.clear(); w.step(&Input::default()); let beat = w.sim.beat; out.extend(w.events.iter().filter(|e| e.kind == Ev::Drip).map(|e| (beat, *e))); }
        out
    }
    /// One that was built: a cave has no biome's boards for a roof.
    fn cistern() -> World {
        let mut w = (3..40).map(|seed| World::lab_room(seed, Made::Cistern)).find(|w| w.floor.made.iter().all(|m| w.floor.site(m.room).shape != crate::place::Shape::Cave) && near(w, true).is_some()).expect("one that was built, and drips where one stands");
        w.mobs.clear();
        w
    }
    /// A place that drips near the player and not on them, over dry ground or over water that is not frozen.
    fn near(w: &World, wet: bool) -> Option<Spot> { spots(&w.floor).into_iter().filter(|s| (w.floor.tiles[s.at] == Tile::Water) == wet && (!wet || w.underfoot(s.x, s.y).wet == Some(Stuff::Water)) && (1. ..NEAR - 2.).contains(&(s.x - w.player.x).hypotenuse(s.y - w.player.y))).min_by_key(|s| s.every) }

    /// The first cistern that drips near the player over water, or over dry ground, for not all do.
    fn dripping(wet: bool) -> (World, Spot) { (3..40).find_map(|k| { let mut w = World::lab_room(k, Made::Cistern); w.mobs.clear(); near(&w, wet).map(|s| (w, s)) }).expect("one that drips there") }

    #[test]
    fn a_place_drips_nearly_on_the_beat_and_always_there() {
        let (mut w, s) = dripping(true);
        let said: Vec<_> = drops(&mut w, 90.).into_iter().filter(|d| (d.1.x - s.x).hypotenuse(d.1.y - s.y) < 0.05).collect();
        assert!(said.len() as f32 >= 90. * 60. / s.every as f32 - 2., "{} drops of {s:?}", said.len());
        for d in said.windows(2) { let gap = (d[1].0 - d[0].0) as f32 / s.every as f32; assert!((gap - 1.).abs() <= WANDERS + 0.02, "{gap}"); }
        assert!(said.iter().all(|d| d.1.n as usize == Stuff::Water as usize && d.1.cells == Stuff::Water as u64 && d.1.h == 0.), "{said:?}");
    }
    /// It is no matter of what kind of room it is: open water under stone, and nothing without.
    #[test]
    fn only_a_roof_over_open_water_is_damp() {
        let (mut wet, mut n) = (0, 0);
        for seed in gem_asked::seeds(12) { for depth in 1..=3 {
            let f = Floor::generate(seed, depth, Options::default());
            for s in spots(&f) {
                let water = (0..f.tiles.len()).any(|i| f.tiles[i] == Tile::Water && f.room_at[i] == f.room_at[s.at]);
                assert!(water && roof_damp(&f, s.at) > 0.);
                n += 1;
            }
            wet += f.rooms.iter().enumerate().filter(|r| (0..f.tiles.len()).any(|i| f.tiles[i] == Tile::Water && f.room_at[i] == r.0 as i16)).count();
        } }
        eprintln!("{n} places that drip in {wet} rooms with water");
        if gem_asked::all("how many there are of all the seeds") { assert!(n > wet / 2 && n < wet * 12); }
        // Boards drink what stone lets hang.
        let mut f = cistern().floor;
        let s = spots(&f)[0].at;
        let stone = roof_damp(&f, s);
        assert!(f.built_at(s) != Biome::Timber);
        f.plan.tiles[s] = crate::place::Blend::of(Biome::Timber);
        assert!(roof_damp(&f, s) < stone * 0.7);
    }
    #[test]
    fn whoever_stands_there_is_what_it_is_heard_on() {
        let mut w = cistern();
        let s = spots(&w.floor).into_iter().filter(|s| s.h > 2.4).min_by_key(|s| s.every).expect("one");
        (w.player.x, w.player.y, w.player.px, w.player.py) = (s.x, s.y, s.x, s.y);
        let on_me = |w: &mut World| drops(w, s.every as f32 / 60. * 2.5).into_iter().filter(|d| (d.1.x - s.x).hypotenuse(d.1.y - s.y) < 0.05).collect::<Vec<_>>();
        let said = on_me(&mut w);
        assert!(!said.is_empty() && said.iter().all(|d| d.1.n as usize == Stuff::Cloth as usize && d.1.h > 0.9), "{said:?}");
        w.player.x += 1.;
        let said = on_me(&mut w);
        assert!(!said.is_empty() && said.iter().all(|d| d.1.n as usize != Stuff::Cloth as usize && d.1.h == 0.), "{said:?}");
        // And whoever listens hears it too: the noise is where it met them.
        w.events.clear();
        w.sim.noises.clear();
        w.drop_lands(&Grain::dust(4., 4., 1.3, (0., 0., -6.), Stuff::Water, WATER), Some((Stuff::Cloth, 1.3, true)));
        assert!(w.sim.noises.iter().any(|n| n.mine && n.r > 0.));
    }
    /// The rule is of what runs and falls, not of roofs.
    #[test]
    fn blood_from_a_height_is_heard_too() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let (x, y) = (w.player.x + 1., w.player.y);
        w.free(Grain::dust(x, y, 2.6, (0., 0., 0.), Stuff::Blood, [90, 10, 10]));
        let said = drops(&mut w, 1.5);
        assert!(said.len() == 1 && said[0].1.cells == Stuff::Blood as u64, "{said:?}");
        w.free(Grain::dust(x, y, 0.8, (0., 0., 0.), Stuff::Blood, [90, 10, 10]));
        assert!(drops(&mut w, 1.5).is_empty(), "from a knee's height nobody hears it");
    }
    /// Ten minutes of floors left alone: as wet at the end as after two, no fire out that nobody touched, and never more than a puddle.
    #[test]
    fn a_floor_left_alone_is_not_flooded_and_its_fires_burn_on() {
        let (mut floors, mut fell, mut places) = (0, 0, 0);
        let some = if gem_asked::full() { 3 } else { 1 };
        for seed in 0..40 {
            if floors == some { break; }
            let f = Floor::generate(seed, 2, Options::default());
            let dry = |s: &&Spot| f.tiles[s.at] != Tile::Water;
            let Some(s) = spots(&f).iter().find(dry).copied() else { continue };
            floors += 1;
            let mut w = World::lab_on(f);
            w.mobs.clear();
            w.floor.rooms.iter_mut().for_each(|r| r.visited = true);
            let at = w.free_near(s.x + 1.5, s.y);
            (w.player.x, w.player.y, w.player.px, w.player.py) = (at.0, at.1, at.0, at.1);
            let all = spots(&w.floor);
            places += all.len();
            // Cells that a drop could have wetted: a stain about the foot of one.
            let mine = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Water && { let p = w.pools.spot(c.at); all.iter().any(|s| (s.x - p.0).hypotenuse(s.y - p.1) < 1.5) }).count();
            // Some of it may stand in what lies there anyway.
            let had = mine(&w);
            let (mut wet, mut hissed) = (vec![], 0);
            for _ in 0..10 {
                for _ in 0..3600 {
                    w.events.clear();
                    w.mobs.clear();
                    w.step(&Input::default());
                    fell += w.events.iter().filter(|e| e.kind == Ev::Drip).count();
                    hissed += w.events.iter().filter(|e| e.kind == Ev::Quench && all.iter().any(|s| (s.x - e.x).hypotenuse(s.y - e.y) < 1.5)).count();
                }
                wet.push(mine(&w));
            }
            eprintln!("seed {seed}: {} places, {had} cells wet before, by the minute {wet:?}, fires put out {hissed}", all.len());
            // Over ground that leans it takes some minutes to have run where it runs, and then it is no more.
            assert!(wet[9] <= wet[4] + 4 && wet[9] <= had + 6 * all.len(), "{had} {wet:?}");
            assert_eq!(hissed, 0);
        }
        assert!(floors == some && fell > 15 * places, "{floors} {fell} from {places}");
    }
    /// A fire right under a drip hisses at most: only what somebody pours puts it out.
    #[test]
    fn a_drip_puts_no_fire_out() {
        let (mut w, s) = dripping(false);
        assert!(w.ignite(s.x, s.y, 9999.), "it burns there");
        let at = (s.x.floor() as i32, s.y.floor() as i32);
        let fell = drops(&mut w, s.every as f32 / 60. * 8.).iter().filter(|d| (d.1.x - s.x).hypotenuse(d.1.y - s.y) < 0.05).count();
        assert!(fell >= 7 && w.fires.iter().any(|f| (f.x, f.y) == at && f.fuel > 0.), "{fell} drops, {:?}", w.fires);
        assert!(w.sim.doused.is_empty());
    }
    /// It gives a sleeper away to whoever listens, and lets them sleep.
    #[test]
    fn a_drop_wakes_nobody_it_falls_on() {
        let mut w = cistern();
        let s = spots(&w.floor).into_iter().filter(|s| s.h > 2.4).min_by_key(|s| s.every).expect("one");
        (w.player.x, w.player.y, w.player.px, w.player.py) = { let p = w.free_near(s.x + 6., s.y); (p.0, p.1, p.0, p.1) };
        let id = w.lab_beast(MobKind::Bonehand, s.x, s.y);
        let mut met = 0;
        for _ in 0..s.every * 5 {
            { let m = w.mobs.iter_mut().find(|m| m.id == id).expect("it is still there"); (m.x, m.y) = (s.x, s.y); if m.mode != Mode::Sleep { assert_eq!(met, 0, "a drop woke it"); m.mode = Mode::Sleep; } }
            w.events.clear();
            w.step(&Input::default());
            met += w.events.iter().filter(|e| e.kind == Ev::Drip && e.h > 0.3 && (e.x - s.x).hypotenuse(e.y - s.y) < 0.1).count();
        }
        assert!(met > 0, "it was never met by one");
        assert!(w.sim.noises.is_empty());
    }
    /// Whoever stands still under a drip beside a sleeper is not given away by it, on any floor; and somebody awake is told.
    #[test]
    fn a_drop_on_the_player_wakes_no_sleeper_beside_them() {
        let (mut w, s) = dripping(false);
        let put = |w: &mut World| (w.player.x, w.player.y, w.player.px, w.player.py) = (s.x, s.y, s.x, s.y);
        put(&mut w);
        let round: Vec<(f32, f32)> = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().filter(|o| w.floor.tile(s.x + o.0, s.y + o.1).open()).collect();
        let round: Vec<u32> = round.into_iter().map(|o| w.lab_beast(MobKind::Bonehand, s.x + o.0, s.y + o.1)).collect();
        assert!(round.len() >= 2);
        for m in &mut w.mobs { m.mode = Mode::Sleep; }
        w.heat = 4.;
        let mut met = 0;
        for _ in 0..s.every * 5 {
            put(&mut w);
            w.events.clear();
            w.step(&Input::default());
            met += w.events.iter().filter(|e| e.kind == Ev::Drip && e.h > 0.3 && (e.x - s.x).hypotenuse(e.y - s.y) < 0.1).count();
            assert!(w.mobs.iter().filter(|m| round.contains(&m.id)).all(|m| m.mode == Mode::Sleep), "one woke after {met} drops");
        }
        assert!(met > 1, "{met} drops met the player");
        // A step does wake them, so they are not deaf.
        w.noise(s.x, s.y, crate::tuning::noise::WALK, true);
        w.step(&Input::default());
        assert!(w.mobs.iter().any(|m| m.mode == Mode::Rise));
    }
}
