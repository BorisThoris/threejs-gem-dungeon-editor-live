//! The bell raised outside the village lodge after the Crown. A night missed can be called for again.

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
        if !self.has_village_festival() || !self.floor.things.iter().any(|t| is_bell(t) && !t.gone && t.on) { return None; }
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
            ("The village lanterns are up until dawn", false)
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
        self.sky.lanterns = self.sky.night_no().saturating_add(1);
        self.floor.things[t.id].on = true;
        self.chime_rings(t.id, true);
        let message = if self.village_star_at().is_some() {
            "The village lanterns go up. The map shows where a star has fallen."
        } else {
            "The village lanterns go up. The bell will mark a fallen star when there is one."
        };
        self.say(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input, Phase, Records};

    fn visit(seed: u32, won: bool) -> World {
        let records = Records { deeds: if won { vec![Deed::Crowned] } else { vec![Deed::Escape] }, ..Default::default() };
        World::above_as(seed, Delver::ALL[0], 7, Default::default(), crate::house::Shown::of(&records))
    }

    fn ring(w: &mut World) {
        let bell = w.floor.things.iter().find(|t| is_bell(t) && !t.gone).expect("a bell for the village").id;
        use_from(w, bell);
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
            let w = World::above_as(seed, Delver::ALL[0], 7, crate::home::Home { road: true, ..Default::default() },
                crate::house::Shown { deeds: vec![Deed::Crowned], ..Default::default() });
            let f = &w.floor;
            let bell = f.things.iter().find(|t| is_bell(t)).unwrap_or_else(|| panic!("no bell at seed {seed}"));
            let (dx, dy) = bell.out();
            assert_eq!(f.tile(bell.x - dx * 0.15, bell.y - dy * 0.15), Tile::Wall);
            let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 2).unwrap();
            assert!((bell.x - stair.x).abs().larger((bell.y - stair.y).abs()) >= BELL_STAIR_CLEAR);
            let paths = f.steps(f.start);
            assert!(paths[f.idx(bell.x + dx * 1.05, bell.y + dy * 1.05)] < u16::MAX, "seed {seed}: the bell cannot be reached");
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
