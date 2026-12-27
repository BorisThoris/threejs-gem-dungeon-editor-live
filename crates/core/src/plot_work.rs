//! A meadow plot where a delver can choose the footprint of a timber landing.

use crate::decks::{PLANKS, THICK};
use crate::garden::MEADOW;
use crate::heights::{CLIMB, HEAD, WAYS};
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

fn plot_contains(x: f32, y: f32) -> bool {
    (x - MEADOW.0).abs() <= HALF_WIDTH as f32 && (y - MEADOW.1).abs() <= HALF_LENGTH as f32
}

enum Work {
    Lay(f32),
    Lift,
    Wait(&'static str),
}

impl World {
    fn plot_open(&self) -> bool {
        self.home.road && self.ways.above && self.floor.is_country() && self.seats() == 1
            && self.player.vz == 0.
    }

    fn plot_tile(&self) -> Option<usize> {
        let f = &self.floor;
        let p = &self.player;
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        WAYS.into_iter().filter_map(|(a, b)| {
            let (x, y) = (x + a, y + b);
            let (tx, ty) = (x as f32 + 0.5, y as f32 + 0.5);
            if !plot_contains(tx, ty) { return None; }
            let (dx, dy) = (tx - p.x, ty - p.y);
            let angle = angle_gap(dy.arctangent2(dx), p.face);
            (dx.hypotenuse(dy) <= USE_REACH && angle <= 0.8).then_some((f.idx(tx, ty), angle))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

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
        let top = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)].into_iter()
            .map(|(u, v)| f.ground_in(tile, u, v)).fold(f.ground_at(x, y), Alike::larger) + PLANKS;
        let from = self.player_place();
        let from_tile = f.tile_of(from);
        let (fx, fy) = self.plot_middle(from_tile);
        let rim = if from == from_tile {
            f.bare_in(from, 0.5 + (x - fx) * 0.499, 0.5 + (y - fy) * 0.499)
        } else {
            f.deck_faces(from - f.tiles.len()).1
        };
        let from_top = if from == from_tile { f.ground[from] } else { rim };
        if top - THICK > f.bare_at(x, y).smaller(f.ground[tile]) || (top - rim).abs() > CLIMB
            || (top - from_top).abs() > CLIMB || (top - p.z).abs() > CLIMB
            || f.ceil[tile].smaller(f.ceil[from_tile]) - top.larger(rim) < HEAD
        {
            return Work::Wait("Boards need firm, level ground and room to walk");
        }
        if !self.sees_plot(x, y, top) {
            return Work::Wait("Move closer to the open side");
        }
        Work::Lay(top)
    }

    fn plot_middle(&self, tile: usize) -> (f32, f32) {
        let w = self.floor.w as usize;
        ((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5)
    }

    fn sees_plot(&self, x: f32, y: f32, top: f32) -> bool {
        let p = &self.player;
        crate::nav::sees(&self.floor, (p.x, p.y, p.z + p.eyes()), (x, y, top + PLANKS), true)
    }

    pub(crate) fn plot_offer(&self) -> Option<(Target, Prompt)> {
        if !self.plot_open() { return None; }
        let tile = self.plot_tile()?;
        let (x, y) = self.plot_middle(tile);
        let cost = bridge_wood();
        let held = self.player.craft.store.of(Stuff::Wood);
        let (text, ok) = match self.plot_plan(tile) {
            Work::Lay(_) if held >= cost => (format!("Lay meadow boards\nSpend {cost} loose wood"), true),
            Work::Lay(_) => (format!("Meadow plot\n{held}/{cost} wood. Split a windfall by the lean-to"), false),
            Work::Lift => ("Lift meadow boards\nSalvage the wood it leaves".into(), true),
            Work::Wait(reason) => (format!("Meadow plot\n{reason}"), false),
        };
        Some((Target::Plot(tile), Prompt { text, x, y, ok }))
    }

    pub(crate) fn plot_work(&mut self, tile: usize) {
        if !self.plot_open() || self.plot_tile() != Some(tile) { return; }
        let (x, y) = self.plot_middle(tile);
        match self.plot_plan(tile) {
            Work::Lay(top) if self.stock_used(Stuff::Wood, bridge_wood()) => {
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
mod tests {
    use super::*;
    use crate::{Delver, Input};
    use crate::heights::Go;
    use crate::map::ThingKind;
    use gem_matter::Figure;

    fn yard(seed: u32) -> World {
        World::above_as(seed, Delver::ALL[0], 7, crate::home::Home { road: true, ..Default::default() }, Default::default())
    }

    fn face(w: &mut World, from: (f32, f32), to: (f32, f32)) {
        w.lab_stand(from.0, from.1);
        w.player.face = (to.1 - from.1).arctangent2(to.0 - from.0);
    }

    #[track_caller]
    fn crouch(w: &mut World) {
        let aim = Some(w.player.face);
        w.step(&Input { aim, low: true, ..Default::default() });
        for _ in 0..24 { w.step(&Input { aim, ..Default::default() }); }
        assert_eq!(w.player.motion.bend, 1.);
    }

    fn press(w: &mut World) {
        w.step(&Input { aim: Some(w.player.face), use_: true, ..Default::default() });
    }

    fn walk(w: &mut World, to: (f32, f32)) {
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
                    if w.plot_tile() == Some(tile) && matches!(w.plot_plan(tile), Work::Lay(_)) {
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
}
