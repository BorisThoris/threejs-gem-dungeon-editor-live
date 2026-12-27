//! Across low water, boards carry feet from a sound bank or the end of the last section.

use super::World;
use crate::heights::{CLIMB, HEAD};
use crate::land::Spot;
use crate::map::{Floor, SOLID, Tile};
use crate::sim::Target;
use crate::state::{Ev, Prompt};
use crate::tuning::{footbridge::*, noise};
use crate::west::bridge_wood;
use gem_matter::{Stuff, same::{Alike, Same}};

pub(crate) const SPAN: u16 = 4;

enum Work { Lay(f32), Lift, Wait(&'static str) }

fn in_lake(f: &Floor, tile: usize) -> bool {
    f.tiles[tile] == Tile::Water && f.room_at[tile] == Spot::Lake as i16
}

impl World {
    fn footbridge_top(&self, tile: usize) -> Option<f32> {
        let f = &self.floor;
        if !in_lake(f, tile) { return None; }
        let (x, y) = self.plot_middle(tile);
        let water = self.streams.at(f, x, y).map_or(f.ground[tile], |r| r.z.larger(f.ground[tile]));
        let top = water + CLEAR;
        (top - f.bed(tile) <= DEPTH).then_some(top)
    }

    fn footbridge_tile(&self) -> Option<usize> {
        (self.sim.pitch <= LOOK_DOWN).then(|| self.aimed_plot(|i, _, _| in_lake(&self.floor, i))).flatten()
    }

    fn footbridge_plan(&self, tile: usize) -> Work {
        let f = &self.floor;
        let p = &self.player;
        let (x, y) = self.plot_middle(tile);
        if p.motion.bend < 0.5 { return Work::Wait("Crouch and face a square to lay or lift boards."); }
        if !f.under_sky(x, y) || self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == tile) {
            return Work::Wait("Find a clear square in open water.");
        }
        if let Some(k) = f.deck_over(tile) {
            let top = f.deck_faces(k).1;
            return if f.decks[k].span == SPAN && (top - p.z).abs() <= CLIMB && self.sees_plot(x, y, top) { Work::Lift }
                else { Work::Wait("Leave those boards in place.") };
        }
        let Some(top) = self.footbridge_top(tile) else { return Work::Wait("The water is too deep for these boards."); };
        if f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile) {
            return Work::Wait("Find a clear square in open water.");
        }
        let from = self.player_place();
        let bank = f.tile_of(from);
        let (a, b) = self.plot_middle(bank);
        let height = if let Some(k) = from.checked_sub(f.tiles.len()) {
            if f.decks[k].span != SPAN || f.unborne().contains(&bank) { return Work::Wait("Work from a firm bank or supported boards."); }
            f.deck_faces(k).1
        } else {
            if !dry_bank(f, bank) || self.watery(p.x, p.y) { return Work::Wait("Work from a firm bank or supported boards."); }
            f.ground[bank]
        };
        let edge = if from == bank { f.bare_in(bank, 0.5 + (x - a) * 0.499, 0.5 + (y - b) * 0.499) } else { height };
        if (top - edge).abs() > CLIMB || (top - height).abs() > CLIMB || (top - p.z).abs() > CLIMB
            || f.ceil[tile].smaller(f.ceil[bank]) - top.larger(height) < HEAD || !self.sees_plot(x, y, top) {
            return Work::Wait("Find a bank low enough to step onto the boards.");
        }
        Work::Lay(top)
    }

    pub(super) fn footbridge_offer(&self) -> Option<(Target, Prompt)> {
        let tile = self.footbridge_tile()?;
        let (x, y) = self.plot_middle(tile);
        let (text, ok) = match self.footbridge_plan(tile) {
            Work::Lay(_) => {
                let (wood, cost) = (self.player.craft.store.of(Stuff::Wood), bridge_wood());
                (format!("Lay lake boards\n{wood}/{cost} loose wood"), wood >= cost)
            }
            Work::Lift => ("Lift lake boards\nSalvage the wood it leaves".into(), true),
            Work::Wait(why) => (format!("Lake footbridge\n{why}"), false),
        };
        Some((Target::Plot(tile), Prompt { text, x, y, ok }))
    }

    pub(super) fn footbridge_work(&mut self, tile: usize) -> bool {
        if self.footbridge_tile() != Some(tile) { return false; }
        let (x, y) = self.plot_middle(tile);
        match self.footbridge_plan(tile) {
            Work::Lay(top) if self.stock_used(Stuff::Wood, bridge_wood()) => {
                self.lay_paid_boards(x, y, top, SPAN);
                self.say("The lake boards hold. Step out to lay the next section.");
            }
            Work::Lift => {
                self.deck_breaks(tile);
                self.say("The lake boards come free. Gather the wood from the bank.");
            }
            _ => return true,
        }
        self.emit(Ev::Bar, x, y, 0.);
        self.noise(x, y, noise::BAR, true);
        true
    }

    pub(crate) fn footbridge_brief(&self) -> (Option<(f32, f32)>, String) {
        let route = island_crossing(self);
        let cost = bridge_wood();
        let note = if let Some((_, _, n)) = route {
            format!("Crouch at the marked bank and look down at the water. Lay {n} sections to the island for {cost} wood each.")
        } else {
            format!("Crouch at a low bank and look down. Lay lake boards for {cost} wood per section.")
        };
        (route.map(|(bank, _, _)| self.plot_middle(bank)), note)
    }
}

fn dry_bank(f: &Floor, i: usize) -> bool { f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 }

/// A hint to a straight crossing from the north bank, independent of ice or existing boards.
fn island_crossing(w: &World) -> Option<(usize, usize, i32)> {
    let f = &w.floor;
    let (a, b, r) = crate::country::ISLE;
    let dry = |i| {
        let (x, y) = w.plot_middle(i);
        dry_bank(f, i) && !w.watery(x, y)
    };
    let mut best = None;
    for x in (a - r).ceil() as i32..(a + r).floor() as i32 {
        let ix = x as f32 + 0.5;
        let Some(y) = ((b - r).floor() as i32..b as i32).find(|&y| {
            let iy = y as f32 + 0.5;
            (ix - a).hypotenuse(iy - b) < r && dry(f.idx(ix, iy))
        }) else { continue };
        let isle = f.idx(ix, y as f32 + 0.5);
        let Some(mut height) = w.footbridge_top(isle - f.w as usize) else { continue };
        let reaches = |at: usize, top: f32, v: f32| {
            let side = f.bare_in(at, 0.5, v);
            (f.ground[at] - top).abs() <= CLIMB && (side - top).abs() <= CLIMB
        };
        if !reaches(isle, height, 0.001) { continue; }
        for n in 1..=SURVEY_REACH {
            let wet = f.idx(ix, (y - n) as f32 + 0.5);
            let Some(top) = w.footbridge_top(wet) else { break; };
            if (top - height).abs() > CLIMB { break; }
            height = top;
            let bank = f.idx(ix, (y - n - 1) as f32 + 0.5);
            if !dry(bank) { continue; }
            if reaches(bank, top, 0.999) && best.is_none_or(|(_, _, old)| n < old) { best = Some((bank, isle, n)); }
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Phase, heights::Go, road_orders::Project, sky::Weather};
    use super::super::tests::{crouch, face, walk, yard};

    fn aim_boards(w: &mut World, to: (f32, f32), take: bool) -> Input {
        let aim = Some((to.1 - w.player.y).arctangent2(to.0 - w.player.x));
        let look = Input { aim, pitch: -0.5, ..Default::default() };
        w.step(&look);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with(if take { "Lift lake boards" } else { "Lay lake boards" })), "{:?}", w.prompt);
        Input { use_: true, ..look }
    }

    #[test]
    fn the_marked_bank_stays_out_of_the_inlet_current() {
        let mut w = yard(61);
        w.sky.fix(Some(Weather { hour: 12., warm: 14., ..Default::default() }));
        let wet = (89.5, 35.5);
        assert!(w.watery(wet.0, wet.1));
        let (x, y) = w.project_brief(Project::Footbridge).unwrap().at.expect("seed 61 has another bank clear of the inlet");
        assert!(!w.watery(x, y));
        let to = (x, y + 1.);
        face(&mut w, (x, y), to);
        crouch(&mut w);
        w.player.craft.store.add(Stuff::Wood, bridge_wood());
        let input = aim_boards(&mut w, to, false);
        w.step(&input);
        assert!(w.floor.deck_over(w.floor.idx(to.0, to.1)).is_some());
        w.finish_ahead();
    }

    #[test]
    fn the_north_bank_carries_a_paid_walk_to_the_island_through_a_reload() {
        let mut w = yard(7);
        w.sky.fix(Some(Weather { hour: 12., warm: 14., ..Default::default() }));
        w.lab_ice(0.);
        let (bank, isle, n) = island_crossing(&w).expect("seed 7 has a crossing to the island");
        let bank_at = w.plot_middle(bank);
        let tiles: Vec<_> = (1..=n).map(|k| bank + k as usize * w.floor.w as usize).collect();
        let water: Vec<_> = tiles.iter().map(|&i| w.floor.water_at(i).unwrap()).collect();
        assert!(tiles.iter().any(|&i| w.deep_water(i)), "the span must cover water that cannot be waded");
        assert_eq!(w.project_brief(Project::Footbridge).unwrap().at, Some(bank_at));

        let first = w.plot_middle(tiles[0]);
        face(&mut w, bank_at, first);
        crouch(&mut w);
        let aim = Some(w.player.face);
        w.step(&Input { aim, pitch: -0.5, use_: true, ..Default::default() });
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("0/")), "{:?}", w.prompt);
        assert!(w.floor.deck_over(tiles[0]).is_none());

        let cost = bridge_wood();
        let mut left = n as u16 * cost;
        w.player.craft.store.add(Stuff::Wood, left);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), left);
        let mut from = bank;
        for &tile in &tiles {
            let to = w.plot_middle(tile);
            let input = aim_boards(&mut w, to, false);
            w.step(&input);
            left -= cost;
            assert_eq!(w.player.craft.store.of(Stuff::Wood), left);
            let deck = w.floor.deck_over(tile).expect("Use lays a real timber deck");
            let place = w.floor.tiles.len() + deck;
            assert_eq!(w.floor.decks[deck].span, SPAN);
            assert_eq!(w.floor.feet(from, place), Go::Walk);
            assert_eq!(w.floor.feet(place, from), Go::Walk);
            assert!(!w.floor.unborne().contains(&tile));
            walk(&mut w, to);
            assert_eq!(w.player_place(), place);
            assert!(!w.player.motion.swim);
            from = place;
        }
        let island_at = w.plot_middle(isle);
        assert_eq!(w.floor.feet(from, isle), Go::Walk);
        walk(&mut w, island_at);
        assert_eq!(w.player_place(), isle);
        assert!(tiles.iter().zip(water).all(|(&i, z)| w.floor.water_at(i) == Some(z)));
        let cut = tiles[tiles.len() / 2];
        let id = w.floor.things.iter().find(|t| !t.gone && w.floor.idx(t.x, t.y) == cut && t.kind == crate::map::ThingKind::Boards).unwrap().id;
        w.lab_wear(id, 0.7);
        let remain = w.prop(id).unwrap().body.left as usize;
        assert!((1..cost as usize).contains(&remain));
        let cut_at = w.plot_middle(cut);
        w.finish_ahead();
        let mut back = World::resume(&w.save_exact()).expect("wood, water and damage keep through an exact save");
        assert_eq!(back.player_place(), isle);
        assert_eq!(back.prop(id).unwrap().body.left as usize, remain);
        assert!(back.floor.unborne().is_empty());

        // Water underneath the deck is not a bearing and cannot hold a section by itself.
        let mut alone = back.clone();
        for &tile in tiles.iter().filter(|&&tile| tile != cut) { alone.deck_breaks(tile); }
        assert!(alone.floor.unborne().contains(&cut));
        for _ in 0..60 {
            if alone.floor.deck_over(cut).is_none() { break; }
            alone.step(&Input::default());
        }
        assert!(alone.floor.deck_over(cut).is_none());
        alone.finish_ahead();

        back.step(&Input { low: true, ..Default::default() });
        for _ in 0..24 { back.step(&Input::default()); }
        assert_eq!(back.player.motion.bend, 0.);
        for &tile in tiles.iter().rev() {
            let at = back.plot_middle(tile);
            walk(&mut back, at);
            assert!(!back.player.motion.swim);
        }
        walk(&mut back, bank_at);
        assert_eq!(back.player_place(), bank);
        back.lab_under();
        back.phase = Phase::Play;
        back.lab_up();
        back.phase = Phase::Play;
        assert!(tiles.iter().all(|&tile| back.floor.deck_over(tile).is_some()));
        assert_eq!(back.prop(id).unwrap().body.left as usize, remain);
        let before = back.plot_middle(cut - back.floor.w as usize);
        face(&mut back, before, cut_at);
        crouch(&mut back);
        let lift = aim_boards(&mut back, cut_at, true);
        let mut took = back.clone();
        took.step(&lift);
        assert!(took.floor.deck_over(cut).is_none() && took.floor.things[id].gone);
        took.finish_ahead();

        let free = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Wood).count()
            + w.lost.iter().flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Wood).count();
        let was = free(&back);
        let (target, _) = back.target().expect("the damaged boards are within reach");
        back.use_target(target);
        assert!(back.floor.deck_over(cut).is_none());
        assert!(back.floor.things[id].gone);
        assert_eq!(free(&back) - was, remain, "the cut releases just the timber still on the deck");
        back.audit().unwrap();
        back.finish_ahead();
        println!("Seed 7 crossed from {bank_at:?} to {island_at:?} on {n} sections at {cost} wood each.");
    }
}
