//! Ripe reed heads on the southern shore. Cutting them loose leaves the ground bare where they stood.

use crate::World;
use crate::blades::BLADES;
use crate::ether::{Grain, Mind};
use crate::green::{Sort, leaf_rgb};
use crate::land::Spot;
use crate::map::Tile;
use crate::tuning::ether::GRAINS_MAX;
use gem_matter::Stuff;

// Every third reed bears a brown head, as drawn in the grass.
const HEADS: u64 = {
    let (mut heads, mut bit) = (0, 1);
    while bit < BLADES { heads |= 1 << bit; bit += 3; }
    heads
};

impl World {
    pub(crate) fn shore_reed_heads(&self, tile: usize, sort: Sort) -> u64 {
        if sort == Sort::Reed && self.garden_work_here() && self.floor.tiles[tile] == Tile::Floor
            && self.floor.room_at[tile] == Spot::Marsh as i16 { HEADS } else { 0 }
    }

    /// One actual cutting heads back towards the person who cut it. It is not the dust that drifts into litter.
    pub(crate) fn drop_shore_reed(&mut self, x: f32, y: f32, high: f32) -> bool {
        if self.grains.len() >= GRAINS_MAX { return false; }
        let v = ((self.player.x - x) * 0.4, (self.player.y - y) * 0.4, 1.35);
        self.free(Grain::chip((x, y, 0.1 + 0.6 * high), Mind::Fly, v, Stuff::Leaf, leaf_rgb(Sort::Reed)).splinter());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input, Phase};
    use crate::garden::GATE;
    use crate::map::ThingKind;
    use crate::sky::Weather;
    use crate::tuning::{garden_work::REEDS, road};
    use gem_matter::same::Same;

    const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 0., warm: 14. };

    fn yard(seed: u32) -> World {
        let mut w = World::above_as(seed, Delver::ALL[0], 2, crate::home::Home { road: true, ..Default::default() }, Default::default());
        w.sky.fix(Some(FAIR));
        w
    }

    fn middle(w: &World, i: usize) -> (f32, f32) { ((i % w.floor.w as usize) as f32 + 0.5, (i / w.floor.w as usize) as f32 + 0.5) }
    fn at(w: &World) -> (f32, f32) { (w.player.x, w.player.y) }
    fn aim(w: &World, to: (f32, f32)) -> f32 { (to.1 - w.player.y).arctangent2(to.0 - w.player.x) }
    fn leaf(w: &World) -> usize { w.player.craft.store.of(Stuff::Leaf) as usize }
    fn loose(w: &World) -> usize { w.grains.iter().filter(|g| g.stuff == Stuff::Leaf && g.stays()).count() }

    fn harvested(w: &World) -> usize {
        w.green.touched.iter().map(|t| (t.gone & w.shore_reed_heads(t.tile as usize, w.green.tufts[t.tile as usize].sort)).count_ones() as usize).sum()
    }

    fn sites(w: &World) -> Vec<usize> {
        let dry = w.floor.steps(GATE);
        w.green.tufts.iter().enumerate().filter(|&(i, t)| t.sort == Sort::Reed && w.floor.room_at[i] == Spot::Marsh as i16
            && dry[i] < u16::MAX && w.floor.tiles[i] == Tile::Floor && t.high > 0.7 && !{ let (x, y) = middle(w, i); w.watery(x, y) })
            .map(|(i, _)| i).collect()
    }

    fn approach(w: &World, i: usize, dry: &[u16]) -> Option<usize> {
        w.floor.beside(i).filter(|&j| dry[j] < u16::MAX && w.floor.tiles[j] == Tile::Floor
            && w.floor.feet(j, i) == crate::heights::Go::Walk).min_by_key(|&j| dry[j])
    }

    fn tick(w: &mut World, input: Input) { w.step(&input); w.events.clear(); }
    fn wait(w: &mut World, ticks: usize) { for _ in 0..ticks { tick(w, Input::default()); } }

    #[track_caller]
    fn walk(w: &mut World, to: (f32, f32)) {
        for _ in 0..140 {
            let (x, y) = at(w);
            if (to.0 - x).hypotenuse(to.1 - y) < 0.13 { return; }
            let a = aim(w, to);
            tick(w, Input { aim: Some(a), mx: a.cosine(), my: a.sine(), ..Default::default() });
        }
        panic!("could not walk to {to:?} from {:?}", at(w));
    }

    fn walk_to_square(w: &mut World, tile: usize) {
        let toward = w.floor.steps(middle(w, tile));
        for _ in 0..180 {
            let here = w.floor.idx(w.player.x, w.player.y);
            if here == tile { return; }
            let next = w.floor.beside(here).filter(|&j| w.floor.tiles[j] == Tile::Floor && w.floor.feet(here, j) == crate::heights::Go::Walk
                && toward[j] < toward[here]).min_by_key(|&j| toward[j]).expect("a dry step towards the garden or Shore");
            walk(w, middle(w, next));
        }
        panic!("the dry route never reached {:?}", middle(w, tile));
    }

    fn cut(w: &mut World, i: usize) {
        let face = aim(w, middle(w, i));
        let was = harvested(w);
        for turn in 0..48 {
            tick(w, Input { aim: Some(face), pitch: -0.5, attack: turn == 0, ..Default::default() });
            if harvested(w) > was { return; }
        }
    }

    fn cut_and_gather(w: &mut World) -> usize {
        let dry = w.floor.steps(at(w));
        let mut all = sites(w);
        all.retain(|&i| approach(w, i, &dry).is_some());
        all.sort_by_key(|&i| (dry[i], i));
        let mut visits = 0;
        for i in all.into_iter().take(6) {
            let from = approach(w, i, &dry).unwrap();
            walk_to_square(w, from);
            cut(w, i);
            let center = middle(w, i);
            walk(w, center);
            wait(w, 120);
            visits += 1;
            if leaf(w) >= REEDS as usize { break; }
        }
        visits
    }

    #[test]
    fn reached_shore_has_more_than_enough_ripe_reeds_for_a_crop() {
        let mut fewest = (usize::MAX, 0);
        for seed in gem_asked::seeds(24).chain([7, u32::MAX]) {
            let w = yard(seed);
            let ripe = sites(&w).iter().map(|&i| w.shore_reed_heads(i, Sort::Reed).count_ones() as usize).sum::<usize>();
            assert!(ripe >= REEDS as usize, "seed {seed}: only {ripe} heads along the dry shore");
            if (ripe, seed) < fewest { fewest = (ripe, seed); }
        }
        let (ripe, seed) = fewest;
        let mut w = yard(seed);
        w.lab_stand(GATE.0, GATE.1);
        let visits = cut_and_gather(&mut w);
        println!("seed {seed} had the fewest reachable heads among 26 yards ({ripe}); gathered {} leaf, with {visits} reed-bed stops", leaf(&w));
        assert!(leaf(&w) >= REEDS as usize, "seed {seed}: starter sword collected {} leaf", leaf(&w));
    }

    #[test]
    fn shore_cuttings_wait_for_pickup_while_decorative_leaves_become_litter() {
        let mut w = yard(7);
        let all = sites(&w);
        let i = all[0];
        let approaches = w.floor.steps(GATE);
        let from = approach(&w, i, &approaches).unwrap();
        let (x, y) = middle(&w, from);
        w.lab_stand(x, y);
        cut(&mut w, i);
        let cuttings = harvested(&w);
        assert!(cuttings > 0, "an ordinary swing should cut standing reed heads");
        assert_eq!((leaf(&w), loose(&w)), (0, cuttings));

        let safe = crate::land::START;
        w.lab_stand(safe.0, safe.1);
        let litter = w.litter_at(safe.0, safe.1);
        let dust = Grain::dust(safe.0, safe.1, 0.1, (0., 0., 0.), Stuff::Leaf, [110, 150, 65]);
        w.free(dust);
        assert!(!w.would_reel(safe, 0.2), "even Draw leaves decorative leaves alone");
        wait(&mut w, 120);
        assert_eq!(leaf(&w), 0);
        assert!(w.litter_at(safe.0, safe.1) > litter);
        assert_eq!(loose(&w), cuttings);

        wait(&mut w, 60 * 35);
        w.finish_ahead();
        w = World::resume(&w.save_exact()).unwrap();
        assert_eq!((leaf(&w), loose(&w), harvested(&w)), (0, cuttings, cuttings));
        w.lab_stand(x, y);
        let to = middle(&w, i);
        walk(&mut w, to);
        wait(&mut w, 120);
        let first = leaf(&w);
        assert_eq!(first + loose(&w), cuttings);
        let dry = w.floor.steps(GATE);
        for _ in 0..cuttings {
            let Some(g) = w.grains.iter().find(|g| g.stuff == Stuff::Leaf && g.stays()) else { break };
            let (to, tile) = ((g.x, g.y), w.floor.idx(g.x, g.y));
            assert!(dry[tile] < u16::MAX && !w.watery(to.0, to.1), "a harvested reed fell outside the dry route at {to:?}");
            walk_to_square(&mut w, tile);
            walk(&mut w, to);
            wait(&mut w, 120);
        }
        assert_eq!((leaf(&w), loose(&w)), (cuttings, 0));
        w.lab_stand(x, y);
        cut(&mut w, i);
        wait(&mut w, 120);
        assert_eq!((leaf(&w), loose(&w), harvested(&w)), (cuttings, 0, cuttings));
        println!("seed 7: {first} of the {cuttings} saved cuttings came in on the first walk, followed by {} from the bank", cuttings - first);
        assert_eq!(w.player.craft.store.room(Stuff::Leaf), crate::tuning::craft::STORE_HOLDS - cuttings as u16);
        assert!(Stuff::Leaf.hone().is_none());
        w.audit().unwrap();
    }

    #[test]
    fn a_leaf_fragment_on_its_way_keeps_its_ether_and_earns_no_stock_after_reload() {
        let mut w = yard(7);
        let (x, y) = at(&w);
        w.free(Grain::dust(x, y, 0.3, (0., 0., 0.), Stuff::Leaf, [110, 150, 65]).worthy(0.75));
        for _ in 0..120 {
            if w.grains.iter().any(|g| g.stuff == Stuff::Leaf && g.mind == Mind::Reel && g.worth == 0.75) { break; }
            tick(&mut w, Input::default());
        }
        assert_eq!((w.sim.salvaging.of(Stuff::Leaf), leaf(&w)), (0, 0));
        let ether = w.player.ether;
        w.finish_ahead();
        w = World::resume(&w.save_exact()).unwrap();
        assert!(w.grains.iter().any(|g| g.stuff == Stuff::Leaf && g.mind == Mind::Reel && g.worth == 0.75));
        let mut leaving = w.clone();
        leaving.purse_fills();
        assert_eq!((leaving.player.ether, leaf(&leaving)), (ether + 0.75, 0));
        wait(&mut w, 120);
        assert_eq!((w.player.ether, leaf(&w)), (ether + 0.75, 0));
    }

    fn funded_retained_yard() -> World {
        let mut old = World::above(7, Delver::ALL[0]);
        old.finish_ahead();
        let mut w = World::resume(&old.save_exact()).unwrap();
        w.sky.fix(Some(FAIR));
        assert!(!w.home.road);
        let lamp = w.floor.things.iter().find(|t| t.kind == ThingKind::Lamppost).unwrap();
        let (to, (dx, dy)) = ((lamp.x, lamp.y), lamp.out());
        w.lab_stand(to.0 + dx, to.1 + dy);
        w.lab_store(Stuff::Wood, road::WOOD + crate::tuning::garden_work::WOOD);
        let face = aim(&w, to);
        tick(&mut w, Input { aim: Some(face), use_: true, ..Default::default() });
        assert!(w.home.road, "use at the lamp should fund the signs on the retained yard");
        w
    }

    fn bring_above(w: &mut World) {
        w.lab_under();
        w.phase = Phase::Play;
        wait(w, 60);
        w.finish_ahead();
        *w = World::resume(&w.save_exact()).unwrap();
        w.lab_up();
        w.phase = Phase::Play;
    }

    #[test]
    fn a_retained_yard_carries_reed_mulch_from_the_shore_to_one_cold_crop() {
        use super::super::{PICKED, REED_MULCH, planted};
        let mut w = funded_retained_yard();
        let shores = w.floor.steps(GATE);
        cut_and_gather(&mut w);
        let held = leaf(&w);
        assert!(held >= REEDS as usize, "starter sword collected {held} loose leaf");
        let spent_roots = harvested(&w);
        assert_eq!(loose(&w) + held, spent_roots);

        let bed = w.floor.things.iter().find(|t| t.kind == ThingKind::Trellis).unwrap().id;
        let t = &w.floor.things[bed];
        let (to, stand) = ((t.x, t.y), (t.x, t.y + 0.9));
        let tile = w.floor.idx(stand.0, stand.1);
        walk_to_square(&mut w, tile);
        walk(&mut w, stand);
        let use_bed = |w: &mut World, pitch, use_| {
            let face = aim(w, to);
            tick(w, Input { aim: Some(face), pitch, use_, ..Default::default() });
        };
        use_bed(&mut w, 0., true);
        let original = w.floor.things[bed].t;
        assert!(original > 0. && w.floor.things[bed].v == 0);
        w.sky.fix(Some(Weather { warm: -1., ..FAIR }));
        for _ in 0..60 { use_bed(&mut w, 0., false); }
        assert_eq!(w.floor.things[bed].t, original);

        let face = aim(&w, to);
        tick(&mut w, Input { aim: Some(face), pitch: -0.75, low: true, ..Default::default() });
        for _ in 0..24 { use_bed(&mut w, -0.75, false); }
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("Lay reed mulch")), "{:?}", w.prompt);
        use_bed(&mut w, -0.75, true);
        assert_eq!((w.floor.things[bed].v, leaf(&w)), (REED_MULCH, held - REEDS as usize));
        use_bed(&mut w, -0.75, false);
        use_bed(&mut w, -0.75, true);
        assert_eq!(leaf(&w), held - REEDS as usize);
        for _ in 0..60 { use_bed(&mut w, 0., false); }
        let warmer = w.floor.things[bed].t;
        assert!(warmer > 0. && warmer < original);

        w.sky.fix(Some(Weather { warm: -5., ..FAIR }));
        for _ in 0..60 { use_bed(&mut w, 0., false); }
        assert_eq!(w.floor.things[bed].t, warmer);
        let mut flood = w.clone();
        flood.sky.fix(Some(FAIR));
        let (x, y) = planted(&flood.floor.things[bed]);
        flood.lab_pour(Stuff::Water, x, y);
        assert!(flood.doused_at(x, y));
        use_bed(&mut flood, 0., false);
        assert!(flood.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("flooded")), "{:?}", flood.prompt);
        assert_eq!(flood.floor.things[bed].t, warmer);

        bring_above(&mut w);
        assert_eq!((w.floor.things[bed].v, w.floor.things[bed].t, harvested(&w)), (REED_MULCH, warmer, spent_roots));
        assert_eq!(w.floor.steps(GATE), shores);
        w.sky.fix(Some(Weather { warm: -1., ..FAIR }));
        w.lab_stand(stand.0, stand.1);
        for _ in 0..=(crate::tuning::garden_work::EARLY * 60.) as usize { use_bed(&mut w, 0., false); }
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Tend the herb")));
        use_bed(&mut w, 0., true);
        for _ in 0..=(crate::tuning::garden_work::LATE * 60.) as usize + 3 { use_bed(&mut w, 0., false); }
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Brew a Potion")));
        let potions = |w: &World| w.player.items.iter().filter(|i| **i == crate::Item::Healing).count();
        let had = potions(&w);
        use_bed(&mut w, 0., true);
        assert_eq!((potions(&w), w.floor.things[bed].state, w.floor.things[bed].v), (had + 1, PICKED, 0));
        use_bed(&mut w, 0., false);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Wait for a thaw")));
        assert_eq!(harvested(&w), spent_roots);
        println!("seed 7: {held} leaf picked up after {spent_roots} reed heads were cut");
        w.audit().unwrap();
    }
}
