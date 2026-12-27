//! Ilse pays for a route surveyed against the country as it lies.

mod tow;

use super::{post, Post};
use crate::map::MobKind;
use crate::nav::clear;
use crate::tuning::east::TOW_SURVEY_EVERY;
use crate::{Item, Mob, Phase, World};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Stage {
    #[default] Unasked, Idle, First, Second, Report,
    TowShore, TowSwim, TowAcross, TowBank, TowReport,
}

impl Stage {
    fn tow(self) -> bool { matches!(self, Self::TowShore | Self::TowSwim | Self::TowAcross | Self::TowBank | Self::TowReport) }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Circuit { runs: u32, yard: u32, stage: Stage }

impl Circuit {
    pub(crate) fn known(self) -> bool { self.stage != Stage::Unasked }
    fn tow_turn(self) -> bool { self.runs % TOW_SURVEY_EVERY == TOW_SURVEY_EVERY - 1 }

    pub(crate) fn words(self) -> Option<String> {
        self.known().then(|| format!("{}:{}:{}", self.runs, self.yard, self.stage as u8))
    }

    pub(crate) fn read(s: &str) -> Option<Self> {
        let (runs, rest) = s.split_once(':')?;
        let (yard, stage) = rest.split_once(':')?;
        let (runs, yard) = (runs.parse().ok()?, yard.parse().ok()?);
        let stage = match stage {
            "1" => Stage::Idle, "2" => Stage::First, "3" => Stage::Second, "4" => Stage::Report,
            "5" => Stage::TowShore, "6" => Stage::TowSwim, "7" => Stage::TowAcross, "8" => Stage::TowBank, "9" => Stage::TowReport,
            _ => return None,
        };
        if stage == Stage::Idle && yard != 0 || stage != Stage::Idle && runs == u32::MAX { return None; }
        let circuit = Self { runs, yard, stage };
        if stage.tow() && !circuit.tow_turn() { return None; }
        Some(circuit)
    }

    fn stage(self, yard: u32) -> Stage {
        if self.known() && self.yard == yard { self.stage } else { Stage::Idle }
    }

    fn posts(self) -> [Post; 2] {
        if self.runs.is_multiple_of(2) { [Post::Shore, Post::Pass] } else { [Post::Pass, Post::Shore] }
    }
}

fn name(p: Post) -> &'static str { match p { Post::Shore => "Shore post", Post::Pass => "foothill post" } }

#[derive(Clone, Copy)]
enum Work { Mark, Begin, Leave, Report(Item), TakeTow }

impl World {
    fn offers_field_survey(&self) -> bool { self.phase == Phase::Play && self.village_jobs_here() }

    fn mark_works(&self, p: Post) -> bool {
        self.floor.things.iter().any(|t| post(t) == Some(p) && !t.gone && self.has_arm(t.id))
    }

    fn survey_work(&self) -> (String, Option<Work>) {
        let circuit = self.jobs.circuit;
        let stage = circuit.stage(self.floor.seed);
        let [first, second] = circuit.posts();
        if let Some(item) = match stage { Stage::Report => Some(Item::Mapping), Stage::TowReport => Some(Item::Healing), _ => None } {
            let name = item.info().name;
            return if self.player.items.len() < self.player.slots {
                (format!("Give Ilse your readings for a {name}"), Some(Work::Report(item)))
            } else { (format!("Ilse has a {name} for you. Make room in your satchel."), None) };
        }
        if circuit.runs == u32::MAX { return ("Ilse’s survey book is full.".into(), None); }
        if let Some(words) = self.tow_survey_words(stage) { return words; }
        if stage == Stage::Idle && circuit.tow_turn() && !self.player.gear.cracked && self.tow_survey_open() {
            return ("Survey the towline for a Potion of Healing. Start at the old Shore stake.".into(), Some(Work::TakeTow));
        }
        if self.east_surveyed() && (!self.mark_works(second) || stage != Stage::Second && !self.mark_works(first)) {
            return if matches!(stage, Stage::First | Stage::Second) {
                ("Set aside the survey\nA post is broken or missing.".into(), Some(Work::Leave))
            } else { ("Ilse needs both survey posts to be standing and working.".into(), None) };
        }
        if self.player.gear.cracked { return ("Ilse needs sound glass for a survey. Stand to ask about a new lens.".into(), None); }
        if !self.east_surveyed() {
            return ("Ask Ilse to mark the eastern trail for a survey".into(), Some(Work::Mark));
        }
        match stage {
            Stage::First => (format!("Read the {} first for Ilse.", name(first)), None),
            Stage::Second => (format!("Now read the {} for Ilse.", name(second)), None),
            _ => (format!("Take a field survey\nRead the {}, then the {}.", name(first), name(second)), Some(Work::Begin)),
        }
    }

    pub fn survey_order_note(&self) -> Option<String> {
        if !self.offers_field_survey() { return None; }
        let circuit = self.jobs.circuit;
        let (words, work) = self.survey_work();
        let mut words = words.replace('\n', " ");
        if work.is_some() {
            if !words.ends_with('.') { words.push('.'); }
            words.push_str(" Crouch and Use at Ilse.");
        }
        if circuit.runs == 1 { words.push_str(" Ilse has filed one survey."); }
        else if circuit.runs > 1 { words.push_str(&format!(" Ilse has filed {} surveys.", circuit.runs)); }
        Some(words)
    }

    pub(crate) fn ilse_survey_offer(&self, m: &Mob) -> Option<(String, bool)> {
        let p = &self.player;
        if m.kind != MobKind::Watcher || !self.offers_field_survey() || p.motion.bend < 0.5
            || !self.level_with(m.x, m.y) || !clear(&self.floor, p.x, p.y, m.x, m.y, false) { return None; }
        let (words, work) = self.survey_work();
        Some((words, work.is_some()))
    }

    pub(crate) fn orders_from_ilse(&mut self, who: usize) {
        let Some(work) = self.survey_work().1 else { return };
        match work {
            Work::Report(item) => {
                self.give(item);
                self.know(item);
                self.jobs.circuit = Circuit { runs: self.jobs.circuit.runs + 1, yard: 0, stage: Stage::Idle };
                self.say(format!("Ilse files both readings and gives you a {}.", item.info().name));
            }
            Work::TakeTow => {
                self.jobs.circuit = Circuit { runs: self.jobs.circuit.runs, yard: self.floor.seed, stage: Stage::TowShore };
                self.say("Ilse marks the towline survey. Read the Shore stake, swim beside the cord to the cave bank, then read the far stake.");
            }
            Work::Leave => {
                let tow = self.jobs.circuit.stage.tow();
                self.jobs.circuit = Circuit { runs: self.jobs.circuit.runs, yard: 0, stage: Stage::Idle };
                self.say(if tow { "Ilse sets the towline survey aside. Ask for a dry survey while the crossing is closed." }
                    else { "Ilse sets the survey aside until there are two sound posts." });
            }
            Work::Mark | Work::Begin => {
                let [first, second] = self.jobs.circuit.posts();
                let marking = matches!(work, Work::Mark);
                let had_quarry = self.cave_stone_brief().0.is_some();
                if marking { self.home.folk[who].dealt = true; }
                self.east_lays();
                if marking && ![first, second].into_iter().all(|p| self.mark_works(p)) {
                    self.write_checkpoint();
                    self.say("Ilse could not set two sound posts for this yard.");
                    return;
                }
                self.jobs.circuit = Circuit { runs: self.jobs.circuit.runs, yard: self.floor.seed, stage: Stage::First };
                let quarry = if !had_quarry && self.cave_stone_brief().0.is_some() {
                    ". The old cave mooring is marked under Road orders, in Projects"
                } else { "" };
                self.say(format!("Ilse’s map marks the posts. Read the {}, then the {}, and bring her both readings{quarry}.", name(first), name(second)));
            }
        }
        self.write_checkpoint();
    }

    pub(super) fn survey_post_read(&mut self, p: Post) -> &'static str {
        if !self.offers_field_survey() { return ""; }
        let circuit = self.jobs.circuit;
        let [first, second] = circuit.posts();
        let (stage, words) = match circuit.stage(self.floor.seed) {
            Stage::First if p == first => (
                Stage::Second,
                if second == Post::Shore { "\nFirst reading taken. Now read the Shore post." }
                else { "\nFirst reading taken. Now read the foothill post." },
            ),
            Stage::Second if p == second => (Stage::Report, "\nBoth readings taken. Bring them to Ilse."),
            Stage::First => return "\nIlse asked for the other post first.",
            _ => return "",
        };
        self.jobs.circuit.stage = stage;
        self.write_checkpoint();
        words
    }
}

#[cfg(test)]
mod tests {
    use gem_matter::same::Same;
    use super::*;
    use crate::{Delver, Input, home::Home, sim::Target, sky::Weather, village_jobs::Jobs};

    pub(super) const FAIR: Weather = Weather { hour: 12., warm: 14., cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0. };

    pub(super) fn village() -> World {
        let mut w = World::above_as(7, Delver::ALL[0], 7, Home { road: true, ..Default::default() }, Default::default());
        w.sky.fix(Some(FAIR));
        w
    }

    pub(super) fn face(w: &mut World, x: f32, y: f32, target: impl Fn(&Target) -> bool) {
        for i in 0..16 {
            let a = i as f32 * std::f32::consts::TAU / 16.;
            let (px, py) = (x + a.cosine() * 1.1, y + a.sine() * 1.1);
            let at = w.floor.idx(px, py);
            if !super::super::dry(&w.floor, at) { continue; }
            w.lab_stand(px, py);
            w.player.face = (y - py).arctangent2(x - px);
            if w.target().is_some_and(|(t, _)| target(&t)) { return; }
        }
        panic!("no real Use position for {x},{y}");
    }

    pub(super) fn ask(w: &mut World, low: bool) {
        let m = w.mobs.iter().find(|m| m.kind == MobKind::Watcher).unwrap();
        let id = m.id;
        face(w, m.x, m.y, |t| matches!(*t, Target::Folk(n) if n == id));
        let aim = Some(w.player.face);
        for _ in 0..23 { w.step(&Input { aim, low, ..Default::default() }); }
        let (target, prompt) = w.target().expect("Ilse stays in reach");
        assert!(matches!(target, Target::Folk(n) if n == id), "{}", prompt.text);
        if prompt.ok { w.step(&Input { aim, low, use_: true, ..Default::default() }); }
    }

    pub(super) fn read(w: &mut World, which: Post) {
        let t = w.floor.things.iter().find(|t| post(t) == Some(which)).unwrap();
        let id = t.id;
        face(w, t.x, t.y, |t| matches!(*t, Target::Thing(n) if n == id));
        let aim = Some(w.player.face);
        w.step(&Input { aim, ..Default::default() });
        w.step(&Input { aim, use_: true, ..Default::default() });
    }

    #[test]
    fn survey_route_survives_a_dive_and_pays_once_before_reversing() {
        let mut w = village();
        let maps = |w: &World| w.player.items.iter().filter(|&&s| s == Item::Mapping).count();
        assert!(w.east_marks().next().is_none() && !w.player.gear.cracked);
        ask(&mut w, false);
        ask(&mut w, true);
        assert_eq!(w.jobs.circuit.stage, Stage::First, "{}", w.notice);
        assert_eq!(w.east_marks().count(), 2);
        assert!(w.east_reading().dry.is_some());
        assert!(w.survey_order_note().unwrap().contains("Shore post first"));
        let cave = crate::road_orders::Project::Lightstone;
        assert!(w.project_brief(cave).is_some_and(|b| b.at.is_some()), "the surveyed cave has a quarry mark");
        let mut short = World::resume(&w.checkpoint_now()).expect("a short save keeps the marks and the survey");
        short.phase = Phase::Play;
        assert_eq!(short.east_marks().collect::<Vec<_>>(), w.east_marks().collect::<Vec<_>>());
        assert_eq!(short.jobs.circuit, w.jobs.circuit);
        short.finish_ahead();

        read(&mut w, Post::Pass);
        assert!(w.notice.contains("other post first"), "{}", w.notice);
        read(&mut w, Post::Shore);
        assert!(w.notice.contains("First reading taken"), "{}", w.notice);
        read(&mut w, Post::Shore);
        assert_eq!(w.jobs.circuit.stage, Stage::Second);
        w.lab_under();
        w.phase = Phase::Play;
        assert!(w.survey_order_note().is_none());
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("the exact save keeps a reading across a descent");
        w.lab_up();
        w.phase = Phase::Play;
        w.sky.fix(Some(FAIR));
        assert!(w.survey_order_note().unwrap().contains("foothill post"));
        read(&mut w, Post::Pass);
        assert!(w.notice.contains("Both readings taken"), "{}", w.notice);

        let start = maps(&w);
        let count = w.player.items.len();
        w.player.items.resize(w.player.slots, Item::Bomb);
        ask(&mut w, true);
        assert_eq!(maps(&w), start);
        assert!(w.survey_order_note().unwrap().contains("Make room"));
        w.player.items.truncate(count);
        ask(&mut w, true);
        assert!(w.notice.contains("gives you a Scroll of Mapping"), "{}", w.notice);
        assert_eq!(maps(&w), start + 1);
        assert_eq!(w.jobs.circuit.runs, 1);
        let mut short = World::resume(&w.checkpoint_now()).expect("reward and completion share the checkpoint");
        short.lab_under();
        assert_eq!(maps(&short), start + 1, "the reward is available for the next expedition");
        short.finish_ahead();
        ask(&mut w, true);
        assert_eq!(maps(&w), start + 1);
        assert!(w.survey_order_note().unwrap().contains("foothill post first"));
        read(&mut w, Post::Pass);
        assert!(w.survey_order_note().unwrap().contains("Now read the Shore post"));
        w.floor.things.iter_mut().find(|t| post(t) == Some(Post::Pass)).unwrap().gone = true;
        assert!(w.survey_order_note().unwrap().contains("Now read the Shore post"));
        read(&mut w, Post::Shore);
        assert_eq!(w.jobs.circuit.stage, Stage::Report, "a reading is kept if its post breaks afterward");
        w.finish_ahead();
    }

    #[test]
    fn survey_orders_reject_bad_saves_and_can_be_set_aside() {
        let job = |s: &str| Jobs::read(s, "jobs");
        assert_eq!(job("run4"), Some(Jobs::default()));
        let saved = " jobs=watcher:1:0,survey:1:7:2";
        assert_eq!(job(saved).unwrap().words("jobs"), saved);
        for broken in ["survey:1:7:0", "survey:1:7:1", "survey:1:7:5", "survey:2:7:10", "survey:0:0:1,survey:0:0:1"] {
            assert!(job(&format!("run4 jobs={broken}")).is_none());
        }

        let mut w = village();
        ask(&mut w, false);
        ask(&mut w, true);
        w.floor.things.iter_mut().find(|t| post(t) == Some(Post::Pass)).unwrap().gone = true;
        assert!(w.survey_order_note().unwrap().contains("broken or missing"));
        ask(&mut w, true);
        assert_eq!(w.jobs.circuit.stage, Stage::Idle);
        assert_eq!(w.jobs.circuit.runs, 0);
        assert!(w.survey_order_note().unwrap().contains("both survey posts"));
        w.finish_ahead();
    }
}
