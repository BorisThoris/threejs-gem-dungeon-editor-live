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
pub(crate) mod tests {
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

    pub(crate) fn cut_and_gather(w: &mut World, want: usize, stops: usize) -> usize {
        let dry = w.floor.steps(at(w));
        let mut all = sites(w);
        all.retain(|&i| approach(w, i, &dry).is_some());
        all.sort_by_key(|&i| (dry[i], i));
        let mut visits = 0;
        for i in all.into_iter().take(stops) {
            let from = approach(w, i, &dry).unwrap();
            walk_to_square(w, from);
            cut(w, i);
            let center = middle(w, i);
            walk(w, center);
            wait(w, 120);
            visits += 1;
            if leaf(w) >= want { break; }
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
        let visits = cut_and_gather(&mut w, REEDS as usize, 6);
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

    fn place_for_nursery(w: &mut World) -> Option<((f32, f32), (f32, f32))> {
        let dry = w.floor.steps(GATE);
        for i in sites(w) {
            let next: Vec<_> = w.floor.beside(i).filter(|&j| dry[j] < u16::MAX && w.floor.tiles[j] == Tile::Floor
                && w.floor.feet(j, i) == crate::heights::Go::Walk).collect();
            let to = middle(w, i);
            for j in next {
                let from = middle(w, j);
                w.lab_stand(from.0, from.1);
                w.player.face = aim(w, to);
                w.player.motion.bend = 1.;
                w.sim.pitch = -0.75;
                if w.reed_nursery_offer().is_some_and(|(tile, p)| tile == i && p.text.starts_with("Mark a reed nursery")) {
                    return Some((from, to));
                }
            }
        }
        None
    }

    #[test]
    fn each_sampled_shore_has_a_walkable_place_to_mark_a_reed_nursery() {
        use super::super::nursery::{STAKE, wood};
        assert!(gem_matter::plan(STAKE).slots.iter().all(|s| s.stuff == Stuff::Wood));
        assert!(wood() <= crate::tuning::craft::STORE_HOLDS);
        for seed in [0, 1, 7, 19, 25, 61, 93, u32::MAX] {
            let mut w = yard(seed);
            assert!(place_for_nursery(&mut w).is_some(), "seed {seed}: no dry reed row with a walking approach");
            w.finish_ahead();
        }
    }

    #[test]
    fn a_marked_reed_bed_pays_for_cuttings_again_after_the_yard_wakes() {
        use super::super::nursery::{is_marker, wood};
        use crate::tuning::reed_nursery::{CUTTINGS, CUT_HEADS, ROOTS};
        let mut w = yard(7);
        let (from, to) = place_for_nursery(&mut w).expect("a reachable reed row");
        let face_from = |w: &mut World, from: (f32, f32), to| {
            w.lab_stand(from.0, from.1);
            let face = aim(w, to);
            tick(w, Input { aim: Some(face), pitch: -0.75, low: true, ..Default::default() });
            for _ in 0..24 { tick(w, Input { aim: Some(face), pitch: -0.75, ..Default::default() }); }
            face
        };
        let use_from = |w: &mut World, from, to| {
            let face = face_from(w, from, to);
            tick(w, Input { aim: Some(face), pitch: -0.75, use_: true, ..Default::default() });
        };
        use_from(&mut w, from, to);
        assert!(w.floor.things.iter().all(|t| !is_marker(t)), "a marker costs real wood");
        w.lab_store(Stuff::Wood, wood());
        use_from(&mut w, from, to);
        let marker = w.floor.things.iter().find(|t| is_marker(t)).expect("Use should place one stake").id;
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        assert!(!w.floor.things[marker].solid);
        let stake = (w.floor.things[marker].x, w.floor.things[marker].y);
        let replant = |w: &mut World, price| {
            let face = face_from(w, from, stake);
            let mut stood = w.clone();
            let input = Input { aim: Some(face), pitch: -0.75, ..Default::default() };
            tick(&mut stood, input);
            tick(w, Input { use_: true, ..input });
            // The same frame may finish picking up grains as well as paying for cuttings.
            assert_eq!(leaf(w) + price, leaf(&stood));
            stood.finish_ahead();
        };
        println!("Seed 7: mark {to:?} from {from:?}, stake on the bank at {stake:?}.");
        let row = w.marked_reed_row(&w.floor.things[marker]).unwrap();
        let cut_row = |w: &mut World| {
            let dry = w.floor.steps(GATE);
            for tile in row {
                let j = approach(w, tile, &dry).unwrap_or(tile);
                let from = middle(w, j);
                w.lab_stand(from.0, from.1);
                cut(w, tile);
                walk(w, middle(w, tile));
                wait(w, 45);
            }
        };
        let heads = |w: &World, i| w.touched(i).gone & w.shore_reed_heads(i, Sort::Reed);
        let spent = |w: &World| row.into_iter().map(|i| heads(w, i).count_ones()).sum::<u32>();
        let leaf_before = leaf(&w);
        cut_row(&mut w);
        let cut = spent(&w);
        let all_cut = harvested(&w);
        let gathered = leaf(&w) - leaf_before;
        assert!(cut >= CUT_HEADS && gathered >= usize::from(CUTTINGS), "{cut} marked heads cut and {gathered} leaf picked up");

        assert!(!w.floor.things[marker].gone, "harvesting the row should leave the bank stake standing");
        replant(&mut w, usize::from(CUTTINGS));
        let start = w.floor.things[marker].t;
        assert!(start > ROOTS - 1. && start <= ROOTS, "{:?}", w.prompt);
        replant(&mut w, 0);

        w.sky.fix(Some(Weather { warm: -1., ..FAIR }));
        let cold = w.floor.things[marker].t;
        wait(&mut w, 120);
        assert_eq!(w.floor.things[marker].t, cold);
        let mut flooded = w.clone();
        flooded.sky.fix(Some(FAIR));
        flooded.lab_pour(Stuff::Water, to.0, to.1);
        assert!(flooded.doused_at(to.0, to.1));
        tick(&mut flooded, Input::default());
        assert_eq!(flooded.floor.things[marker].t, cold);
        flooded.finish_ahead();
        bring_above(&mut w);
        assert_eq!((w.floor.things[marker].t, spent(&w)), (cold, cut));
        w.sky.fix(Some(FAIR));
        wait(&mut w, (ROOTS * 60.) as usize + 8);
        assert_eq!(spent(&w), 0);
        assert!(harvested(&w) >= all_cut - cut as usize, "untended roots are still spent");

        let before = leaf(&w);
        cut_row(&mut w);
        let gathered_again = leaf(&w) - before;
        assert!(gathered_again > usize::from(CUTTINGS), "replanting yielded {gathered_again} physical cuttings");
        assert!(spent(&w) >= CUT_HEADS);
        replant(&mut w, usize::from(CUTTINGS));
        assert!(w.floor.things[marker].t > 0.);
        println!("{cut} heads cut, {gathered} leaf picked up and {gathered_again} picked up on the next crop.");
        patch_with_harvest(&mut w);
        w.audit().unwrap();
        w.finish_ahead();
    }

    fn crouch_before_orra(w: &mut World) -> Input {
        use crate::map::{MobKind, SOLID, Tile};
        let smith = w.mobs.iter().find(|m| m.kind == MobKind::Smith && !m.gone).unwrap();
        let (x, y) = (smith.x, smith.y);
        let from = (0..16).map(|i| smith.face + i as f32 * 0.4)
            .map(|a| (x + a.cosine() * 1.1, y + a.sine() * 1.1))
            .find(|&(a, b)| w.floor.tile(a, b) == Tile::Floor && w.floor.flags[w.floor.idx(a, b)] & SOLID == 0).unwrap();
        w.lab_stand(from.0, from.1);
        let face = aim(w, (x, y));
        let see = Input { aim: Some(face), ..Default::default() };
        tick(w, Input { use_: true, ..see });
        tick(w, Input { low: true, ..see });
        for _ in 0..24 { tick(w, see); }
        see
    }

    fn patch_with_harvest(w: &mut World) {
        use crate::gear::Gear;
        w.player.gear = Gear::worn_to(0., true, false);
        w.player.arms.lining = crate::arsenal::outfit::REED;
        w.player.clothe();
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let p = gem_matter::plan(*f);
        let gap = p.slots.iter().enumerate().find(|&(i, s)| s.plate() && body.skin[i].held).unwrap().0;
        body.drop(&p.slots[gap], gap);
        let see = crouch_before_orra(w);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Patch the Reed mantle")), "{:?}", w.prompt);
        let before = leaf(w);
        tick(w, Input { use_: true, ..see });
        assert!(w.player.gear.plates.as_ref().unwrap().1.skin[gap].held);
        assert_eq!(leaf(w), before - 1);
        w.finish_ahead();
        let mut saved = World::resume(&w.save_exact()).unwrap();
        assert_eq!(leaf(&saved), before - 1);
        assert!(saved.player.gear.plates.as_ref().unwrap().1.skin[gap].held);
        saved.finish_ahead();
    }

    #[test]
    fn gathered_reeds_make_and_extend_one_mantle_that_goes_below() {
        use crate::{arsenal::outfit::REED, coat_repair::reed_weave_cost};

        let mut w = yard(7);
        let price = usize::from(reed_weave_cost());
        assert!(price > 0 && price < crate::tuning::craft::STORE_HOLDS as usize);
        let seen = crouch_before_orra(&mut w);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.starts_with("Weave a Reed mantle")), "{:?}", w.prompt);
        tick(&mut w, Input { use_: true, ..seen });
        assert!(w.player.gear.plates.is_none());

        w.lab_stand(GATE.0, GATE.1);
        let visits = cut_and_gather(&mut w, price + 8, 40);
        let picked = leaf(&w);
        assert!(picked >= price + 8, "the Shore gave {picked} leaf in {visits} stops, compared to a price of {price}");
        assert_eq!(picked + loose(&w), harvested(&w));
        let seen = crouch_before_orra(&mut w);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Weave a Reed mantle")), "{:?}", w.prompt);
        let before = leaf(&w);
        tick(&mut w, Input { use_: true, ..seen });
        assert_eq!(w.player.arms.lining, REED);
        let skin = |w: &World| w.player.gear.plates.as_ref().unwrap().1.skin.clone();
        let pressed = |w: &World| skin(w).iter().filter(|s| s.held && s.stuff == Stuff::Leaf).count();
        assert_eq!((leaf(&w), pressed(&w)), (before - price, price));
        assert!(w.player.gear.armour() > 0. && w.player.gear.armour() < 0.2);
        let mut struck = w.clone();
        assert_eq!(struck.turned_aside(1, w.player.x + 1., w.player.y), 0);
        assert!(struck.player.gear.plates.is_none(), "one raw layer takes the blow and breaks");
        struck.finish_ahead();

        tick(&mut w, seen);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Patch the Reed mantle")), "{:?}", w.prompt);
        tick(&mut w, Input { use_: true, ..seen });
        assert_eq!((leaf(&w), pressed(&w)), (0, before));
        let fitted = skin(&w);
        w.audit().unwrap();
        w.finish_ahead();
        for text in [w.checkpoint_now(), w.save_exact()] {
            let mut back = World::resume(&text).expect("the paid layers survive together");
            assert_eq!(skin(&back), fitted);
            assert_eq!(leaf(&back), 0);
            back.lab_under();
            assert_eq!(skin(&back), fitted, "the same mantle can go below before the keeper's chest is used");
            back.finish_ahead();
        }
        bring_above(&mut w);
        assert_eq!(skin(&w), fitted);
        let keeper = w.floor.things.iter().find(|t| crate::locker::is_locker(t)).unwrap();
        let (x, y) = (keeper.x, keeper.y);
        w.lab_stand(x, y + 0.65);
        assert!(w.locker_choices().iter().any(|(a, s)| *a == crate::locker::Locker::Plates && s == "Reed mantle"));
        assert!(w.use_locker(crate::locker::Locker::Plates));
        let (seal, name) = w.locker_contents().into_iter().next().unwrap();
        assert_eq!(name, "Reed mantle");
        assert!(w.use_locker(seal));
        assert_eq!(skin(&w), fitted);
        println!("Seed 7 supplied {before} leaf in {visits} stops. Orra used {price} in the first layer and {} in the next patch.", before - price);
        w.finish_ahead();
    }

    #[test]
    fn a_retained_yard_carries_reed_mulch_from_the_shore_to_one_cold_crop() {
        use super::super::{PICKED, REED_MULCH, planted};
        let mut w = funded_retained_yard();
        let shores = w.floor.steps(GATE);
        cut_and_gather(&mut w, REEDS as usize, 6);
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
