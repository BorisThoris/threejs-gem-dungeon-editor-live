//! A finite outcrop on the open shoulder of the foothills.

use crate::World;
use crate::land::{CRACKED, SKY, Soil, Spot};
use crate::map::{Floor, SOLID, ThingKind, Tile};
use crate::secrets::Ore;
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Figure, Stuff, Zone, plan, pose, sdf::V};

const SEARCH: i32 = 18;
const PATH_SIGHT: i32 = 8;
const CROWN: f32 = 1.8;
const PROSPECT: u8 = 1;
const IRON: usize = 30;

fn middle(x: i32, y: i32) -> (f32, f32) { (x as f32 + 0.5, y as f32 + 0.5) }

/// Outside the courtyard's cracked west wall, on the road towards the hill.
fn trailhead() -> (f32, f32) {
    let (x, y) = CRACKED[0];
    middle(x - 2, y)
}

fn crowns(f: &Floor) -> Vec<(f32, f32)> {
    f.things.iter().filter(|t| !t.gone && crate::green::is_tree(t.kind)).map(|t| (t.x, t.y)).collect()
}

fn clear_crowns(trees: &[(f32, f32)], from: (f32, f32), to: (f32, f32)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = dx * dx + dy * dy;
    trees.iter().all(|&(x, y)| {
        let (x, y) = (x - from.0, y - from.1);
        let along = ((x * dx + y * dy) / len).clamp(0., 1.);
        let (x, y) = (x - dx * along, y - dy * along);
        x * x + y * y >= CROWN * CROWN
    })
}

/// Give the ore a native rock face, a standing room in front and a view from the trail.
pub(crate) fn lay(f: &mut Floor) {
    if !f.is_country() { return; }
    let walked = f.steps(trailhead());
    let trees = crowns(f);
    let (near_x, near_y) = crate::country::CRACK;
    let (near_x, near_y) = (near_x as i32, near_y as i32);
    let dry = |i: usize| f.tiles[i] == Tile::Floor && f.ceil[i] >= SKY && f.flags[i] & SOLID == 0;
    let mut best = None;
    for y in near_y - SEARCH..=near_y + SEARCH {
        for x in near_x - SEARCH..=near_x + SEARCH {
            let wall = (y * f.w + x) as usize;
            if f.tiles[wall] != Tile::Wall || f.soil[wall] != Soil::Rock { continue; }
            for (dx, dy) in crate::building::SIDES {
                let (a, b) = (x + dx, y + dy);
                let front = (b * f.w + a) as usize;
                let room = Spot::Foothills as usize;
                if f.room_at[front] != room as i16 || !dry(front) || walked[front] == u16::MAX
                    || f.ceil[wall] < f.ground[front] + 1.8 || f.beside(front).any(|i| f.tiles[i] == Tile::Water)
                { continue; }
                let (cx, cy) = middle(x, y);
                let at = (cx + dx as f32 * 0.52, cy + dy as f32 * 0.52);
                if f.things.iter().any(|t| !t.gone && (t.x - at.0).hypotenuse(t.y - at.1) < 1.4) { continue; }
                let mut sight = i32::MAX;
                let mut clear = false;
                for sy in b - PATH_SIGHT..=b + PATH_SIGHT {
                    for sx in a - PATH_SIGHT..=a + PATH_SIGHT {
                        if !f.inside(sx, sy) { continue; }
                        let d = (sx - a).abs() + (sy - b).abs();
                        let i = (sy * f.w + sx) as usize;
                        if d > PATH_SIGHT || d >= sight && clear || !dry(i) || walked[i] == u16::MAX || f.soil[i] != Soil::Path { continue; }
                        let point = middle(sx, sy);
                        if crate::nav::clear(f, point.0, point.1, at.0, at.1, true) {
                            sight = sight.smaller(d);
                            clear |= clear_crowns(&trees, point, at);
                        }
                    }
                }
                if sight == i32::MAX { continue; }
                let score = (!clear, (x - near_x).abs() + (y - near_y).abs(), sight, y, x);
                if best.is_none_or(|(was, _, _)| score < was) {
                    best = Some((score, at, (dy as f32).arctangent2(dx as f32)));
                }
            }
        }
    }
    if let Some((_, (x, y), face)) = best {
        let seam = f.add_thing(ThingKind::Ore, x, y, Spot::Foothills as usize);
        (seam.n, seam.face, seam.v) = (Ore::Iron as i32, face, PROSPECT);
    }
}

/// Only a small pocket in the original seam still shows at the surface.
/// The missing grains never belonged to this yard and do not enter its stock.
pub(crate) fn weather(w: &mut World) {
    let Some(t) = w.floor.things.iter().find(|t| is_prospect(t) && !t.gone) else { return };
    let id = t.id;
    let f = Figure::OreIron;
    let p = plan(f);
    let mut parts = Vec::new();
    pose(f, Act::Idle, 0., &mut parts);
    let at = |s: &gem_matter::Slot| {
        let part = &parts[s.part as usize];
        part.at + part.turn.go(s.at)
    };
    let (sum, n) = p.slots.iter().filter(|s| s.zone == Zone::Heart).fold((V::default(), 0), |(sum, n), s| (sum + at(s), n + 1));
    let center = sum * (1. / n.max(1) as f32) + V(0., 0.035, 0.);
    let mut nearby: Vec<_> = p.slots.iter().enumerate().filter(|(_, s)| s.stuff == Stuff::Iron)
        .map(|(i, s)| ((at(s) - center).len(), i)).collect();
    nearby.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
    let mut keep = vec![false; p.slots.len()];
    for &(_, i) in nearby.iter().take(IRON) { keep[i] = true; }
    let mut prop = w.unprop(id);
    for (i, s) in p.slots.iter().enumerate() {
        if !keep[i] { prop.body.drop(s, i); }
    }
    w.props.push(prop);
}

fn is_prospect(t: &crate::map::Thing) -> bool {
    t.kind == ThingKind::Ore && t.room == Spot::Foothills as usize && t.n == Ore::Iron as i32 && t.v == PROSPECT
}

impl World {
    pub fn foothill_iron_at(&self) -> Option<(f32, f32)> {
        let t = self.floor.things.iter().find(|t| is_prospect(t) && !t.gone)?;
        Some((t.x, t.y))
    }

    pub(crate) fn foothill_iron_brief(&self) -> (Option<(f32, f32)>, String) {
        let at = self.foothill_iron_at();
        let notice = if at.is_some() {
            "Bring a pick to the pale seam off the watchtower trail. Orra works the iron you take."
        } else if self.floor.things.iter().any(is_prospect) {
            "The seam is spent. Trade supplies with Bram or bring iron up from below."
        } else {
            "No seam is marked in this yard. Look for one on a fresh funded visit."
        };
        (at, notice.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input, Item, Phase};
    use crate::heights::Go;
    use gem_matter::same::Alike;
    use crate::land::START;
    use crate::map::MobKind;
    use crate::sky::Weather;
    use crate::tuning::village_jobs::{SNARE_IRON, WORK_TICKS};
    use crate::village_jobs::{COLLECT, RESERVE};
    use std::collections::VecDeque;

    fn yard(seed: u32, open: u8, paid: bool) -> World {
        let home = crate::home::Home { road: paid, ..Default::default() };
        World::above_as(seed, Delver::ALL[0], open, home, Default::default())
    }

    fn deposit(w: &World) -> Option<usize> {
        w.floor.things.iter().find(|t| is_prospect(t)).map(|t| t.id)
    }

    fn stand(w: &World, id: usize) -> ((f32, f32), f32) {
        let t = &w.floor.things[id];
        let (dx, dy) = t.out();
        ((t.x + dx * 0.75, t.y + dy * 0.75), (-dy).arctangent2(-dx))
    }

    fn dry_path(w: &World, from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
        let f = &w.floor;
        let tile = |i| middle(i as i32 % f.w, i as i32 / f.w);
        let (from, to) = (f.idx(from.0, from.1), f.idx(to.0, to.1));
        let mut came = vec![usize::MAX; f.tiles.len()];
        came[from] = from;
        let mut queue = VecDeque::from([from]);
        while let Some(i) = queue.pop_front() {
            if i == to { break; }
            for j in f.beside(i) {
                if came[j] != usize::MAX || f.tiles[j] != Tile::Floor || f.flags[j] & SOLID != 0 { continue; }
                let (x, y) = tile(j);
                if w.stream_deep(x, y) > 0.05 || f.feet(i, j) != Go::Walk || f.feet(j, i) != Go::Walk { continue; }
                came[j] = i;
                queue.push_back(j);
            }
        }
        let mut path = vec![tile(to)];
        let mut i = to;
        while i != from {
            assert_ne!(came[i], usize::MAX, "seed {} lost dry path from {:?} to {:?}", f.seed, tile(from), tile(to));
            i = came[i];
            path.push(tile(i));
        }
        path.reverse();
        path
    }

    fn walk(w: &mut World, (x, y): (f32, f32)) {
        for _ in 0..160 {
            let (dx, dy) = (x - w.player.x, y - w.player.y);
            let d = dx.hypotenuse(dy);
            if d < 0.09 { return; }
            let pace = (d * 4.).smaller(1.) / d;
            w.step(&Input { mx: dx * pace, my: dy * pace, aim: Some(dy.arctangent2(dx)), ..Default::default() });
        }
        panic!("walking to ({x}, {y}) stopped at ({}, {}, {})", w.player.x, w.player.y, w.player.z);
    }

    fn stock(w: &World) -> usize { usize::from(w.player.craft.store.of(Stuff::Iron)) }

    fn loose(w: &World) -> usize {
        w.grains.iter().filter(|g| g.stuff == Stuff::Iron).count()
            + w.lost.iter().filter(|l| l.figure == Figure::OreIron).flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Iron).count()
    }

    fn swing(w: &mut World, aim: Input) {
        w.step(&Input { attack: true, ..aim });
        for _ in 0..65 { w.step(&aim); }
    }

    #[test]
    fn an_unsurveyed_paid_yard_has_a_dry_prospect() {
        for seed in [0, 7, 11, 18, 19, 61, 93, u32::MAX] {
            for open in [0, 7] {
                let mut w = yard(seed, open, true);
                let i = deposit(&w).unwrap_or_else(|| panic!("no prospect on seed {seed} with gates {open}"));
                let f = &w.floor;
                let t = &f.things[i];
                let (dx, dy) = t.out();
                let (stand, _) = stand(&w, i);
                assert_eq!(f.tile(stand.0, stand.1), Tile::Floor);
                assert_eq!(f.tile(t.x - dx * 0.2, t.y - dy * 0.2), Tile::Wall);
                let from = if open == 7 { START } else { trailhead() };
                assert!(dry_path(&w, from, stand).len() > 2);
                let trees = crowns(f);
                let at = (t.x, t.y);
                let (x, y) = (at.0.floor() as i32, at.1.floor() as i32);
                assert!(f.soil.iter().enumerate().any(|(i, s)| {
                    if *s != Soil::Path { return false; }
                    let (a, b) = (i as i32 % f.w, i as i32 / f.w);
                    let point = middle(a, b);
                    (a - x).abs() + (b - y).abs() <= PATH_SIGHT
                        && clear_crowns(&trees, point, at) && crate::nav::clear(f, point.0, point.1, at.0, at.1, true)
                }), "seed {seed} with gates {open} hides the outcrop behind foliage");
                assert!(!t.solid);
                assert!(!w.east_surveyed());
                w.finish_ahead();
            }
        }
    }

    #[test]
    fn a_pick_releases_only_the_iron_that_was_left_in_the_rock() {
        for seed in [7, 19, 61, 93] {
            let mut w = yard(seed, 7, true);
            let id = deposit(&w).expect("an exposed iron deposit");
            let project = crate::road_orders::Project::Iron;
            let t = &w.floor.things[id];
            let brief = w.project_brief(project).expect("the seam is listed in Projects");
            assert_eq!(brief.at, Some((t.x, t.y)));
            assert!(brief.notice.contains("Bring a pick"));
            let body = &w.prop(id).unwrap().body;
            let authored = body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count();
            assert_eq!(authored, IRON);
            assert!(body.share(Zone::Heart) >= 0.2);
            let (at, angle) = stand(&w, id);
            let before = stock(&w);
            if seed == 7 {
                for step in dry_path(&w, START, at) { walk(&mut w, step); }
                walk(&mut w, at);
            } else {
                w.lab_stand(at.0, at.1);
            }
            w.lab_pick();
            let aim = Input { aim: Some(angle), ..Default::default() };
            for _ in 0..65 { w.step(&aim); }
            let mut hits = 0;
            while !w.floor.things[id].gone && hits < 6 {
                swing(&mut w, aim);
                hits += 1;
            }
            for _ in 0..150 { w.step(&aim); }
            let (carried, loose) = (stock(&w) - before, loose(&w));
            assert!(w.floor.things[id].gone, "seed {seed}, deposit survived {hits} strokes");
            let brief = w.project_brief(project).unwrap();
            assert!(brief.at.is_none() && brief.notice.contains("The seam is spent"));
            assert!(carried + loose <= authored, "seed {seed}, more iron than was ever there");
            let lost = authored - carried - loose;
            let t = &w.floor.things[id];
            println!("seed {seed} at ({}, {}): {hits} strokes, {carried} carried, {loose} loose, {lost} lost, {authored} authored", t.x, t.y);
            assert!((usize::from(SNARE_IRON)..=18).contains(&carried), "seed {seed} yielded {carried}");
            swing(&mut w, aim);
            assert_eq!(stock(&w) - before, carried, "a spent prospect paid again");
            if seed == 7 {
                let mut path = dry_path(&w, START, at);
                path.reverse();
                for step in path { walk(&mut w, step); }
                buy_snare(&mut w);
                keeps_its_state(w, id);
            } else {
                w.finish_ahead();
            }
        }
    }

    fn buy_snare(w: &mut World) {
        w.sky.fix(Some(Weather { hour: 10.5, warm: 14., ..Default::default() }));
        let smith = w.mobs.iter().find(|m| m.kind == MobKind::Smith).unwrap();
        let (x, y) = (smith.x, smith.y);
        let f = &w.floor;
        let at = (0..16).map(|i| smith.face + i as f32 * 0.4).map(|a| (x + a.cosine() * 1.1, y + a.sine() * 1.1))
            .find(|&(a, b)| f.tile(a, b) == Tile::Floor && f.flags[f.idx(a, b)] & SOLID == 0).unwrap();
        let path = dry_path(w, (w.player.x, w.player.y), at);
        for &step in &path { walk(w, step); }
        walk(w, at);
        let aim = Some((y - w.player.y).arctangent2(x - w.player.x));
        let before = stock(w);
        w.step(&Input { aim, bench: RESERVE, ..Default::default() });
        assert_eq!(stock(w), before - usize::from(SNARE_IRON), "{}", w.notice);
        let snare = |w: &World| w.player.items.iter().filter(|&&i| i == Item::Snare).count();
        let before = snare(w);
        for &step in path.iter().rev() { walk(w, step); }
        for _ in 0..WORK_TICKS * 2 { w.step(&Input::default()); }
        for step in path { walk(w, step); }
        walk(w, at);
        let smith = w.mobs.iter().find(|m| m.kind == MobKind::Smith).unwrap();
        let aim = Some((smith.y - w.player.y).arctangent2(smith.x - w.player.x));
        w.step(&Input { aim, bench: COLLECT, ..Default::default() });
        assert_eq!(snare(w), before + 1, "{}", w.notice);
    }

    fn keeps_its_state(mut w: World, id: usize) {
        w.finish_ahead();
        let w = World::resume(&w.save_exact()).expect("spent prospect saves exactly");
        let spent = |w: &World| {
            assert_eq!(deposit(w), Some(id));
            assert!(w.floor.things[id].gone);
            assert!(w.prop(id).is_none());
            assert!(w.foothill_iron_at().is_none());
        };
        spent(&w);
        let mut w = goes_down_and_back(w);
        spent(&w);
        w.audit().unwrap();
        w.finish_ahead();
    }

    fn goes_down_and_back(mut w: World) -> World {
        w.lab_under();
        w.phase = Phase::Play;
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("keep the yard while below");
        w.lab_up();
        w
    }

    #[test]
    fn an_exact_save_retains_the_original_yard_and_the_exposed_mask() {
        let mut old = yard(7, 7, false);
        assert!(deposit(&old).is_none());
        old.home.road = true;
        old.lab_checkpoint();
        old.finish_ahead();
        let mut old = World::resume(&old.save_exact()).expect("an older paid yard remains exact");
        assert!(deposit(&old).is_none());
        old.finish_ahead();

        let mut w = yard(7, 7, true);
        let id = deposit(&w).unwrap();
        let before = w.prop(id).unwrap().body.skin.clone();
        w.finish_ahead();
        let w = World::resume(&w.save_exact()).expect("the exposed ore body remains exact");
        assert_eq!(before, w.prop(id).unwrap().body.skin);
        let mut w = goes_down_and_back(w);
        assert_eq!(before, w.prop(id).unwrap().body.skin);
        w.finish_ahead();
    }
}
