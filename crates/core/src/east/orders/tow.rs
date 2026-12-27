//! An unfrozen crossing can be surveyed from the water. Readings are taken from the two dry banks.

use super::{Stage, Work};
use crate::World;
use crate::tuning::east::TOW_GRAB;

type Point = (f32, f32);

/// Distance along the cord, as a share of the crossing, when beside it.
fn beside([a, b]: [Point; 2], (x, y): Point) -> Option<f32> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.abs() + dy.abs();
    let (dx, dy) = (dx / len, dy / len);
    let (u, v) = (x - a.0, y - a.1);
    ((u * dy - v * dx).abs() <= TOW_GRAB).then_some((u * dx + v * dy) / len)
}

impl World {
    /// A swimmer needs open shallows as well as an open stretch in between.
    pub(super) fn tow_survey_open(&self) -> bool {
        let Some([a, b]) = self.shore_towline() else { return false; };
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx.abs() + dy.abs()) as u32;
        (1..len).all(|n| {
            let t = n as f32 / len as f32;
            !self.frozen_over(a.0 + dx * t, a.1 + dy * t)
        })
    }

    pub(super) fn tow_survey_words(&self, stage: Stage) -> Option<(String, Option<Work>)> {
        let words = match stage {
            Stage::TowShore => "Read the towline stake on the old Shore.",
            Stage::TowSwim | Stage::TowAcross => "Swim along the towline from the Shore to the cave bank.",
            Stage::TowBank => "Read the far towline stake from the dry cave bank.",
            _ => return None,
        };
        if stage != Stage::TowBank && !self.tow_survey_open()
            || stage == Stage::TowBank && self.cave_tow_stake().is_none() {
            let reason = if stage == Stage::TowBank { "The cave-bank stake is broken." }
                else { "The water has frozen or the line is broken." };
            return Some((format!("Set aside the towline survey. {reason}"), Some(Work::Leave)));
        }
        Some((words.into(), None))
    }

    pub fn tow_survey_mark(&self) -> Option<Point> {
        if !self.offers_field_survey() { return None; }
        match self.jobs.circuit.stage(self.floor.seed) {
            Stage::TowShore if self.tow_survey_open() => self.shore_towline().map(|[a, _]| a),
            Stage::TowSwim | Stage::TowAcross if self.tow_survey_open() => self.cave_tow_stake(),
            Stage::TowBank => self.cave_tow_stake(),
            _ => None,
        }
    }

    pub(crate) fn tow_survey_label(&self, cave_bank: bool) -> Option<&'static str> {
        if !self.offers_field_survey() || !crate::east::dry(&self.floor, self.floor.idx(self.player.x, self.player.y)) { return None; }
        match (self.jobs.circuit.stage(self.floor.seed), cave_bank) {
            (Stage::TowShore, false) if self.tow_survey_open() => Some("Take Ilse’s Shore reading"),
            (Stage::TowBank, true) => Some("Take Ilse’s cave bank reading"),
            _ => None,
        }
    }

    pub(crate) fn tow_survey_read(&mut self, cave_bank: bool) -> bool {
        if self.tow_survey_label(cave_bank).is_none() { return false; }
        let (stage, words) = if cave_bank {
            (Stage::TowReport, "Both banks are read. Bring the finished survey to Ilse.")
        } else {
            (Stage::TowSwim, "Shore reading taken. Wade to the drop, jump beside the cord and swim its length to the cave bank.")
        };
        self.jobs.circuit.stage = stage;
        self.write_checkpoint();
        self.say(words);
        true
    }

    pub(crate) fn tow_survey_step(&mut self) {
        let stage = self.jobs.circuit.stage(self.floor.seed);
        if !matches!(stage, Stage::TowSwim | Stage::TowAcross) || !self.offers_field_survey() { return; }
        let p = &self.player;
        let deep = |x, y| self.deep_water(self.floor.idx(x, y)) && !self.frozen_over(x, y);
        let (was, wet) = (deep(p.px, p.py), deep(p.x, p.y));
        if stage == Stage::TowSwim && (!wet || !p.motion.swim) { return; }
        let along = self.shore_towline().and_then(|ends| beside(ends, (p.x, p.y)));
        let next = match (stage, along) {
            (Stage::TowSwim, Some(a)) if a > 0. && a < 0.5 => Stage::TowAcross,
            (Stage::TowAcross, Some(a)) if wet && a > 0. && a < 1. => return,
            (Stage::TowAcross, Some(a)) if was && !wet && a > 0.5 && a <= 1. => Stage::TowBank,
            (Stage::TowAcross, _) => Stage::TowSwim,
            _ => return,
        };
        self.jobs.circuit.stage = next;
        self.write_checkpoint();
        if next == Stage::TowBank { self.say("Crossing surveyed. Climb onto the dry cave bank and read the stake."); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Post, tests::{ask, face, read, village}};
    use crate::{Input, Item, Phase, map::{ThingKind, Tile}, sim::Target};
    use gem_matter::same::Same;

    fn touch_stake(w: &mut World, (x, y): Point) {
        let id = w.floor.things.iter().find(|t| crate::towline::is_anchor(t) && (t.x, t.y) == (x, y)).unwrap().id;
        face(w, x, y, |t| matches!(*t, Target::Thing(n) if n == id));
        let aim = Some(w.player.face);
        w.step(&Input { aim, ..Default::default() });
        w.step(&Input { aim, use_: true, ..Default::default() });
    }

    fn two_surveys() -> World {
        let mut w = village();
        ask(&mut w, false);
        for [first, second] in [[Post::Shore, Post::Pass], [Post::Pass, Post::Shore]] {
            ask(&mut w, true);
            read(&mut w, first);
            read(&mut w, second);
            assert_eq!(w.jobs.circuit.stage, Stage::Report, "{}", w.notice);
            ask(&mut w, true);
            assert_eq!(w.jobs.circuit.stage, Stage::Idle, "{}", w.notice);
        }
        assert_eq!(w.jobs.circuit.runs, 2);
        w.lab_ice(0.);
        w
    }

    #[test]
    fn ilse_pays_once_for_swimming_the_line_after_two_dry_surveys() {
        let mut w = two_surveys();
        assert!(w.survey_order_note().unwrap().contains("Potion of Healing"));
        ask(&mut w, true);
        let [a, b] = w.shore_towline().unwrap();
        assert_eq!(w.jobs.circuit.stage, Stage::TowShore);
        assert_eq!(w.tow_survey_mark(), Some(a));
        touch_stake(&mut w, b);
        assert_eq!(w.jobs.circuit.stage, Stage::TowShore, "the far stake cannot begin the order");
        touch_stake(&mut w, a);
        assert_eq!(w.jobs.circuit.stage, Stage::TowSwim, "{}", w.notice);
        assert_eq!(w.tow_survey_mark(), Some(b));

        touch_stake(&mut w, b);
        assert_eq!(w.jobs.circuit.stage, Stage::TowSwim, "visiting both stakes by land is not a swim");
        w.lab_stand(a.0, a.1);
        let len = (b.0 - a.0).hypotenuse(b.1 - a.1);
        let (mx, my) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let mut wet = 0;
        let mut reloaded = false;
        let mut steps = 0;
        for n in 1..=60 * 18 {
            let remaining = (b.0 - w.player.x).hypotenuse(b.1 - w.player.y);
            let jump = n % 23 == 0 && (wet == 0 || remaining < 3.);
            w.step(&Input { mx, my, jump, aim: Some(my.arctangent2(mx)), ..Default::default() });
            if w.player.motion.swim { wet += 1; }
            if wet > 30 && !reloaded && w.jobs.circuit.stage == Stage::TowAcross {
                w.finish_ahead();
                w = World::resume(&w.save_exact()).expect("the exact save keeps a crossing in the water");
                assert_eq!(w.jobs.circuit.stage, Stage::TowAcross);
                reloaded = true;
            }
            if w.floor.tile(w.player.x, w.player.y) == Tile::Floor && (b.0 - w.player.x).hypotenuse(b.1 - w.player.y) < 0.6 {
                steps = n;
                break;
            }
        }
        assert!(steps > 0 && wet > 30 && reloaded, "{steps} steps, {wet} swimming, reload {reloaded}");
        assert_eq!(w.jobs.circuit.stage, Stage::TowBank, "{}", w.notice);
        println!("Seed 7: {steps} steps to the far bank, {wet} swimming, with one exact reload.");
        let rope = w.floor.things.iter().find(|t| t.kind == ThingKind::Rope && t.on && !t.gone).unwrap().id;
        w.lab_break(rope);
        touch_stake(&mut w, b);
        assert_eq!(w.jobs.circuit.stage, Stage::TowReport, "the reading is still possible after the swim: {}", w.notice);
        assert!(w.tow_survey_mark().is_none());
        w.lab_under();
        w.phase = Phase::Play;
        assert!(w.survey_order_note().is_none());
        w.finish_ahead();
        w = World::resume(&w.save_exact()).expect("the pending claim keeps through a dive");
        w.lab_up();
        w.phase = Phase::Play;
        w.sky.fix(Some(super::super::tests::FAIR));
        assert_eq!(w.jobs.circuit.stage, Stage::TowReport);

        let healing = |w: &World| w.player.items.iter().filter(|&&s| s == Item::Healing).count();
        let held = healing(&w);
        let prior = w.player.items.len();
        w.player.items.resize(w.player.slots, Item::Bomb);
        ask(&mut w, true);
        assert_eq!(healing(&w), held);
        assert!(w.survey_order_note().unwrap().contains("Make room"));
        w.player.items.truncate(prior);
        ask(&mut w, true);
        assert_eq!(healing(&w), held + 1);
        assert_eq!(w.jobs.circuit.runs, 3);
        ask(&mut w, true);
        assert_eq!(healing(&w), held + 1);
        assert_eq!(w.jobs.circuit.stage, Stage::First);
        w.audit().unwrap();
        w.finish_ahead();
    }

    #[test]
    fn a_frozen_lake_leaves_a_dry_survey_available() {
        let mut w = two_surveys();
        ask(&mut w, true);
        assert_eq!(w.jobs.circuit.stage, Stage::TowShore);
        w.lab_ice(0.8);
        assert!(w.survey_order_note().unwrap().contains("Set aside the towline survey"));
        ask(&mut w, true);
        assert_eq!(w.jobs.circuit.stage, Stage::Idle);
        assert_eq!(w.jobs.circuit.runs, 2);
        ask(&mut w, true);
        assert_eq!(w.jobs.circuit.stage, Stage::First);
        assert!(w.survey_order_note().unwrap().contains("Shore post first"));
        w.finish_ahead();
    }
}
