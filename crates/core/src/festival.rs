//! The bell raised outside the village lodge after the Crown. A night missed can be called for again.

pub(crate) mod watch;

use crate::building::SIDES;
use crate::map::{SOLID, Thing, ThingKind, Tile};
use crate::nights::Night;
use crate::tuning::nights::{BELL_CLEAR, BELL_FACE, BELL_OFF, BELL_REST, BELL_STAIR_CLEAR, EVENING};
use crate::{Deed, World};
use gem_matter::same::{Alike, Same};

const BELL: i32 = -752;

pub(crate) fn is_bell(t: &Thing) -> bool { t.kind == ThingKind::Chime && t.n == BELL }

impl World {
    fn has_village_festival(&self) -> bool {
        self.ways.above && self.floor.is_country()
            && (self.deeds.contains(&Deed::Crowned) || self.shown.deeds.contains(&Deed::Crowned))
    }

    /// The lodge has a sound wall away from the cellar signs and faces the lanterns.
    pub(crate) fn stands_village_bell(&mut self) {
        if !self.has_village_festival() || self.floor.things.iter().any(is_bell) { return; }
        let f = &self.floor;
        let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 2);
        let (sx, sy) = crate::house::LODGE_DOOR;
        let room = crate::land::Spot::Village as usize;
        let reached = f.steps((sx as f32 + 0.5, sy as f32 + 0.5));
        let mut best = None;
        for y in sy - BELL_OFF..=sy + BELL_OFF {
            for x in sx - BELL_OFF..=sx + BELL_OFF {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let here = f.idx(cx, cy);
                if f.tiles[here] != Tile::Floor || f.flags[here] & SOLID != 0 || f.room_at[here] != room as i16 || !f.under_sky(cx, cy) || reached[here] == u16::MAX { continue; }
                for (dir, (dx, dy)) in SIDES.into_iter().enumerate() {
                    let wall = f.idx(cx - dx as f32, cy - dy as f32);
                    let front = f.idx(cx + dx as f32, cy + dy as f32);
                    if f.tiles[wall] != Tile::Wall || f.ceil[wall] - f.ground[here] < BELL_FACE
                        || f.tiles[front] != Tile::Floor || f.flags[front] & SOLID != 0 || reached[front] == u16::MAX
                    { continue; }
                    let (px, py) = (cx - dx as f32 * BELL_REST, cy - dy as f32 * BELL_REST);
                    if stair.is_some_and(|t| (px - t.x).abs().larger((py - t.y).abs()) < BELL_STAIR_CLEAR)
                        || f.things.iter().any(|t| !t.gone && (t.x - px).hypotenuse(t.y - py) < BELL_CLEAR)
                    { continue; }
                    let score = (reached[here], y, x, dir);
                    if best.is_none_or(|(was, _, _)| score < was) { best = Some((score, px, py)); }
                }
            }
        }
        let Some(((_, _, _, dir), x, y)) = best else { return };
        let bell = self.floor.add_thing(ThingKind::Chime, x, y, room);
        (bell.n, bell.face) = (BELL, dir as f32 * std::f32::consts::FRAC_PI_2);
    }

    /// The yard may have been left before the deed. Add the bell to its existing wall without rebuilding the yard.
    pub(crate) fn wakes_village_bell(&mut self) {
        let next = self.floor.things.len();
        self.stands_village_bell();
        if let Some(t) = self.floor.things.get(next) {
            self.building.rests.push(crate::support::wall_load(&self.floor, t));
        }
    }

    pub fn village_bell_at(&self) -> Option<(f32, f32)> {
        if !self.has_village_festival() { return None; }
        self.floor.things.iter().find(|t| is_bell(t) && !t.gone).map(|t| (t.x, t.y))
    }

    /// The bell points out the existing fall. Ringing never adds to what falls or to what is left in it.
    pub fn village_star_at(&self) -> Option<(f32, f32)> {
        if !self.has_village_festival() || self.village_watch_at().is_none()
            && !self.floor.things.iter().any(|t| is_bell(t) && !t.gone && t.on) { return None; }
        let (id, _) = self.stars.lies?;
        self.lost.iter().find(|l| l.id == id && l.figure == gem_matter::Figure::Fallen).map(|l| (l.at.0, l.at.1))
    }

    pub(crate) fn village_bell_line(&self, t: &Thing) -> Option<(String, bool)> {
        if !self.has_village_festival() { return None; }
        let (text, ok) = if self.seats() != 1 {
            ("The village rings this bell on a solo visit", false)
        } else if !self.has_arm(t.id) {
            ("The village bell has lost its clapper", false)
        } else if t.on && self.sky.night() && self.sky.night_is() == Night::Lanterns {
            (self.procession_words().unwrap_or("The village lanterns are up until dawn"), false)
        } else if self.sky.night() {
            ("Ring the victory bell for the lanterns", true)
        } else {
            ("Ring the victory bell\nWait in the village until dusk", true)
        };
        Some((text.into(), ok))
    }

    pub(crate) fn ring_village_bell(&mut self, t: &Thing) {
        if t.gone || !self.village_bell_line(t).is_some_and(|(_, ok)| ok) { return; }
        if !self.sky.night() { self.sky.wait_till(EVENING); self.sky.read(); }
        self.sky.call_lanterns(self.solo_procession());
        let bell = &mut self.floor.things[t.id];
        bell.on = true;
        if self.sky.called_procession() { bell.v = crate::procession::Walk::Bell as u8; }
        self.chime_rings(t.id, true);
        let mut message = if self.village_star_at().is_some() {
            String::from("The village lanterns go up. The map shows where a star has fallen.")
        } else {
            String::from("The village lanterns go up. The bell will mark a fallen star when there is one.")
        };
        if let Some(words) = self.procession_words() { message.push(' '); message.push_str(words); }
        self.say(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procession::{STEPS, Walk, bell_approach, choose_lookout, lookout_at};
    use crate::map::MobKind;
    use crate::state::{LightKind, Mob, Mode};
    use crate::{Delver, Input, Phase, Records};
    use gem_matter::Zone;

    fn visit(seed: u32, won: bool) -> World {
        let records = Records { deeds: if won { vec![Deed::Crowned] } else { vec![Deed::Escape] }, ..Default::default() };
        World::above_as(seed, Delver::ALL[0], 7, Default::default(), crate::house::Shown::of(&records))
    }

    fn funded_visit(seed: u32) -> World {
        World::above_as(seed, Delver::ALL[0], 7, crate::home::Home { road: true, ..Default::default() },
            crate::house::Shown { deeds: vec![Deed::Crowned], ..Default::default() })
    }

    fn ring(w: &mut World) {
        let bell = w.floor.things.iter().find(|t| is_bell(t) && !t.gone).expect("a bell for the village").id;
        use_from(w, bell);
    }

    fn bram(w: &World) -> &Mob { w.mobs.iter().find(|m| m.kind == MobKind::Lamplighter).unwrap() }
    fn bell(w: &World) -> &Thing { w.floor.things.iter().find(|t| is_bell(t)).unwrap() }
    fn stage(w: &World) -> Walk { Walk::at(bell(w)).expect("a called walk") }

    fn bram_starts_at(w: &mut World, at: (f32, f32)) {
        let id = bram(w).id;
        let m = w.mob_at(id, MobKind::Lamplighter, at.0, at.1, 0.);
        *w.mobs.iter_mut().find(|m| m.id == id).unwrap() = m;
    }

    fn wait_for(w: &mut World, seconds: usize, done: impl Fn(&World) -> bool) {
        for _ in 0..seconds * 60 {
            if done(w) { return; }
            w.step(&Input::default());
        }
        assert!(done(w), "stage {:?} at ({:.1}, {:.1}) at hour {:.1}, {:?}", stage(w), bram(w).x, bram(w).y, w.hour(), bram(w).mode);
    }

    fn use_from(w: &mut World, id: usize) {
        let t = &w.floor.things[id];
        let (dx, dy) = t.out();
        let (x, y, kind) = (t.x + dx * 1.05, t.y + dy * 1.05, t.kind);
        let face = (-dy).arctangent2(-dx);
        w.lab_stand(x, y);
        w.player.face = face;
        assert!(w.target().is_some_and(|(t, p)| matches!(t, crate::sim::Target::Thing(i) if i == id) && p.ok),
            "{kind:?} at {x},{y}: {:?}", w.target().map(|(_, p)| p));
        w.step(&Input { aim: Some(face), use_: true, ..Default::default() });
    }

    #[test]
    fn only_a_crowned_delver_finds_the_bell_on_the_village_wall() {
        let early = visit(7, false);
        assert!(early.village_bell_at().is_none() && early.floor.things.iter().all(|t| !is_bell(t)));
        for seed in gem_asked::seeds(24).chain([7, u32::MAX]) {
            let w = funded_visit(seed);
            let f = &w.floor;
            let bell = f.things.iter().find(|t| is_bell(t)).unwrap_or_else(|| panic!("no bell at seed {seed}"));
            let (dx, dy) = bell.out();
            assert_eq!(f.tile(bell.x - dx * 0.15, bell.y - dy * 0.15), Tile::Wall);
            let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 2).unwrap();
            assert!((bell.x - stair.x).abs().larger((bell.y - stair.y).abs()) >= BELL_STAIR_CLEAR);
            let paths = f.steps(f.start);
            assert!(paths[f.idx(bell.x + dx * 1.05, bell.y + dy * 1.05)] < u16::MAX, "seed {seed}: the bell cannot be reached");
            let walked = f.steps(bell_approach(bell));
            assert!(walked[f.idx(STEPS.0, STEPS.1)] < u16::MAX, "seed {seed}: no walk from the bell to the steps");
            assert!(choose_lookout(f).is_some(), "seed {seed}: no open lookout from the steps");
        }
        let mut live = World::above_with(7, Delver::ALL[0], 7);
        live.lab_under();
        live.deed(Deed::Crowned);
        live.lab_up();
        assert!(live.village_bell_at().is_some(), "the village heard the deed on a return");
    }

    #[test]
    fn the_first_crown_return_keeps_the_funded_yard_and_hangs_the_bell() {
        use crate::support::{Load, On};
        use crate::tuning::garden_work::WOOD;
        use gem_matter::Stuff;
        let mut w = World::above_as(7, Delver::ALL[0], 7, crate::home::Home { road: true, ..Default::default() }, Default::default());
        let index = |w: &World, kind| w.floor.things.iter().find(|t| t.kind == kind && !t.gone).unwrap().id;
        let (bed, donor) = (index(&w, ThingKind::Trellis), index(&w, ThingKind::Herbs));
        let cart_at = w.worksite_at().expect("a cart on the funded road");
        let cart = w.floor.things.iter().find(|t| (t.x, t.y) == cart_at).unwrap().id;
        let planted = (w.floor.things[donor].x, w.floor.things[donor].y);
        w.player.craft.store.add(Stuff::Wood, WOOD);
        w.use_garden_work(bed);
        let work = (w.floor.things[bed].state, w.floor.things[bed].t);
        assert!(work.1 > 0., "the planted bed has work in progress");
        w.lab_break(cart);

        w.lab_under();
        assert!(!w.ways.stays && w.asleep.places().any(|id| id == crate::places::PlaceId::of(0, 0)));
        w.phase = Phase::Play;
        w.deed(Deed::Crowned);
        let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == crate::ways::UP).unwrap().id;
        use_from(&mut w, stair);
        assert_eq!(w.depth, 0);
        let bell = w.floor.things.iter().find(|t| is_bell(t) && !t.gone).expect("the ordinary return adds a bell").id;
        assert_eq!((w.floor.things[bed].state, w.floor.things[bed].t), work);
        assert!(!w.floor.things[donor].gone);
        assert_eq!((w.floor.things[donor].x, w.floor.things[donor].y), planted);
        assert!(w.floor.things[cart].gone, "the spent cart stays spent");
        assert!(w.building.rests.iter().any(|r| r.load == Load::Hangs(bell) && matches!(r.on, On::Wall(..))));
        w.audit().unwrap();

        w.lab_break(bell);
        assert!(w.floor.things[bell].gone);
        w.lab_under();
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.lab_up();
        assert!(w.village_bell_at().is_none(), "a broken bell stays broken through another visit");
        assert_eq!(w.floor.things.iter().filter(|t| is_bell(t)).count(), 1);
        w.finish_ahead();
    }

    #[test]
    fn a_missed_lantern_night_can_be_called_for_again_without_advancing_work() {
        use crate::tuning::DT;
        let mut w = visit(7, true);
        assert!(!w.sky.night());
        let before = w.time;
        ring(&mut w);
        assert!(w.sky.night() && w.sky.night_is() == Night::Lanterns, "{:?}: {}", w.prompt, w.notice);
        let sky = w.sky.to_text();
        let text_sky = crate::sky::Sky::from_text(sky.strip_prefix("sky="), w.seed);
        assert!(text_sky.called_procession() && text_sky.night_is() == Night::Lanterns);
        assert_eq!(w.phase, Phase::Play);
        assert!((w.time - before - DT).abs() <= 1e-4);
        assert!(w.events.iter().any(|e| e.kind == crate::Ev::BowDraws && e.n == 5.));
        assert!(w.village_star_at().is_none(), "ringing cannot lay a star");
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("keep the festival");
        assert_eq!(w.sky.night_is(), Night::Lanterns);
        let last = w.sky.night_no();
        w.sky.wait_till(12.);
        w.sky.read();
        assert!(!w.sky.night() && w.sky.night_is() != Night::Lanterns);
        ring(&mut w);
        assert!(w.sky.night() && w.sky.night_is() == Night::Lanterns && w.sky.night_no() > last);
        let t = w.floor.things.iter().find(|t| is_bell(t)).unwrap();
        assert!(w.village_bell_line(t).is_some_and(|(_, ok)| !ok), "repeat use would restart the same evening");
        w.finish_ahead();
    }

    #[test]
    fn bram_lights_his_road_then_walks_the_procession_with_his_lantern() {
        let mut w = visit(7, true);
        let gather = bell_approach(bell(&w));
        let road = w.floor.things.iter().position(|t| t.kind == ThingKind::Lamppost).unwrap();
        let t = &w.floor.things[road];
        let out = t.out();
        let post = (t.x + out.0, t.y + out.1);
        for t in &mut w.floor.things { if t.kind == ThingKind::Lamppost { t.on = t.id != road; } }
        bram_starts_at(&mut w, post);
        ring(&mut w);
        wait_for(&mut w, 3, |w| w.floor.things[road].on);
        assert_eq!(stage(&w), Walk::Bell);
        assert!((bram(&w).x - post.0).abs() < 0.3 && (bram(&w).y - post.1).abs() < 0.3, "Bram lit his road in person");

        // The player can watch from the same spot where they rang the bell.
        wait_for(&mut w, 90, |w| stage(w) == Walk::Steps);
        assert!((bram(&w).x - gather.0).hypotenuse(bram(&w).y - gather.1) <= crate::tuning::nights::BELL_MEETING + 0.05);
        let carried = |w: &World| {
            let b = bram(w);
            w.lights.iter().any(|l| l.kind == LightKind::Glass && (l.x - b.x).abs() < 0.1 && (l.y - b.y).abs() < 0.1 && l.radius > 3.)
        };
        assert!(carried(&w), "the lantern is a nearby light that moves with Bram");
        let past = (bram(&w).x, bram(&w).y);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("keep the walking guide and his current stop: {}", w.save_why_not()));
        assert_eq!(stage(&w), Walk::Steps);
        assert_eq!((bram(&w).x, bram(&w).y), past);
        wait_for(&mut w, 30, |w| stage(w) == Walk::Lookout);
        assert!((bram(&w).x - STEPS.0).hypotenuse(bram(&w).y - STEPS.1) < 0.3);
        wait_for(&mut w, 15, |w| stage(w) == Walk::Arrived);
        let at = lookout_at(bell(&w)).unwrap();
        assert!((bram(&w).x - at.0).hypotenuse(bram(&w).y - at.1) < 0.3 && carried(&w));
        assert!(w.village_bell_line(bell(&w)).unwrap().0.contains("terrace lookout"));
        w.finish_ahead();
    }

    #[test]
    fn bram_walks_to_the_other_lookout_when_the_funded_yard_has_taken_one() {
        let mut w = funded_visit(1);
        let preferred = (STEPS.0 + 1., STEPS.1 + 4.);
        assert!(w.floor.flags[w.floor.idx(preferred.0, preferred.1)] & SOLID != 0);
        bram_starts_at(&mut w, STEPS);
        for t in &mut w.floor.things { if t.kind == ThingKind::Lamppost { t.on = true; } }
        ring(&mut w);
        wait_for(&mut w, 25, |w| stage(w) == Walk::Steps);
        let gather = bell_approach(bell(&w));
        assert!((bram(&w).x - gather.0).hypotenuse(bram(&w).y - gather.1) < crate::tuning::nights::BELL_MEETING + 0.05);
        wait_for(&mut w, 25, |w| stage(w) == Walk::Lookout);
        let chosen = lookout_at(bell(&w)).unwrap();
        assert_eq!(chosen, (STEPS.0, STEPS.1 + 4.));
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("keep the chosen lookout: {}", w.save_why_not()));
        assert_eq!((stage(&w), lookout_at(bell(&w))), (Walk::Lookout, Some(chosen)));
        wait_for(&mut w, 15, |w| stage(w) == Walk::Arrived);
        assert_eq!(lookout_at(bell(&w)), Some(chosen));
        assert!((bram(&w).x - chosen.0).hypotenuse(bram(&w).y - chosen.1) < 0.3);
        let chart = w.village_watch_at().expect("Bram leaves the chart at the alternate lookout");
        assert!((chart.0 - chosen.0).hypotenuse(chart.1 - chosen.1) <= 1.01 && chart != preferred);
        w.finish_ahead();
    }

    #[test]
    fn a_blocked_or_injured_guide_can_be_missed_and_called_again() {
        let mut w = visit(7, true);
        let gather = bell_approach(bell(&w));
        let beside = (gather.0 + 1.5, gather.1);
        bram_starts_at(&mut w, beside);
        let bram_id = bram(&w).id;
        w.mobs.iter_mut().find(|m| m.id == bram_id).unwrap().set(Mode::Down);
        for t in &mut w.floor.things { if t.kind == ThingKind::Lamppost { t.on = true; } }
        ring(&mut w);
        for _ in 0..30 { w.step(&Input::default()); }
        assert_eq!(stage(&w), Walk::Bell);
        assert!((bram(&w).x - beside.0).hypotenuse(bram(&w).y - beside.1) < 0.3);
        assert!(w.procession_light(bram(&w)).is_none());
        assert!(w.village_bell_line(bell(&w)).unwrap().0.contains("cannot lead"));

        w.sky.wait_till(12.);
        w.sky.read();
        w.sky.heard(Deed::Routed);
        w.sky.wait_till(EVENING);
        w.sky.read();
        w.sky.seen();
        assert_eq!(w.sky.night_is(), Night::Lanterns);
        assert!(!w.sky.called_procession() && w.procession_light(bram(&w)).is_none());
        w.sky.wait_till(12.);
        w.sky.read();
        bram_starts_at(&mut w, beside);
        ring(&mut w);
        wait_for(&mut w, 5, |w| stage(w) == Walk::Steps);
        let stop = w.floor.idx(STEPS.0, STEPS.1);
        let open = w.floor.flags[stop];
        w.floor.tiles[stop] = Tile::Wall;
        w.floor.flags[stop] |= SOLID | crate::map::OPAQUE;
        w.sim.dirty = true;
        for _ in 0..5 * 60 { w.step(&Input::default()); }
        assert_eq!(stage(&w), Walk::Steps, "Bram cannot reach a step that is now a wall");
        assert!(w.floor.idx(bram(&w).x, bram(&w).y) != stop);
        w.mobs.iter_mut().find(|m| m.id == bram_id).unwrap().strip(&[Zone::Held]);
        w.step(&Input::default());
        assert!(w.procession_light(bram(&w)).is_none(), "his lantern is gone");

        w.sky.wait_till(12.);
        w.sky.read();
        w.floor.tiles[stop] = Tile::Floor;
        w.floor.flags[stop] = open;
        w.sim.dirty = true;
        bram_starts_at(&mut w, beside);
        ring(&mut w);
        wait_for(&mut w, 30, |w| stage(w) == Walk::Arrived);
        w.finish_ahead();
    }

    #[test]
    fn brams_terrace_chart_spends_oil_on_one_natural_fall() {
        use super::watch::is_star_chart;
        use crate::tuning::{DT, stars::WATCH_OIL};
        use gem_matter::{Figure, Stuff};

        let mut w = funded_visit(7);
        let gather = bell_approach(bell(&w));
        bram_starts_at(&mut w, (gather.0 + 1.5, gather.1));
        for t in &mut w.floor.things { if t.kind == ThingKind::Lamppost { t.on = true; } }
        assert!(w.village_watch_at().is_none());
        ring(&mut w);
        assert!(w.village_watch_at().is_none(), "ringing cannot put a chart at an unvisited lookout");
        wait_for(&mut w, 30, |w| stage(w) == Walk::Arrived);
        let chart = w.floor.things.iter().find(|t| is_star_chart(t) && !t.gone).expect("Bram leaves a physical chart").clone();
        assert_eq!(w.village_watch_at(), Some((chart.x, chart.y)));
        let (dx, dy) = chart.out();
        w.lab_stand(chart.x + dx * 1.05, chart.y + dy * 1.05);
        let aim = Input { aim: Some((-dy).arctangent2(-dx)), ..Default::default() };
        let watch = |w: &mut World| {
            w.step(&aim);
            w.step(&Input { use_: true, ..aim });
        };
        w.player.lamp_up = false;
        w.player.oil = WATCH_OIL - 1.;
        let before = w.sky.night_no();
        watch(&mut w);
        assert!(w.star_at().is_none() && w.sky.night_no() == before && w.player.oil == WATCH_OIL - 1.);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Bring") && p.text.contains("lamp oil")), "{:?}", w.prompt);
        w.player.oil = WATCH_OIL + 7.;
        w.player.gear.fuel = Stuff::Tallow;
        watch(&mut w);
        assert!(w.star_at().is_none() && w.player.oil == WATCH_OIL + 7., "another fuel cannot pay for the watch");

        w.player.gear.fuel = Stuff::Oil;
        let reachable = w.floor.steps((w.player.x, w.player.y));
        let (night, expected) = w.watch_nights().find_map(|night| {
            let (x, y) = w.star_spot(night)?;
            (reachable[w.floor.idx(x, y)] != u16::MAX).then_some((night, (x, y)))
        }).expect("a forecast with a dry trail on seed 7");
        let before_time = w.time;
        watch(&mut w);
        assert_eq!(w.sky.night_no(), night, "{}", w.notice);
        assert!(crate::stars::comes_down(w.sky.seed, night));
        assert!(w.star_at().is_some());
        assert_eq!(w.player.oil, 7.);
        assert!((w.time - before_time - 2. * DT).abs() < 1e-4);
        watch(&mut w);
        assert_eq!(w.player.oil, 7., "a second use cannot pay while the same star is coming down");

        let mut missed = w.clone();
        missed.lab_under();
        missed.phase = Phase::Play;
        let yard = missed.asleep.0.iter().find(|l| l.depth == 0).expect("the funded yard sleeps");
        let (cold_id, cold_night) = yard.stars.lies.expect("the charted fall settles when the delver leaves");
        assert_eq!(cold_night, night);
        let cold = yard.lost.iter().find(|l| l.id == cold_id).expect("the sleeping yard already contains the fall");
        assert!((cold.at.0 - expected.0).hypotenuse(cold.at.1 - expected.1) < 0.3);
        assert!(cold.body.skin.iter().filter(|g| g.held).all(|g| g.heat < 120));
        missed.finish_ahead();
        missed = World::resume(&missed.save_exact()).expect("keep the watch with the yard asleep");
        missed.lab_up();
        assert_eq!(missed.stars.lies, Some((cold_id, night)));
        assert_eq!(missed.lost.iter().filter(|l| l.figure == Figure::Fallen).count(), 1);
        missed.finish_ahead();

        w.finish_ahead();
        w = World::resume(&w.save_exact()).expect("keep the moving star and the real oil payment");
        assert!(w.star_at().is_some());
        wait_for(&mut w, 4, |w| w.stars.lies.is_some());
        let (id, fell) = w.stars.lies.unwrap();
        let at = w.village_star_at().unwrap();
        assert!((at.0 - expected.0).hypotenuse(at.1 - expected.1) < 0.3);
        assert_eq!(fell, night);
        assert_eq!(w.lost.iter().filter(|l| l.figure == Figure::Fallen).count(), 1);
        assert!(w.lost.iter().find(|l| l.id == id).unwrap().body.skin.iter().any(|g| g.held && g.stuff == Stuff::Iron && g.heat > 120));
        watch(&mut w);
        assert_eq!(w.player.oil, 7., "the chart marks an existing fall before taking another payment");

        w.lab_under();
        w.phase = Phase::Play;
        w.finish_ahead();
        w = World::resume(&w.save_exact()).expect("keep the watch and the fall across a descent");
        w.lab_up();
        w.phase = Phase::Play;
        assert_eq!(w.village_star_at(), Some(at));
        assert_eq!(w.stars.lies, Some((id, night)));
        assert_eq!(w.floor.things.iter().filter(|t| is_star_chart(t)).count(), 1);
        w.audit().unwrap();

        let iron = |w: &World| w.player.craft.store.of(Stuff::Iron);
        let held = iron(&w);
        let from = (at.0 + 1.1, at.1);
        w.lab_stand(from.0, from.1);
        w.lab_pick();
        let mining = Input { aim: Some(std::f32::consts::PI), pitch: -0.75, ..Default::default() };
        let mut blows = 0;
        for _ in 0..18 {
            if iron(&w) > held && w.village_star_at().is_none() { break; }
            w.step(&Input { attack: true, ..mining });
            blows += 1;
            for _ in 0..65 { w.step(&mining); }
        }
        let gathered = iron(&w) - held;
        assert!(gathered > 0, "the star yielded no iron after {blows} pick blows");
        assert!(w.village_star_at().is_none(), "the chart clears its mark once the fall has been worked");
        assert_eq!(w.stars.had, night);
        println!("Seed 7: the chart caught the natural fall on night {night} at ({:.1}, {:.1}) for {WATCH_OIL} lamp oil. {blows} blows yielded {gathered} iron.", at.0, at.1);
        w.finish_ahead();
    }

    #[test]
    fn the_bell_marks_a_real_fall_and_does_not_make_another_copy() {
        let mut w = visit(7, true);
        let sky = w.sky.seed;
        let n = (2..40).find(|&n| crate::stars::comes_down(sky, n)).unwrap();
        let now = w.sky.night_no();
        w.sky.ahead += crate::tuning::sky::DAY * (n + 1 - now) as f64;
        w.sky.read();
        w.stars_lay();
        let (id, _) = w.stars.lies.expect("an earlier natural fall on this seed");
        let star = |w: &World| {
            let l = w.lost.iter().find(|l| l.id == id).unwrap();
            (l.at.0, l.at.1, l.body.left)
        };
        let (x, y, count) = star(&w);
        assert!(w.village_star_at().is_none());
        ring(&mut w);
        assert_eq!(w.village_star_at(), Some((x, y)));
        assert_eq!(star(&w), (x, y, count));
        assert_eq!(w.lost.iter().filter(|l| l.figure == gem_matter::Figure::Fallen).count(), 1);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("keep the mark for the same fall");
        assert_eq!(w.village_star_at(), Some((x, y)));
        w.lost.retain(|l| l.id != id);
        assert!(w.village_star_at().is_none());
        w.step(&Input::default());
        assert!(w.stars.lies.is_none(), "one that was taken is known to have been taken");
        w.finish_ahead();
    }
}
