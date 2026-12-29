//! Ilse marks an old mooring under the lake cave. The roof keeps the light stone that comes free.

use super::{dry, land, tile};
use crate::{Ev, World};
use crate::heights::Go;
use crate::land::{SKY, Spot, cave_mouth};
use crate::map::{Floor, Thing, ThingKind};
use crate::nav::{FAR, Field};
use crate::tuning::{aloft::{CAVE_CLEAR, CAVE_FIRST_CUT, CAVE_FOOTING, CAVE_HEADROOM}, ether::GRAINS_MAX, noise};
use gem_matter::{Figure, GRAIN, Stuff, V, plan, same::{Alike, Same}};

const MARK: i32 = -763;
const BRACED: u8 = 1;
const PRIED: u8 = 2;

pub(super) fn mark(t: &Thing) -> bool { t.kind == ThingKind::Lever && t.n == MARK }

fn fits(f: &Floor, at: usize, level: f32) -> bool {
    dry(f, at) && f.room_at[at] == Spot::Cave as i16 && f.door_at[at] < 0 && f.ceil[at] < SKY
        && f.ceil[at] - f.ground[at] >= CAVE_HEADROOM && (f.ground[at] - level).abs() <= CAVE_FOOTING
}

/// The two anchors need a level stretch. A mark stands at a third side, with a way past the stone.
fn site(f: &Floor) -> Option<(usize, usize, f32)> {
    let mouth = cave_mouth(f.seed);
    let walked = land(f, mouth);
    let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 1 && !t.gone)?;
    let mut candidates = Vec::new();
    for i in 0..f.tiles.len() {
        let level = f.ground[i];
        if walked.at_place(i) == FAR || !fits(f, i, level) { continue; }
        let (x, y) = tile(f, i);
        if f.things.iter().any(|t| !t.gone && (x - t.x).hypotenuse(y - t.y) < CAVE_CLEAR) { continue; }
        for (along, across, face) in [(1, f.w, 0.), (f.w, 1, std::f32::consts::FRAC_PI_2)] {
            let side = |d: i32| (i as i32 + d) as usize;
            if ![-along, along].into_iter().map(side).all(|j| fits(f, j, level) && f.feet(i, j) == Go::Walk) { continue; }
            for here in [-across, across].into_iter().map(side) {
                if !fits(f, here, level) || f.feet(i, here) != Go::Walk { continue; }
                let (x, y) = tile(f, here);
                if f.things.iter().any(|t| !t.gone && (x - t.x).hypotenuse(y - t.y) < CAVE_CLEAR) { continue; }
                candidates.push((walked.at_place(here), i, here, face));
            }
        }
    }
    candidates.sort_by_key(|&(steps, stone, here, _)| (steps, stone, here));
    let mut blocked: Vec<_> = (0..f.tiles.len()).map(|i| !dry(f, i)).collect();
    let mut path = Field::plain(f);
    for (_, stone, here, face) in candidates {
        blocked[stone] = true;
        path.flood(mouth.0, mouth.1, &blocked, FAR - 1);
        blocked[stone] = false;
        if path.at_place(here) != FAR && path.at(stair.x, stair.y) != FAR { return Some((stone, here, face)); }
    }
    None
}

impl World {
    pub(super) fn moor_cave_stone(&mut self) {
        if !self.village_jobs_here() || self.floor.things.iter().any(mark) { return; }
        let Some((stone, here, face)) = site(&self.floor) else { return };
        let (x, y) = tile(&self.floor, stone);
        let (a, b) = tile(&self.floor, here);
        self.moor(x, y, face);
        let sign = self.floor.add_thing(ThingKind::Lever, a, b, Spot::Cave as usize);
        (sign.n, sign.face) = (MARK, (y - b).arctangent2(x - a));
    }

    pub(crate) fn cave_stone_brief(&self) -> (Option<(f32, f32)>, String) {
        let Some(sign) = self.floor.things.iter().find(|t| mark(t)) else {
            let line = if self.east_surveyed() { "Ilse could find no dry bay for a mooring off the stair route in this yard." }
                else { "Ask Ilse for her eastern survey to find the old mooring in the lake cave." };
            return (None, line.into());
        };
        let line = if self.cave_boulder(sign).is_none() {
            "The old mooring is empty. Keep the free grains you find under the cave roof."
        } else if sign.state == PRIED || sign.gone || !self.has_arm(sign.id) {
            "You can chip more from the side with a maul. The cave roof catches the rising stone. Orra fits what you gather."
        } else if sign.state == BRACED {
            "The wedge is in. Free the plate while both chains are fast, then gather the grains under the roof."
        } else {
            "Bring a plank for a wedge. Free a plate with both chains fast, then bring the grains from under the roof to Orra."
        };
        (Some((sign.x, sign.y)), line.into())
    }

    fn cave_boulder(&self, sign: &Thing) -> Option<usize> {
        let (dx, dy) = sign.out();
        let (x, y) = (sign.x + dx, sign.y + dy);
        self.lost.iter().position(|l| l.figure == Figure::Boulder && (l.at.0 - x).hypotenuse(l.at.1 - y) < 0.9)
    }

    /// The cut takes the approach face, leaving both chain hooks and the back of the rock intact.
    fn cave_cut(&self, sign: &Thing) -> Option<(usize, Vec<usize>)> {
        let i = self.cave_boulder(sign)?;
        let l = &self.lost[i];
        let hooks: Vec<_> = self.lost.iter().filter_map(|piece| piece.shard.as_ref()?.tie)
            .filter(|tie| tie.on == l.id).map(|tie| tie.hook as usize).collect();
        if hooks.len() < 2 { return None; }
        let p = plan(l.figure);
        let (dx, dy) = sign.out();
        let mut cuts: Vec<_> = crate::shards::held(&l.body)
            .filter(|&k| l.body.skin[k].stuff == Stuff::Lightstone && !hooks.contains(&k))
            .map(|k| {
                let slot = &p.slots[k];
                let at = l.parts[slot.part as usize].put(slot.at);
                (at.0 * dx + at.1 * dy, k)
            }).collect();
        cuts.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        Some((i, cuts.into_iter().take(CAVE_FIRST_CUT).map(|(_, k)| k).collect()))
    }

    pub(super) fn cave_stone_line(&self, sign: &Thing) -> (String, bool) {
        let (line, ok) = if !self.has_arm(sign.id) {
            ("The quarry fitting has broken", false)
        } else if sign.state == PRIED {
            ("Read Ilse’s quarry mark", true)
        } else if self.cave_boulder(sign).is_none() {
            ("The old mooring is empty", false)
        } else if sign.state != BRACED {
            ("Fit a quarry wedge with one plank", self.player.kits > 0)
        } else if self.grains.len() + CAVE_FIRST_CUT > GRAINS_MAX {
            ("Clear loose debris before freeing the plate", false)
        } else {
            ("Free the light stone plate while both chains hold", true)
        };
        (line.into(), ok)
    }

    pub(super) fn use_cave_stone(&mut self, sign: &Thing) {
        if sign.state == PRIED {
            return self.say("The first plate has come free. Chip what remains from this side, where the roof catches it.");
        }
        let Some((i, slots)) = self.cave_cut(sign) else { return self.say("Both chains must hold to work the wedge."); };
        if slots.is_empty() { return self.say("There is no light stone left to free from this side."); }
        if sign.state != BRACED {
            self.player.kits -= 1;
            self.floor.things[sign.id].state = BRACED;
            self.emit(Ev::Bar, sign.x, sign.y, 0.);
            self.noise(sign.x, sign.y, noise::BAR, true);
            return self.say("The plank holds the cut. Use the wedge again to free the plate.");
        }

        let mut l = self.lost.swap_remove(i);
        let p = plan(l.figure);
        let (dx, dy) = sign.out();
        for k in slots {
            let slot = &p.slots[k];
            let at = l.parts[slot.part as usize].put(slot.at);
            let skin = l.body.drop(slot, k);
            self.free(skin.loose(at.0, at.1, at.2.larger(GRAIN * 0.5), (-dx * 0.25, -dy * 0.25, 0.), false).splinter());
        }
        self.shard_again(l, V::default());
        self.floor.things[sign.id].state = PRIED;
        self.emit(Ev::Smash, sign.x, sign.y, 0.);
        self.noise(sign.x, sign.y, noise::HIT, true);
        self.say("The plate breaks into loose grains. Gather them under the roof before heading back to Orra.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input, Phase, home::Home, road_orders::Project, sky::Weather, village_jobs::FIT_MIRROR};

    fn yard(seed: u32) -> World {
        let home = Home { road: true, ..Default::default() };
        let mut w = World::above_as(seed, Delver::Vagrant, 7, home, Default::default());
        w.sky.fix(Some(Weather { hour: 10.5, warm: 14., ..Default::default() }));
        w
    }

    #[test]
    fn sampled_foothill_caves_can_hold_a_mooring_off_the_stair_route() {
        for seed in [0, 7, 11, 18, 19, 61, 93, u32::MAX] {
            let f = Floor::land(seed);
            let (stone, here, _) = site(&f).unwrap_or_else(|| panic!("seed {seed}: no mooring"));
            assert_ne!(stone, here);
            assert!(fits(&f, stone, f.ground[here]));
        }
    }

    #[test]
    fn a_moored_cave_stone_supplies_a_fitted_harness() {
        use crate::{coat_finish, map::MobKind, sim::Target};
        use crate::tuning::gear::MIRROR_SPARES;
        let mut w = yard(7);
        assert!(w.project_brief(Project::Lightstone).unwrap().at.is_none());
        w.home.folk[crate::folk::which(MobKind::Watcher).unwrap()].dealt = true;
        w.east_lays();
        let sign = w.floor.things.iter().find(|t| mark(t)).unwrap().clone();
        assert_eq!(w.project_brief(Project::Lightstone).unwrap().at, Some((sign.x, sign.y)));
        let (dx, dy) = sign.out();
        let id = w.lost[w.cave_boulder(&sign).unwrap()].id;
        let held = |w: &World| w.lost.iter().find(|l| l.id == id).map(|l| l.body.left).unwrap();
        let chains = |w: &World| w.lost.iter().filter_map(|l| l.shard.as_ref()?.tie).filter(|t| t.on == id).count();
        let loose = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Lightstone).count();
        let stock = |w: &World| w.player.craft.store.of(Stuff::Lightstone);
        let mut aim = Input { aim: Some(sign.face), ..Default::default() };
        w.lab_stand(sign.x - dx * 0.65, sign.y - dy * 0.65);
        w.step(&aim);
        let (target, offer) = w.target().expect("reach the quarry from its approach");
        assert!(matches!(target, Target::Thing(n) if n == sign.id), "{}", offer.text);
        assert!(offer.text.contains("wedge"), "{}", offer.text);

        let kits = w.player.kits;
        assert!(kits > 0);
        let started = held(&w);
        let use_at = |w: &mut World, aim: Input| {
            w.step(&aim);
            w.step(&Input { use_: true, ..aim });
        };
        use_at(&mut w, aim);
        assert_eq!(w.floor.things[sign.id].state, BRACED, "{}", w.notice);
        assert_eq!(w.player.kits, kits - 1);
        assert_eq!(held(&w), started);
        assert_eq!(loose(&w), 0);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("the exact save keeps the wedged quarry");
        assert_eq!(w.floor.things[sign.id].state, BRACED);

        use_at(&mut w, aim);
        assert_eq!(w.floor.things[sign.id].state, PRIED, "{}", w.notice);
        assert_eq!(w.player.kits, kits - 1);
        assert!(held(&w) + CAVE_FIRST_CUT as u32 <= started);
        assert!(loose(&w) >= CAVE_FIRST_CUT);
        assert_eq!(chains(&w), 2);
        w.lab_stand(sign.x, sign.y);
        for _ in 0..120 { w.step(&aim); }
        let gathered = stock(&w);
        println!("seed 7: one plank freed {CAVE_FIRST_CUT} grains, gathered {gathered}, both chains hold");
        assert!(usize::from(gathered) >= CAVE_FIRST_CUT);
        assert_eq!(chains(&w), 2);
        let residue = held(&w);
        w.east_lays();
        assert_eq!(w.floor.things.iter().filter(|t| mark(t)).count(), 1);
        assert_eq!(held(&w), residue);

        w.lab_stand(61.5, 49.6);
        let quote = w.bench_choices().into_iter().find(|r| r.0 == FIT_MIRROR).unwrap();
        assert!(quote.4, "{}", quote.3);
        let price: u16 = quote.3.split_once('/').unwrap().1.split_whitespace().next().unwrap().parse().unwrap();
        assert!(gathered >= price + MIRROR_SPARES);
        let act = Input { bench: FIT_MIRROR, ..Default::default() };
        w.step(&act);
        let first = w.player.gear.plates.as_ref().unwrap().1.clone();
        assert_eq!(first.worn, u32::from(price));
        assert_eq!(stock(&w), gathered - price);
        w.step(&act);
        assert_eq!(stock(&w), gathered - price);
        assert_eq!(w.player.gear.plates.as_ref().unwrap().1.skin, first.skin);
        let plain = World::resume(&w.checkpoint_now()).expect("the fitted coat is on the checkpoint");
        assert_eq!(plain.player.gear.plates.as_ref().unwrap().1.skin, first.skin);

        let smith = w.mobs.iter().find(|m| m.kind == MobKind::Smith && !m.gone).unwrap();
        aim.aim = Some((smith.y - w.player.y).arctangent2(smith.x - w.player.x));
        use_at(&mut w, aim);
        use_at(&mut w, aim);
        assert_eq!(w.player.gear.armour_name(), Some("Water-tempered Mirror harness"), "{}", w.notice);
        let hardened = &w.player.gear.plates.as_ref().unwrap().1;
        assert_eq!(hardened.skin, first.skin);
        assert!(coat_finish::face(hardened) > coat_finish::face(&first));
        assert_eq!(stock(&w), gathered - price - MIRROR_SPARES);
        assert_eq!(w.phase, Phase::Play);

        let blue = plan(Figure::Ironhand);
        let body = &mut w.player.gear.plates.as_mut().unwrap().1;
        let nick = blue.slots.iter().enumerate().find(|&(i, slot)| slot.plate() && body.finish.has(i)).unwrap().0;
        body.drop(&blue.slots[nick], nick);
        let before = stock(&w);
        w.step(&Input { low: true, ..aim });
        for _ in 0..24 { w.step(&aim); }
        assert!(w.target().is_some_and(|(_, p)| p.ok && p.text.starts_with("Patch the Mirror harness")));
        use_at(&mut w, aim);
        assert!(w.notice.contains("Orra patches the Mirror harness"), "{}", w.notice);
        let patched = w.player.gear.plates.as_ref().unwrap().1.clone();
        assert_eq!(patched.worn, first.worn + u32::from(before - stock(&w)) - 1);
        assert!(patched.skin[nick].held && !patched.finish.has(nick));
        w.audit().unwrap();

        w.lab_under();
        w.phase = Phase::Play;
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("the harness and quarry survive an exact save below");
        assert_eq!(w.player.gear.plates.as_ref().unwrap().1.finish, patched.finish);
        w.lab_up();
        w.phase = Phase::Play;
        assert_eq!(w.floor.things.iter().filter(|t| mark(t)).count(), 1);
        assert_eq!(w.floor.things.iter().find(|t| mark(t)).unwrap().state, PRIED);
        assert_eq!(held(&w), residue);
        assert_eq!(w.player.gear.plates.as_ref().unwrap().1.skin, patched.skin);
        w.audit().unwrap();
        w.finish_ahead();
    }
}
