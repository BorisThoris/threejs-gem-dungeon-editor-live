//! A timber shelter on three squares of clear meadow. Its two shores bear the roof across the open middle.

mod repair;
mod sewing;

use super::{HALF_LENGTH, HALF_WIDTH, MEADOW, plot_contains};
use crate::decks::{PLANKS, THICK};
use crate::heights::{Go, HEAD};
use crate::land::{SKY, Soil};
use crate::map::{Floor, SOLID, Thing, ThingKind, Tile};
use crate::state::{Ev, Prompt, World};
use crate::support::Load;
use crate::tuning::noise;
use crate::west::bridge_wood;
use gem_matter::{Figure, SHELTER_CAP, Stuff, plan};
use gem_matter::same::Same;
use std::ops::Range;

// Shelters have separate frames, even if a player builds two alongside one another at different heights.
const WIDTH: i32 = 2 * HALF_WIDTH + 1;
const SPANS: Range<u16> = 64..64 + (WIDTH * (2 * HALF_LENGTH + 1)) as u16;
const LOOK_HIGH: f32 = 0.74;
const CAP_FIT: f32 = 0.15;
const JOIST: f32 = 0.03;
const POST: u8 = 1;
const SCREEN: u8 = 2;

struct Footprint { span: u16, tiles: [usize; 3], top: f32, face: f32 }
enum Work { Raise(Footprint), Patch { span: u16, top: f32 }, TakeDown(u16), Wait(&'static str) }

fn span_of(t: &Thing) -> Option<u16> {
    let span = u16::try_from(t.n).ok()?;
    (t.kind == ThingKind::Post && matches!(t.v, POST | SCREEN) && SPANS.contains(&span)).then_some(span)
}

pub(crate) fn figure(t: &Thing) -> Option<Figure> {
    span_of(t).map(|_| if t.v == SCREEN { Figure::ShelterScreen } else { Figure::ShelterPost })
}

pub(crate) fn roof_span(span: u16) -> bool { SPANS.contains(&span) }

fn span_at(x: f32, y: f32) -> u16 {
    SPANS.start + ((y.floor() as i32 - MEADOW.1 as i32 + HALF_LENGTH) * WIDTH
        + x.floor() as i32 - MEADOW.0 as i32 + HALF_WIDTH) as u16
}

fn wood() -> u16 {
    3 * bridge_wood() + [Figure::ShelterPost, Figure::ShelterScreen].into_iter()
        .map(|f| plan(f).slots.iter().filter(|s| s.stuff == Stuff::Wood).count() as u16).sum::<u16>()
}

impl Floor {
    pub(crate) fn shelter_bears(&self, tile: usize, span: u16, top: f32) -> bool {
        self.things.iter().any(|t| !t.gone && span_of(t) == Some(span) && self.idx(t.x, t.y) == tile
            && (self.ground_at(t.x, t.y) + SHELTER_CAP + PLANKS + JOIST - top).abs() <= CAP_FIT)
    }

    pub(crate) fn shelter_roof(&self, tile: usize) -> bool {
        self.deck_over(tile).is_some_and(|k| roof_span(self.decks[k].span))
    }
}

impl World {
    pub(crate) fn meadow_shelter_brief(&self) -> (Option<(f32, f32)>, String) {
        let f = &self.floor;
        if let Some(tile) = self.first_missing_panel() {
            let words = format!("A roof panel is missing. Bring {} wood. Crouch and look partway up at the gap.", bridge_wood());
            return (Some(self.plot_middle(tile)), words);
        }
        if let Some(t) = f.things.iter().find(|t| t.kind == ThingKind::Brazier && !t.gone && plot_contains(t.x, t.y)) {
            if let Some(d) = f.decks.iter().find(|d| self.shelter_middle(d.tile as usize)
                && self.sewing_fire(d.tile as usize).is_some_and(|fire| fire.id == t.id))
            {
                let words = if t.on { "Work at the screen under the middle roof panel. Crouch to weave reed cloth. Stand to sew a quilt." }
                    else { "Light the brazier to weave cloth and sew a quilt at the covered screen." };
                return (Some(self.plot_middle(d.tile as usize)), words.into());
            }
            let words = if t.on { "The brazier is lit for warmth and blade work." } else { "Light the brazier for warmth and blade work." };
            return (Some((t.x, t.y)), words.into());
        }
        if let Some(d) = f.decks.iter().find(|d| roof_span(d.span) && self.shelter_middle(d.tile as usize)) {
            let words = "Shelter raised. Look down at the ground beside it to move the courtyard brazier.";
            return (Some(self.plot_middle(d.tile as usize)), words.into());
        }
        (Some((MEADOW.0, MEADOW.1)), format!("Bring {} wood to the western meadow. Crouch and look up to raise a shelter.", wood()))
    }

    pub(super) fn shelter_middle(&self, tile: usize) -> bool {
        let (x, y) = self.plot_middle(tile);
        let f = &self.floor;
        plot_contains(x, y) && f.deck_over(tile).is_some_and(|k| {
            let span = f.decks[k].span;
            roof_span(span) && span == span_at(x, y)
        })
    }

    fn shelter_plan(&self, tile: usize) -> Option<Work> {
        let p = &self.player;
        let f = &self.floor;
        let from = self.player_place();
        if p.motion.bend < 0.5 || from >= f.tiles.len() { return None; }
        if self.sim.pitch < LOOK_HIGH { return self.shelter_patch(tile); }
        let (x, y) = self.plot_middle(tile);
        let on = f.deck_over(tile).map(|k| f.decks[k].span);
        if let Some(span) = on.filter(|s| roof_span(*s)).or_else(|| f.things.iter()
            .filter(|t| !t.gone && f.idx(t.x, t.y) == tile).find_map(span_of))
        {
            let under = |i| f.deck_over(i).is_some_and(|k| f.decks[k].span == span);
            let sees = self.sees_plot(x, y, f.ground_at(x, y) + 1.);
            let busy = under(from) || self.mobs.iter().any(|m| !m.gone && under(f.idx(m.x, m.y)));
            return Some(if !sees || busy { Work::Wait("Step clear and wait for the shelter to empty") } else { Work::TakeDown(span) });
        }
        // Keep the other pitch actions on ordinary boards, even when aimed at them from below.
        if on.is_some() { return None; }
        Some(match self.shelter_footprint(tile, from) { Ok(site) => Work::Raise(site), Err(reason) => Work::Wait(reason) })
    }

    fn shelter_footprint(&self, tile: usize, from: usize) -> Result<Footprint, &'static str> {
        let f = &self.floor;
        let (x, y) = self.plot_middle(tile);
        let (ax, ay) = self.plot_middle(from);
        let (dx, dy) = (x - ax, y - ay);
        let face = dy.arctangent2(dx);
        let side = if dx.abs() > dy.abs() { f.w * dx.signum() as i32 } else { -dy.signum() as i32 };
        let tiles = [tile, (tile as i32 + side) as usize, (tile as i32 - side) as usize];
        let span = span_at(x, y);
        if f.decks.iter().any(|d| d.span == span) || f.things.iter().any(|t| !t.gone && span_of(t) == Some(span)) {
            return Err("Take down the old shelter first");
        }
        for i in tiles {
            let (x, y) = self.plot_middle(i);
            if !plot_contains(x, y) || f.tiles[i] != Tile::Floor || f.soil[i] != Soil::Meadow || f.flags[i] & SOLID != 0
                || f.ceil[i] < SKY || f.deck_over(i).is_some() || self.watery(x, y) || self.doused_at(x, y)
                || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) || self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == i)
            {
                return Err("Leave three clear, dry meadow squares across your view");
            }
        }
        let [_, a, b] = tiles.map(|i| { let (x, y) = self.plot_middle(i); f.ground_at(x, y) });
        let top = (a + b) * 0.5 + SHELTER_CAP + PLANKS + JOIST;
        if (a - b).abs() > 2. * CAP_FIT || f.feet(from, tile) != Go::Walk || f.feet(tile, from) != Go::Walk
            || tiles.iter().any(|&i| !self.roof_headroom(i, top))
        {
            return Err("Find level ground with room to walk under the roof");
        }
        if !self.sees_plot(x, y, top - THICK) { return Err("Move to the open side of the meadow"); }
        Ok(Footprint { span, tiles, top, face })
    }

    fn roof_headroom(&self, tile: usize, top: f32) -> bool {
        [(0., 0.), (0., 1.), (1., 0.), (1., 1.)].into_iter().all(|(u, v)| top - THICK - self.floor.ground_in(tile, u, v) >= HEAD)
    }

    pub(super) fn shelter_offer(&self, tile: usize) -> Option<Prompt> {
        let (x, y) = self.plot_middle(tile);
        let (text, ok) = match self.shelter_plan(tile)? {
            Work::Raise(_) => {
                let cost = wood();
                let held = self.player.craft.store.of(Stuff::Wood);
                (format!("Raise a timber shelter\nThree squares across. {held}/{cost} loose wood"), held >= cost)
            }
            Work::Patch { .. } => {
                let cost = bridge_wood();
                let held = self.player.craft.store.of(Stuff::Wood);
                (format!("Replace the roof panel\n{held}/{cost} loose wood"), held >= cost)
            }
            Work::TakeDown(_) => ("Take down the timber shelter\nGather the wood it leaves".into(), true),
            Work::Wait(why) => (format!("Timber shelter\n{why}"), false),
        };
        Some(Prompt { text, x, y, ok })
    }

    /// True whenever the player is asking about a shelter, even if the request was refused.
    pub(super) fn shelter_work(&mut self, tile: usize) -> bool {
        let Some(work) = self.shelter_plan(tile) else { return false };
        let (x, y) = self.plot_middle(tile);
        match work {
            Work::Raise(site) if self.stock_used(Stuff::Wood, wood()) => {
                for (i, mark) in [(site.tiles[1], SCREEN), (site.tiles[2], POST)] {
                    let (x, y) = self.plot_middle(i);
                    let room = self.floor.room_at[i].max(0) as usize;
                    let t = self.floor.add_thing(ThingKind::Post, x, y, room);
                    (t.n, t.v, t.face) = (site.span as i32, mark, site.face);
                }
                for i in site.tiles {
                    let (x, y) = self.plot_middle(i);
                    self.lay_paid_boards(x, y, site.top, site.span);
                }
                self.say("The shelter keeps off the rain. Crouch and look down beside its open middle to set a brazier.");
            }
            Work::Patch { span, top } if self.stock_used(Stuff::Wood, bridge_wood()) => {
                self.lay_paid_boards(x, y, top, span);
                self.say("New boards close the gap in the shelter roof.");
            }
            Work::TakeDown(span) => {
                let roof: Vec<_> = self.floor.decks.iter().filter(|d| d.span == span).map(|d| d.tile as usize).collect();
                for i in roof { self.deck_breaks(i); }
                let shores: Vec<_> = self.floor.things.iter().filter(|t| !t.gone && span_of(t) == Some(span)).map(|t| t.id).collect();
                for i in shores { self.shelter_shore_goes(i); }
                self.say("Shelter taken down. Gather what came loose.");
            }
            _ => return true,
        }
        self.emit(Ev::Bar, x, y, 0.);
        self.noise(x, y, noise::BAR, true);
        true
    }

    /// A cut collapses the paid timber body itself. There is no stone pier between it and these boards.
    pub(crate) fn shelter_shore_goes(&mut self, i: usize) {
        self.smash(i);
        self.sim.spans_ask = true;
    }

    /// Once the real boards have burnt or broken away, their old tile can bear and cover nothing.
    pub(crate) fn clear_broken_shelter_roofs(&mut self) {
        let f = &self.floor;
        let gone: Vec<_> = f.decks.iter().filter(|d| roof_span(d.span)).map(|d| d.tile as usize)
            .filter(|&i| !f.things.iter().any(|t| !t.gone && t.kind == ThingKind::Boards && f.idx(t.x, t.y) == i)).collect();
        for tile in gone {
            self.building.rests.retain(|r| r.load != Load::Boards(tile));
            self.deck_goes(tile);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::{crouch, face, walk, yard};
    use crate::{Input, Phase};
    use crate::heights::WAYS;
    use crate::sim::Target;

    fn choices(w: &mut World) -> Vec<(usize, Footprint)> {
        let paths = w.floor.steps(w.floor.start);
        let mut sites = vec![];
        for y in -HALF_LENGTH..HALF_LENGTH { for x in -HALF_WIDTH..=HALF_WIDTH {
            let to = (MEADOW.0 + x as f32, MEADOW.1 + y as f32 + 0.5);
            let tile = w.floor.idx(to.0, to.1);
            for (dx, dy) in WAYS {
                let at = (to.0 + dx as f32, to.1 + dy as f32);
                let from = w.floor.idx(at.0, at.1);
                if paths[from] == u16::MAX || w.floor.flags[from] & SOLID != 0 { continue; }
                face(w, at, to);
                if let Ok(site) = w.shelter_footprint(tile, from) { sites.push((from, site)); }
            }
        } }
        sites
    }

    fn use_roof(w: &mut World, use_: bool) { w.step(&Input { aim: Some(w.player.face), pitch: 0.9, use_, ..Default::default() }); }

    fn stand_to(w: &mut World, from: usize, tile: usize) {
        let (at, to) = (w.plot_middle(from), w.plot_middle(tile));
        face(w, at, to);
        if w.player.motion.bend < 0.5 { crouch(w); }
    }

    fn raise(w: &mut World) -> (usize, Footprint) {
        let (from, site) = choices(w).into_iter().next().expect("a reachable shelter footprint");
        stand_to(w, from, site.tiles[0]);
        use_roof(w, true);
        let cost = wood();
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains(&format!("0/{cost}"))), "{:?}", w.prompt);
        assert!(site.tiles.iter().all(|&i| w.floor.deck_over(i).is_none()));
        w.player.craft.store.add(Stuff::Wood, cost);
        use_roof(w, false);
        use_roof(w, true);
        assert!(site.tiles.iter().all(|&i| w.floor.shelter_roof(i)), "{:?}", w.prompt);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        (from, site)
    }

    #[test]
    fn seeded_shelter_choices_fit_one_pack_of_wood() {
        let cost = wood();
        let materials = [Figure::ShelterPost, Figure::ShelterScreen].map(|f| {
            let slots = &plan(f).slots;
            assert!(!slots.is_empty() && slots.iter().all(|s| s.stuff == Stuff::Wood));
            slots.len()
        });
        println!("{cost} wood, with {} for the post and {} for the screen", materials[0], materials[1]);
        assert!(cost <= crate::tuning::craft::STORE_HOLDS);
        for seed in gem_asked::seeds(24).chain([7, u32::MAX]) {
            let mut w = yard(seed);
            let sites = choices(&mut w);
            assert!(sites.first().is_some_and(|(_, site)| sites.iter().any(|(_, other)| site.span != other.span)),
                "seed {seed}: no choice of reachable shelter squares");
        }
    }

    #[test]
    fn meadow_shelter_walks_reloads_and_returns_only_its_surviving_wood() {
        let mut w = yard(7);
        let (from, site) = raise(&mut w);
        let tile = site.tiles[0];
        assert_eq!(w.floor.feet(from, tile), Go::Walk);
        let roof = w.floor.deck_over(tile).unwrap();
        let (x, y) = w.plot_middle(tile);
        walk(&mut w, (x, y));
        assert_eq!(w.player_place(), tile);
        assert_eq!(w.floor.roof_over(x, y, w.player.z), w.floor.deck_faces(roof).0);
        assert!(w.floor.deck_shields(tile, w.player.z, site.top + 0.5));
        assert!(w.floor.unborne().is_empty());

        let frame: Vec<_> = w.floor.things.iter().filter(|t| !t.gone && span_of(t) == Some(site.span)).map(|t| t.id).collect();
        let damaged = w.floor.things.iter().find(|t| !t.gone && t.kind == ThingKind::Boards && w.floor.idx(t.x, t.y) == tile).unwrap().id;
        w.lab_chip(damaged);
        let left = w.prop(damaged).unwrap().body.left as usize;
        let missing = bridge_wood() as usize - left;
        assert!(left > 0 && missing > 0);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.set_stays(true);
        w.lab_under();
        w.lab_up();
        assert!(site.tiles.iter().all(|&i| w.floor.shelter_roof(i)));
        assert_eq!(w.prop(damaged).unwrap().body.left as usize, left);
        assert!(w.floor.unborne().is_empty());
        for _ in 0..250 {
            if w.phase == Phase::Play { break; }
            w.step(&Input::default());
        }
        stand_to(&mut w, from, tile);
        use_roof(&mut w, false);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Take down")), "{:?}", w.prompt);
        let (target, _) = w.target().unwrap();
        assert!(matches!(target, Target::Plot(i) if i == tile));
        let mut used = w.clone();
        use_roof(&mut used, true);
        assert!(site.tiles.iter().all(|&i| !used.floor.shelter_roof(i)));
        assert!(frame.iter().all(|&i| used.floor.things[i].gone));

        let loose = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Wood).count()
            + w.lost.iter().filter(|l| matches!(l.figure, Figure::ShelterScreen | Figure::ShelterPost | Figure::RepairBoards))
                .flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Wood).count();
        let old = loose(&w);
        w.use_target(target);
        assert_eq!(loose(&w) - old, wood() as usize - missing);
        w.audit().unwrap();
        w.finish_ahead();
        let w = World::resume(&w.save_exact()).unwrap();
        assert!(site.tiles.iter().all(|&i| !w.floor.shelter_roof(i)));
        assert!(frame.iter().all(|&i| w.floor.things[i].gone));

        // The dismantled wood can be gathered into the same pack that paid for the shelter.
        let pack = used.player.craft.store.of(Stuff::Wood) as usize;
        let to = used.plot_middle(tile);
        walk(&mut used, to);
        for _ in 0..120 { used.step(&Input::default()); }
        let gathered = used.player.craft.store.of(Stuff::Wood) as usize - pack;
        assert!(gathered > missing && gathered <= wood() as usize, "{gathered} wood gathered");
    }

    #[test]
    fn a_shelter_brazier_moves_real_iron_and_warms_the_open_middle() {
        use crate::land::WEST_BRAZIER;
        use crate::sky::Weather;

        let mut w = yard(7);
        let (pad, site) = raise(&mut w);
        let middle = site.tiles[0];
        let pos = w.plot_middle(pad);
        let under = w.plot_middle(middle);
        let (x, y) = WEST_BRAZIER;
        let source = w.floor.things.iter().find(|t| t.kind == ThingKind::Brazier && (t.x, t.y) == WEST_BRAZIER).unwrap().id;
        let count = |w: &World| w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Brazier).count();
        let start = count(&w);
        let press = |w: &mut World, use_, pitch| {
            w.step(&Input { aim: Some(w.player.face), pitch, use_, ..Default::default() });
        };
        stand_to(&mut w, middle, pad);
        press(&mut w, true, -0.85);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Snuff")), "{:?}", w.prompt);

        face(&mut w, (x, y + 1.), (x, y));
        press(&mut w, false, -0.15);
        assert!(matches!(w.target(), Some((Target::Thing(i), _)) if i == source));
        for _ in 0..2 { press(&mut w, true, -0.15); press(&mut w, false, -0.15); }
        assert!(!w.floor.things[source].on, "{}", w.notice);
        let grain = plan(Figure::Brazier).slots.iter().position(|s| s.stuff == Stuff::Iron).unwrap();
        w.lab_lacks(source, |i| i == grain);

        stand_to(&mut w, middle, pad);
        press(&mut w, true, -0.85);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("0/24")), "{:?}", w.prompt);
        assert_eq!((w.floor.things[source].x, w.floor.things[source].y), WEST_BRAZIER);
        w.lab_store(Stuff::Wood, 29);
        let escape = w.floor.beside(middle).find(|&i| i != pad && w.floor.flags[i] & SOLID == 0).unwrap();
        let (ex, ey) = w.plot_middle(escape);
        w.solidify(ex, ey, true);
        press(&mut w, false, -0.85);
        press(&mut w, true, -0.85);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("clear way into")), "{:?}", w.prompt);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 29);
        w.solidify(ex, ey, false);

        press(&mut w, false, -0.85);
        press(&mut w, true, -0.85);
        assert!(w.notice.contains("stands beside the shelter"), "{}", w.notice);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 5);
        assert_eq!(count(&w), start);
        assert_eq!((w.floor.things[source].x, w.floor.things[source].y), pos);
        assert!(!w.prop(source).unwrap().body.skin[grain].held);
        assert_eq!(w.floor.flags[w.floor.idx(x, y)] & SOLID, 0);
        assert_ne!(w.floor.flags[pad] & SOLID, 0);
        assert!(w.floor.beside(middle).any(|i| w.floor.flags[i] & SOLID == 0 && w.floor.feet(i, middle) == Go::Walk));
        assert!(w.floor.deck_over(middle).is_some());

        w.sky.fix(Some(Weather { hour: 12., warm: -5., ..Default::default() }));
        let cool = w.about(under.0, under.1);
        press(&mut w, false, -0.15);
        assert!(matches!(w.target(), Some((Target::Thing(i), _)) if i == source));
        press(&mut w, true, -0.15);
        for _ in 0..8 { press(&mut w, false, -0.15); }
        assert!(w.floor.things[source].on && w.about(under.0, under.1) > cool + 20., "{}", w.notice);
        w.audit().unwrap();
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("the moved brazier shares the yard's exact forms");
        w.lab_under();
        w.lab_up();
        assert!(w.floor.things[source].on);
        assert_eq!((w.floor.things[source].x, w.floor.things[source].y), pos);
        assert!(!w.prop(source).unwrap().body.skin[grain].held);
        assert_eq!(count(&w), start);
        assert_eq!(w.floor.flags[w.floor.idx(x, y)] & SOLID, 0);
        assert_ne!(w.floor.flags[pad] & SOLID, 0);
        w.finish_ahead();
        println!("meadow brazier on {pos:?}, shelter middle at {under:?}");
    }

    #[test]
    fn a_covered_screen_turns_shore_reeds_into_a_quilt_that_goes_below() {
        use crate::garden::GATE;
        use crate::garden_work::shore::tests::cut_and_gather;
        use crate::land::{Spot, WEST_BRAZIER};
        use crate::sky::Weather;
        use crate::tuning::{craft::STORE_HOLDS, gear::QUILT_TOGGLES, shelter_sewing::{CLOTH, LEAF}};
        use crate::wounds::{Ail, Bites};

        let mut w = yard(7);
        w.sky.fix(Some(Weather { hour: 12., warm: 14., ..Default::default() }));
        let (pad, site) = raise(&mut w);
        let middle = site.tiles[0];
        let under = w.plot_middle(middle);
        let cloth_cost = sewing::quilt_cloth();
        let batches = cloth_cost.div_ceil(CLOTH);
        let leaves = batches * LEAF;
        let stock = |w: &World, s| w.player.craft.store.of(s);
        let press = |w: &mut World, pitch| {
            let aim = Some(w.player.face);
            w.step(&Input { aim, pitch, ..Default::default() });
            w.step(&Input { aim, pitch, use_: true, ..Default::default() });
        };
        let (x, y) = WEST_BRAZIER;
        let fire = w.floor.things.iter().find(|t| t.kind == ThingKind::Brazier && (t.x, t.y) == WEST_BRAZIER).unwrap().id;
        face(&mut w, (x, y + 1.), (x, y));
        for _ in 0..2 {
            if w.floor.things[fire].on { press(&mut w, -0.15); }
        }
        assert!(!w.floor.things[fire].on);
        w.lab_store(Stuff::Wood, 24 + QUILT_TOGGLES);
        stand_to(&mut w, middle, pad);
        press(&mut w, -0.85);
        assert_eq!(w.sewing_fire(middle).map(|t| t.id), Some(fire));

        let screen = w.floor.things.iter().find(|t| span_of(t) == Some(site.span) && t.v == SCREEN).unwrap();
        let (screen, work) = (screen.id, (screen.x, screen.y));
        face(&mut w, under, work);
        crouch(&mut w);
        assert!(matches!(w.target(), Some((Target::Thing(i), p)) if i == screen && !p.ok && p.text.contains("Light a brazier")), "{:?}", w.prompt);

        w.lab_stand(GATE.0, GATE.1);
        let stops = cut_and_gather(&mut w, usize::from(leaves), 30);
        let gathered = stock(&w, Stuff::Leaf);
        assert!(gathered >= leaves, "{gathered} leaf from {stops} Shore stops, need {leaves}");
        let fire_at = w.plot_middle(pad);
        face(&mut w, under, fire_at);
        press(&mut w, -0.15);
        assert!(w.floor.things[fire].on);
        face(&mut w, under, work);
        crouch(&mut w);
        assert!(matches!(w.target(), Some((Target::Thing(i), p)) if i == screen && p.ok && p.text.contains("Weave reed cloth")), "{:?}", w.prompt);

        let mut wet = w.clone();
        wet.lab_pour(Stuff::Water, under.0, under.1);
        assert!(wet.doused_at(under.0, under.1));
        press(&mut wet, 0.);
        assert_eq!(stock(&wet, Stuff::Leaf), gathered);
        assert_eq!(stock(&wet, Stuff::Cloth), 0);

        let mut open = w.clone();
        open.deck_breaks(middle);
        press(&mut open, 0.);
        assert!(open.prompt.as_ref().is_some_and(|p| p.text.contains("needs the middle roof panel")));
        assert_eq!(stock(&open, Stuff::Leaf), gathered);

        let mut full = w.clone();
        full.lab_store(Stuff::Cloth, STORE_HOLDS - CLOTH + 1);
        press(&mut full, 0.);
        assert_eq!(stock(&full, Stuff::Leaf), gathered);
        assert_eq!(stock(&full, Stuff::Cloth), STORE_HOLDS - CLOTH + 1);
        for n in 1..=batches {
            press(&mut w, 0.);
            assert_eq!(stock(&w, Stuff::Leaf), gathered - n * LEAF);
            assert_eq!(stock(&w, Stuff::Cloth), n * CLOTH);
        }
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        face(&mut w, under, work);
        let wood_before = stock(&w, Stuff::Wood);
        press(&mut w, 0.);
        let (f, coat) = w.player.gear.plates.as_ref().expect("the paid cloth is fitted to the delver");
        assert_eq!(coat.worn, u32::from(cloth_cost));
        assert!(coat.finish.fits(*f, coat));
        assert_eq!(w.player.gear.armour_name(), Some("Buttoned Quilted jack"));
        let kept = coat.skin.clone();
        let finish = coat.finish.clone();
        let left = batches * CLOTH - cloth_cost;
        assert_eq!(stock(&w, Stuff::Cloth), left);
        assert_eq!(stock(&w, Stuff::Wood), wood_before - QUILT_TOGGLES);
        press(&mut w, 0.);
        assert_eq!(stock(&w, Stuff::Cloth), left);
        assert_eq!(stock(&w, Stuff::Wood), wood_before - QUILT_TOGGLES);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Put away the coat")));

        let lake = w.floor.tiles.iter().enumerate().find(|&(i, t)| *t == Tile::Water && w.floor.room_at[i] == Spot::Lake as i16
            && w.floor.flags[i] & SOLID == 0).unwrap().0;
        let (x, y) = w.plot_middle(lake);
        let mut bare = w.clone();
        bare.player.gear.plates = None;
        for delver in [&mut w, &mut bare] {
            delver.set_bites(Bites::Full);
            delver.sky.fix(Some(Weather { hour: 12., warm: -6., ..Default::default() }));
            delver.lab_stand(x, y);
            for _ in 0..90 { delver.step(&Input::default()); }
        }
        let (with, without) = (w.player.wounds.of(Ail::Chill), bare.player.wounds.of(Ail::Chill));
        assert!(with > 0. && with <= 0.9 * without, "chill with the quilt {with}, without it {without}");
        face(&mut w, under, work);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.lab_under();
        let (_, coat) = w.player.gear.plates.as_ref().expect("the quilt goes down without a locker");
        assert_eq!(coat.skin, kept);
        assert_eq!(coat.finish, finish);
        w.lab_up();
        assert!(w.sewing_fire(middle).is_some_and(|t| t.on));
        assert_eq!(w.player.gear.armour_name(), Some("Buttoned Quilted jack"));
        w.audit().unwrap();
        w.finish_ahead();
        println!("Seed 7: {gathered} leaf in {stops} Shore stops. {batches} woven lengths supplied {cloth_cost} fitted cloth; chill {without:.3} bare and {with:.3} quilted.");
    }

    #[test]
    fn taking_away_shelter_shores_leaves_the_roof_to_fall() {
        let mut w = yard(7);
        let (_, site) = raise(&mut w);
        let [mid, screen, post] = site.tiles;
        let shore = |w: &World, tile| w.floor.things.iter().find(|t| !t.gone && span_of(t) == Some(site.span) && w.floor.idx(t.x, t.y) == tile).unwrap().id;
        let (a, b) = (shore(&w, screen), shore(&w, post));
        // A whole roof is borne at the ends. Lost shores transfer their actual timber bodies to the world.
        assert_eq!([mid, screen, post].map(|i| w.floor.deck_rests(w.floor.deck_over(i).unwrap()).1), [false, true, true]);
        w.lab_chip(a);
        assert!(w.floor.things[a].gone);
        assert!(w.floor.unborne().is_empty());
        w.lab_chip(b);
        assert!(w.floor.things[b].gone);
        assert_eq!(w.floor.unborne().len(), 3);
        let loose = |w: &World| w.player.craft.store.of(Stuff::Wood) as usize
            + w.grains.iter().filter(|g| g.stuff == Stuff::Wood).count()
            + w.lost.iter().flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Wood).count();
        let before = loose(&w);
        // Check the transfer at release, before the next stage of physics splits falling shards into splinters and dust.
        let mut detached = w.clone();
        detached.sim.beat = crate::tuning::falls::DECKS_EVERY;
        for _ in 0..3 { detached.decks_step(); }
        assert!(site.tiles.iter().all(|&i| !detached.floor.shelter_roof(i)));
        let paid = before + 3 * bridge_wood() as usize;
        assert_eq!(loose(&detached), paid);
        for _ in 0..120 {
            w.step(&Input::default());
            if site.tiles.iter().all(|&i| !w.floor.shelter_roof(i)) { break; }
        }
        assert!(site.tiles.iter().all(|&i| !w.floor.shelter_roof(i)));
        assert!((before + 1..=paid).contains(&loose(&w)));
        w.audit().unwrap();
    }

    #[test]
    fn a_paid_roof_panel_restores_cover_after_damage_and_reload() {
        let mut w = yard(7);
        let (from, site) = raise(&mut w);
        let (x, y) = w.plot_middle(site.tiles[0]);
        let (a, b) = w.plot_middle(from);
        w.sky.fix(Some(crate::sky::Weather { hour: 12., cloud: 1., rain: 1., warm: 18., ..Default::default() }));
        w.clouds_lay();
        assert!(w.clouds.falls_at(x, y) > 0. && w.rains_on(a, b) > 0.);
        assert_eq!(w.rains_on(x, y), 0.);
        let tile = site.tiles[0];
        let roof = w.floor.things.iter().find(|t| !t.gone && t.kind == ThingKind::Boards && w.floor.idx(t.x, t.y) == tile).unwrap().id;
        let below = w.floor.ground_at(x, y);
        assert!(w.floor.deck_shields(tile, below, site.top + 0.5));
        w.smashed(roof, Some((a, b)));
        assert!(w.floor.things[roof].gone);
        assert!(w.lost.iter().any(|l| l.figure == Figure::RepairBoards));
        for _ in 0..crate::tuning::falls::DECKS_EVERY { w.step(&Input::default()); }
        assert!(!w.floor.deck_shields(tile, below, site.top + 0.5));
        assert!(!w.building.rests.iter().any(|r| r.load == Load::Boards(tile)));
        assert_eq!(w.rains_on(x, y), w.clouds.falls_at(x, y));
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        assert!(w.floor.things[roof].gone && !w.floor.shelter_roof(tile));
        assert!(w.floor.shelter_roof(site.tiles[1]) && w.floor.shelter_roof(site.tiles[2]));
        assert!(!w.floor.deck_shields(tile, below, site.top + 0.5));
        assert!(w.rains_on(x, y) > 0.);

        let work = |w: &mut World, use_| w.step(&Input { aim: Some(w.player.face), pitch: 0.57, use_, ..Default::default() });
        let cost = bridge_wood();
        let (mark, notice) = w.meadow_shelter_brief();
        assert_eq!(mark, Some((x, y)));
        assert!(notice.contains("missing"));
        stand_to(&mut w, from, tile);
        work(&mut w, false);
        let held = w.player.craft.store.of(Stuff::Wood);
        assert!(held < cost);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains(&format!("{held}/{cost}"))), "{:?}", w.prompt);
        work(&mut w, true);
        assert!(w.floor.things[roof].gone && !w.floor.shelter_roof(tile));
        assert_eq!(w.player.craft.store.of(Stuff::Wood), held);

        w.player.craft.store.add(Stuff::Wood, 2 * cost - held);
        let mut broken = w.clone();
        let shore = broken.floor.things.iter().find(|t| !t.gone && span_of(t) == Some(site.span) && t.v == SCREEN).unwrap().id;
        broken.lab_chip(shore);
        assert!(broken.floor.things[shore].gone);
        work(&mut broken, false);
        assert!(broken.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Both supports")), "{:?}", broken.prompt);
        work(&mut broken, true);
        assert_eq!(broken.player.craft.store.of(Stuff::Wood), 2 * cost);
        assert!(broken.floor.things[roof].gone);

        work(&mut w, false);
        assert!(matches!(w.target(), Some((Target::Plot(i), p)) if i == tile && p.ok));
        work(&mut w, true);
        let deck = w.floor.deck_over(tile).unwrap();
        assert_eq!((w.floor.decks[deck].span, w.floor.deck_faces(deck).1), (site.span, site.top));
        assert!(!w.floor.things[roof].gone);
        assert!(w.floor.deck_shields(tile, below, site.top + 0.5));
        assert_eq!(w.rains_on(x, y), 0.);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), cost);

        work(&mut w, false);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("already a roof panel")), "{:?}", w.prompt);
        work(&mut w, true);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), cost);
        assert!(site.tiles.iter().all(|&i| w.floor.shelter_roof(i)));
        assert!(w.first_missing_panel().is_none());
        assert!(w.floor.unborne().is_empty());
        w.audit().unwrap();

        let mut edge = w.clone();
        let end = site.tiles[2];
        edge.deck_breaks(end);
        assert_eq!(edge.first_missing_panel(), Some(end));
        let beside_end = from + end - tile;
        stand_to(&mut edge, beside_end, end);
        work(&mut edge, false);
        assert!(matches!(edge.target(), Some((Target::Plot(i), p)) if i == end && p.ok), "{:?}", edge.prompt);
        // A step can also gather some of the wood that fell off this panel.
        let mut waited = edge.clone();
        work(&mut waited, false);
        work(&mut edge, true);
        assert_eq!(edge.player.craft.store.of(Stuff::Wood) + cost, waited.player.craft.store.of(Stuff::Wood));
        assert!(edge.floor.shelter_roof(end) && edge.floor.unborne().is_empty());
        edge.audit().unwrap();

        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.set_stays(true);
        w.lab_under();
        w.lab_up();
        assert!(site.tiles.iter().all(|&i| w.floor.shelter_roof(i)));
        assert!(w.floor.things.iter().any(|t| t.id == roof && !t.gone));
        assert_eq!(w.rains_on(x, y), 0.);
        assert!(w.floor.unborne().is_empty());
        println!("Replaced the panel at ({x}, {y}) from ({a}, {b}) with {cost} paid wood.");
    }
}
