//! A meadow plot where a delver can choose the footprint of a timber landing.

pub(crate) mod shelter;
mod brazier;
pub(crate) mod footbridge;

use crate::decks::{PLANKS, THICK};
use crate::garden::MEADOW;
use crate::heights::{CLIMB, Go, HEAD, RISER, WAYS};
use crate::land::Soil;
use crate::map::{SOLID, Tile};
use crate::sim::{Target, angle_gap};
use crate::state::{Ev, Prompt, World};
use crate::tuning::{USE_REACH, noise};
use crate::west::bridge_wood;
use gem_matter::Stuff;
use gem_matter::same::{Alike, Same};

pub(crate) const SPAN: u16 = 3;
const HALF_WIDTH: i32 = 4;
const HALF_LENGTH: i32 = 4;
/// How far above or below level the player looks to change the next board's height.
const TILT: f32 = 0.22;

fn plot_contains(x: f32, y: f32) -> bool {
    (x - MEADOW.0).abs() <= HALF_WIDTH as f32 && (y - MEADOW.1).abs() <= HALF_LENGTH as f32
}

enum Work {
    Lay(f32, Lay),
    Lift,
    Wait(&'static str),
}

enum Lay { Ground, Landing, Step }
impl Lay {
    fn line(&self) -> &'static str {
        match self { Self::Ground => "Lay meadow boards", Self::Landing => "Extend the landing", Self::Step => "Lay a raised step" }
    }
}

impl World {
    fn plot_active(&self) -> bool { self.home.road && self.ways.above && self.floor.is_country() }

    fn plot_open(&self) -> bool {
        self.plot_active() && self.seats() == 1 && self.player.vz == 0.
    }

    /// What a pick can reach in the plot while leaving a way back onto the grass.
    pub(crate) fn plot_grade_limit(&self, tile: usize) -> Option<f32> {
        let f = &self.floor;
        if !self.plot_active() || f.soil.get(tile) != Some(&Soil::Meadow) { return None; }
        let (x, y) = self.plot_middle(tile);
        if !plot_contains(x, y) { return None; }
        let bottom = f.natural_grade(tile) - RISER;
        Some(f.beside(tile)
            .filter(|&j| f.flags[j] & SOLID == 0 && f.deck_over(j).is_none() && f.feet(tile, j) == Go::Walk)
            .map(|j| f.ground[j] - CLIMB)
            .fold(bottom, Alike::larger))
    }

    pub(crate) fn aimed_plot(&self, fits: impl Fn(usize, f32, f32) -> bool) -> Option<usize> {
        let f = &self.floor;
        let p = &self.player;
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        WAYS.into_iter().filter_map(|(a, b)| {
            let (x, y) = (x + a, y + b);
            let (tx, ty) = (x as f32 + 0.5, y as f32 + 0.5);
            if !f.inside(x, y) { return None; }
            let tile = f.idx(tx, ty);
            if !fits(tile, tx, ty) { return None; }
            let (dx, dy) = (tx - p.x, ty - p.y);
            let angle = angle_gap(dy.arctangent2(dx), p.face);
            (dx.hypotenuse(dy) <= USE_REACH && angle <= 0.8).then_some((tile, angle))
        }).min_by(|a, b| a.1.against(&b.1)).map(|(i, _)| i)
    }

    fn plot_tile(&self) -> Option<usize> { self.aimed_plot(|_, x, y| plot_contains(x, y)) }

    fn plot_plan(&self, tile: usize) -> Work {
        let f = &self.floor;
        let p = &self.player;
        let (x, y) = self.plot_middle(tile);
        if p.motion.bend < 0.5 { return Work::Wait("Crouch and face a square to lay or lift boards"); }
        if self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == tile) {
            return Work::Wait("Wait for the square to clear");
        }
        if let Some(k) = f.deck_over(tile) {
            let top = f.deck_faces(k).1;
            return if f.decks[k].span == SPAN && (top - p.z).abs() <= CLIMB && self.sees_plot(x, y, top) {
                Work::Lift
            } else {
                Work::Wait("Leave those boards in place")
            };
        }
        if f.tiles[tile] != Tile::Floor || f.flags[tile] & SOLID != 0 || f.soil_at(x, y) != Soil::Meadow
            || self.watery(x, y) || self.doused_at(x, y)
            || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile)
        {
            return Work::Wait("Find an open, dry meadow square");
        }
        let low = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)].into_iter()
            .map(|(u, v)| f.ground_in(tile, u, v)).fold(f.ground_at(x, y), Alike::larger) + PLANKS;
        let from = self.player_place();
        let from_tile = f.tile_of(from);
        let (fx, fy) = self.plot_middle(from_tile);
        let from_deck = from.checked_sub(f.tiles.len());
        let (from_top, rim) = match from_deck {
            Some(k) => { let top = f.deck_faces(k).1; (top, top) }
            None => (f.ground[from], f.bare_in(from, 0.5 + (x - fx) * 0.499, 0.5 + (y - fy) * 0.499)),
        };
        let base = f.bare_at(x, y).smaller(f.ground[tile]);
        let (top, lay) = if self.sim.pitch >= -TILT && from_deck.is_some_and(|k| f.decks[k].span == SPAN) {
            if f.unborne().contains(&from_tile) { return Work::Wait("The boards under you need support"); }
            let (top, lay) = if self.sim.pitch > TILT { (from_top + RISER, Lay::Step) } else { (from_top, Lay::Landing) };
            if top < low { return Work::Wait("Look down to build on the ground here"); }
            if top - base > 3. * RISER { return Work::Wait("That is too high above the ground"); }
            (top, lay)
        } else {
            if low - THICK > base { return Work::Wait("Strike high ground with a pick to level it"); }
            (low, Lay::Ground)
        };
        if (top - rim).abs() > CLIMB || (top - from_top).abs() > CLIMB || (top - p.z).abs() > CLIMB
            || f.ceil[tile].smaller(f.ceil[from_tile]) - top.larger(rim) < HEAD
        {
            return Work::Wait("Leave enough room to step onto the boards");
        }
        if !self.sees_plot(x, y, top) {
            return Work::Wait("Move closer to the open side");
        }
        Work::Lay(top, lay)
    }

    pub(crate) fn plot_middle(&self, tile: usize) -> (f32, f32) {
        let w = self.floor.w as usize;
        ((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
    }

    pub(crate) fn sees_plot(&self, x: f32, y: f32, top: f32) -> bool {
        let p = &self.player;
        crate::nav::sees(&self.floor, (p.x, p.y, p.z + p.eyes()), (x, y, top + PLANKS), true)
    }

    pub(crate) fn plot_offer(&self) -> Option<(Target, Prompt)> {
        if !self.plot_open() { return None; }
        if let Some((tile, prompt)) = self.reed_nursery_offer() { return Some((Target::Plot(tile), prompt)); }
        if let Some(creel) = self.creel_build_offer() { return Some(creel); }
        if let Some(bridge) = self.footbridge_offer() { return Some(bridge); }
        let tile = self.plot_tile()?;
        if let Some(prompt) = self.shelter_offer(tile) { return Some((Target::Plot(tile), prompt)); }
        if let Some(prompt) = self.meadow_brazier_offer(tile) { return Some((Target::Plot(tile), prompt)); }
        let (x, y) = self.plot_middle(tile);
        let cost = bridge_wood();
        let held = self.player.craft.store.of(Stuff::Wood);
        let (text, ok) = match self.plot_plan(tile) {
            Work::Lay(_, Lay::Landing) if held >= cost => (format!("Extend the landing\n{cost} wood. Look up for a step"), true),
            Work::Lay(_, Lay::Ground) if held >= cost => (format!("Lay meadow boards\n{cost} wood. Look high for a shelter"), true),
            Work::Lay(_, lay) if held >= cost => (format!("{}\nSpend {cost} loose wood", lay.line()), true),
            Work::Lay(_, lay) => (format!("{}\n{held}/{cost} wood. Split a windfall by the lean-to", lay.line()), false),
            Work::Lift => ("Lift meadow boards\nSalvage the wood it leaves".into(), true),
            Work::Wait(reason) => (format!("Meadow plot\n{reason}"), false),
        };
        Some((Target::Plot(tile), Prompt { text, x, y, ok }))
    }

    pub(crate) fn plot_work(&mut self, tile: usize) {
        if !self.plot_open() { return; }
        if self.mark_reed_nursery(tile) { return; }
        if self.build_creel(tile) { return; }
        if self.footbridge_work(tile) { return; }
        if self.plot_tile() != Some(tile) { return; }
        if self.shelter_work(tile) { return; }
        if self.set_meadow_brazier(tile) { return; }
        let (x, y) = self.plot_middle(tile);
        match self.plot_plan(tile) {
            Work::Lay(top, _) if self.stock_used(Stuff::Wood, bridge_wood()) => {
                self.lay_paid_boards(x, y, top, SPAN);
                self.say("Boards laid on the meadow.");
            }
            Work::Lift => {
                self.deck_breaks(tile);
                self.say("Boards lifted. Gather what came loose.");
            }
            _ => return,
        }
        self.emit(Ev::Bar, x, y, 0.);
        self.noise(x, y, noise::BAR, true);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Delver, Input};
    use crate::map::ThingKind;
    use gem_matter::Figure;

    pub(crate) fn yard(seed: u32) -> World {
        World::above_as(seed, Delver::ALL[0], 7, crate::home::Home { road: true, ..Default::default() }, Default::default())
    }

    pub(crate) fn face(w: &mut World, from: (f32, f32), to: (f32, f32)) {
        w.lab_stand(from.0, from.1);
        w.player.face = (to.1 - from.1).arctangent2(to.0 - from.0);
    }

    #[track_caller]
    pub(crate) fn crouch(w: &mut World) {
        let aim = Some(w.player.face);
        w.step(&Input { aim, low: true, ..Default::default() });
        for _ in 0..24 { w.step(&Input { aim, ..Default::default() }); }
        assert_eq!(w.player.motion.bend, 1.);
    }

    fn press(w: &mut World) {
        w.step(&Input { aim: Some(w.player.face), pitch: -0.5, use_: true, ..Default::default() });
    }

    pub(crate) fn walk(w: &mut World, to: (f32, f32)) {
        for _ in 0..260 {
            let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
            if dx.hypotenuse(dy) < 0.13 { return; }
            let a = dy.arctangent2(dx);
            w.step(&Input { mx: a.cosine(), my: a.sine(), aim: Some(a), ..Default::default() });
        }
        panic!("blocked walking to {to:?} at {}, {}", w.player.x, w.player.y);
    }

    fn buildable(w: &mut World) -> Vec<(usize, usize)> {
        let mut out = vec![];
        for y in -HALF_LENGTH..HALF_LENGTH {
            for x in -HALF_WIDTH..=HALF_WIDTH {
                let to = (MEADOW.0 + x as f32, MEADOW.1 + y as f32 + 0.5);
                let tile = w.floor.idx(to.0, to.1);
                for (a, b) in WAYS {
                    let from = (to.0 + a as f32, to.1 + b as f32);
                    let i = w.floor.idx(from.0, from.1);
                    if w.floor.tiles[i] != Tile::Floor || w.floor.flags[i] & SOLID != 0 { continue; }
                    face(w, from, to);
                    w.player.motion.bend = 1.;
                    if w.plot_tile() == Some(tile) && matches!(w.plot_plan(tile), Work::Lay(_, Lay::Ground)) {
                        out.push((i, tile));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn seeded_meadow_offers_connected_choices() {
        for seed in gem_asked::seeds(24).chain([7, u32::MAX]) {
            let mut w = yard(seed);
            let open = buildable(&mut w);
            let paths = w.floor.steps(w.floor.start);
            assert!(open.iter().any(|&(from, first)| paths[from] < u16::MAX
                && open.iter().any(|&(middle, second)| middle == first && second != from)),
                "seed {seed}: no reachable pair of buildable squares");
        }
    }

    #[test]
    fn meadow_boards_carry_a_walk_and_keep_damage_and_material_through_load() {
        let mut w = yard(7);
        let open = buildable(&mut w);
        let &(start, first) = open.iter().find(|&&(start, first)| open.iter().any(|&(from, to)| from == first && to != start)).unwrap();
        let second = open.iter().find(|&&(from, to)| from == first && to != start).unwrap().1;
        let (start_at, first_at, second_at) = (w.plot_middle(start), w.plot_middle(first), w.plot_middle(second));

        face(&mut w, start_at, first_at);
        press(&mut w);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Crouch")));
        crouch(&mut w);
        press(&mut w);
        let cost = bridge_wood();
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains(&format!("0/{cost}"))));
        assert!(w.floor.deck_over(first).is_none());
        w.player.craft.store.add(Stuff::Wood, 2 * cost);
        press(&mut w);
        let a = w.floor.deck_over(first).expect("first square built through Use");
        assert!(w.floor.deck_over(second).is_none());
        let place = w.floor.tiles.len() + a;
        assert_eq!((w.floor.feet(start, place), w.floor.feet(place, start)), (Go::Walk, Go::Walk));
        assert!(w.floor.deck_rests(a).1);
        walk(&mut w, first_at);
        assert_eq!((w.player_place(), w.player.z), (place, w.floor.deck_faces(a).1));

        w.player.face = (second_at.1 - w.player.y).arctangent2(second_at.0 - w.player.x);
        press(&mut w);
        let b = w.floor.deck_over(second).expect("adjacent square built from the first board");
        let next = w.floor.tiles.len() + b;
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        assert_eq!((w.floor.feet(place, next), w.floor.feet(next, place)), (Go::Walk, Go::Walk));
        walk(&mut w, second_at);
        assert_eq!((w.player_place(), w.player.z), (next, w.floor.deck_faces(b).1));
        walk(&mut w, first_at);

        let id = w.floor.things.iter().find(|t| !t.gone && t.kind == ThingKind::Boards && w.floor.idx(t.x, t.y) == second).unwrap().id;
        w.lab_wear(id, 0.7);
        let left = w.props.iter().find(|p| p.thing == id).unwrap().body.left as usize;
        assert!(left > 0 && left < cost as usize);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.set_stays(true);
        w.lab_under();
        w.lab_up();
        assert_eq!((w.floor.deck_over(first), w.floor.deck_over(second)), (Some(a), Some(b)));
        assert_eq!(w.props.iter().find(|p| p.thing == id).unwrap().body.left as usize, left);
        for _ in 0..250 {
            if w.phase == crate::Phase::Play { break; }
            w.step(&Input::default());
        }
        face(&mut w, first_at, second_at);
        crouch(&mut w);
        assert_eq!(w.props.iter().find(|p| p.thing == id).unwrap().body.left as usize, left);
        let (target, prompt) = w.target().expect("a board within reach");
        assert!(matches!(target, Target::Plot(i) if i == second) && prompt.ok);
        {
            let mut used = w.clone();
            press(&mut used);
            assert!(used.floor.deck_over(first).is_some() && used.floor.deck_over(second).is_none());
        }
        // Check the transfer before physics can carry pieces and loose matter past this square.
        w.use_target(target);
        assert!(w.floor.deck_over(second).is_none());
        assert!(w.floor.deck_over(first).is_some());
        let wood = w.lost.iter().filter(|l| l.figure == Figure::RepairBoards)
            .flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Wood).count();
        let crumbs = w.grains.iter().filter(|g| g.stuff == Stuff::Wood && (g.x - second_at.0).hypotenuse(g.y - second_at.1) < 2.).count();
        assert_eq!(wood + crumbs + w.player.craft.store.of(Stuff::Wood) as usize, left);
        w.finish_ahead();
        let saved = World::resume(&w.save_exact()).unwrap();
        assert!(saved.floor.things[id].gone && saved.floor.deck_over(second).is_none());
        assert!(saved.floor.deck_over(first).is_some());
        saved.audit().unwrap();
    }

    #[test]
    fn a_plot_rechecks_its_ground_after_the_first_load_check() {
        let mut w = yard(7);
        let (from, tile) = buildable(&mut w)[0];
        let (at, to) = (w.plot_middle(from), w.plot_middle(tile));
        face(&mut w, at, to);
        crouch(&mut w);
        w.player.craft.store.add(Stuff::Wood, bridge_wood());
        press(&mut w);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        let deck = w.floor.deck_over(tile).unwrap();
        let top = w.floor.deck_faces(deck).1;
        for _ in 0..60 { w.step(&Input::default()); }
        assert!(!w.sim.spans_ask);
        assert!(w.floor.unborne().is_empty());
        let neighbours: Vec<_> = w.floor.beside(tile).collect();
        for i in [tile].into_iter().chain(neighbours) {
            let by = w.floor.ground[i] - (top - 1.2);
            w.floor.sink(i, by);
        }
        w.lab_relaid();
        assert!(w.floor.unborne().contains(&tile));
        for _ in 0..60 { w.step(&Input::default()); }
        assert!(w.floor.deck_over(tile).is_none());
        assert!(w.player.craft.store.of(Stuff::Wood) <= bridge_wood());
    }

    #[test]
    fn a_raised_step_and_its_landing_hold_until_their_approach_is_lifted() {
        let mut w = yard(7);
        let [start, ground, step, landing] = [(41.5, 45.5), (40.5, 45.5), (39.5, 45.5), (39.5, 46.5)];
        let [low, high, end] = [ground, step, landing].map(|(x, y)| w.floor.idx(x, y));
        w.player.craft.store.add(Stuff::Wood, 3 * bridge_wood());
        face(&mut w, start, ground);
        crouch(&mut w);
        press(&mut w);
        let a = w.floor.deck_over(low).expect("the ground boards were laid");
        walk(&mut w, ground);
        let add = |w: &mut World, to: (f32, f32), pitch, title| {
            let aim = Some((to.1 - w.player.y).arctangent2(to.0 - w.player.x));
            let input = Input { aim, pitch, ..Default::default() };
            w.step(&input);
            assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with(title)), "{:?}", w.prompt);
            w.step(&Input { use_: true, ..input });
        };
        add(&mut w, step, 0.4, "Lay a raised step");
        let b = w.floor.deck_over(high).expect("the raised step was laid");
        assert_eq!(w.floor.deck_faces(b).1 - w.floor.deck_faces(a).1, RISER);
        walk(&mut w, step);
        assert_eq!(w.player.z, w.floor.deck_faces(b).1);
        add(&mut w, landing, 0., "Extend the landing");
        let c = w.floor.deck_over(end).expect("the landing was laid");
        assert_eq!(w.floor.deck_faces(c).1, w.floor.deck_faces(b).1);
        walk(&mut w, landing);
        assert_eq!(w.player.z, w.floor.deck_faces(c).1);
        walk(&mut w, step);
        walk(&mut w, ground);
        walk(&mut w, start);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);

        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        assert_eq!((w.floor.deck_over(low), w.floor.deck_over(high), w.floor.deck_over(end)), (Some(a), Some(b), Some(c)));
        assert_eq!((w.floor.deck_faces(b).1 - w.floor.deck_faces(a).1, w.floor.deck_faces(c).1 - w.floor.deck_faces(b).1), (RISER, 0.));
        // The hollow lies below the raised boards. Leave the low platform as their only foundation.
        let mut under: Vec<_> = [high, end].into_iter().chain(w.floor.beside(high)).chain(w.floor.beside(end)).collect();
        under.sort_unstable();
        under.dedup();
        let base = w.floor.deck_faces(a).1;
        let hollow = w.floor.deck_faces(b).1 - CLIMB - PLANKS;
        for i in under {
            let to = if i == low { base - THICK } else { hollow };
            if w.floor.ground[i] > to { w.floor.sink(i, w.floor.ground[i] - to); }
        }
        w.lab_relaid();
        assert!(w.floor.deck_rests(a).1);
        assert_eq!((w.floor.deck_rests(b), w.floor.deck_rests(c)), (([false; 4], false), ([false; 4], false)));
        assert!(w.floor.unborne().is_empty(), "the two raised boards are held by the low platform");
        face(&mut w, start, ground);
        crouch(&mut w);
        press(&mut w);
        assert!(w.floor.deck_over(low).is_none());
        for _ in 0..120 { w.step(&Input::default()); }
        assert!(w.floor.deck_over(high).is_none() && w.floor.deck_over(end).is_none());
        w.audit().unwrap();
    }

    #[test]
    fn a_pick_shapes_the_meadow_without_taking_more_than_the_plot_allows() {
        let mut w = yard(7);
        w.set_breaks(true);
        let (from, to) = ((39.5, 48.5), (39.5, 49.5));
        let i = w.floor.idx(to.0, to.1);
        let start = w.floor.ground[i];
        let origin = w.floor.idx(from.0, from.1);
        let limit = w.plot_grade_limit(i).expect("a meadow square");
        assert!(start - limit > 0.1 && start - limit <= RISER + 1e-3, "there is room to grade from {start} to {limit}");
        assert!(w.plot_grade_limit(w.floor.idx(43.5, 49.5)).is_none());
        w.home.road = false;
        assert!(w.plot_grade_limit(i).is_none());
        w.home.road = true;
        face(&mut w, from, to);
        w.lab_pick();
        let earth = |w: &World| w.pools.all_of(Stuff::Earth);
        let before = earth(&w);
        let grade = w.floor.ground.clone();
        let blow = |w: &mut World| {
            let drop = w.player.z + w.player.eyes() - 0.1 - w.floor.ground_at(to.0, to.1);
            let pitch = -(drop / (to.0 - w.player.x).hypotenuse(to.1 - w.player.y)).arctangent();
            let aim = Input { aim: Some(w.player.face), pitch, ..Default::default() };
            w.step(&Input { attack: true, ..aim });
            for _ in 0..48 { w.step(&aim); }
        };
        for _ in 0..12 { blow(&mut w); }
        let cut = w.floor.ground[i];
        assert!((cut - limit).abs() < 1e-3 && w.digs() > 0., "the pick reached {cut} with cutoff {limit} and the tool still works");
        assert!(!w.floor.floor_hole(i));
        assert_eq!((w.floor.feet(origin, i), w.floor.feet(i, origin)), (Go::Walk, Go::Walk));
        let other: Vec<_> = grade.iter().zip(&w.floor.ground).enumerate()
            .filter_map(|(j, (a, b))| (j != i && a != b).then_some((w.plot_middle(j), a - b))).collect();
        assert!(other.is_empty(), "the pick also lowered {other:?}");
        let cells = crate::tuning::wet::CELLS.pow(2) as f32;
        let want = (start - cut) * cells / crate::tuning::heaps::HIGH;
        assert!((earth(&w) - before - want).abs() < 0.02, "soil moved {}, expected {want}", earth(&w) - before);
        assert!(w.pools.over(Stuff::Earth).abs() < 1e-3);
        w.finish_ahead();
        let mut saved = World::resume(&w.save_exact()).unwrap();
        assert_eq!((saved.floor.ground[i], earth(&saved)), (cut, earth(&w)));
        blow(&mut saved);
        assert_eq!(saved.floor.ground[i], cut);
        assert!(!saved.floor.floor_hole(i));
    }
}
