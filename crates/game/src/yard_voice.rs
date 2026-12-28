//! A visitor hears each resident once on coming close, and hears answers whenever they speak to one.

use gem_audio::babble::{Words, seconds};
use gem_audio::speech::Speech;
use gem_audio::throat::Throat;
use gem_core::folk::{OUTFITTER, Person, person, voice};
use gem_core::{Ev, Event, Mob, Mode, Phase, World};

const BESIDE: f32 = 6.;
const FAR: f32 = 14.;
const WAIT: f64 = 0.65;
/// Seconds a line goes on after its noise.
const REST: f64 = 0.24;

#[derive(Default)]
pub(crate) struct YardVoice {
    visit: Option<(u32, u32, u32, gem_core::places::PlaceId)>,
    greeted: Vec<gem_core::map::MobKind>,
    line: Option<Line>,
    after: f64,
}

struct Line { who: &'static Person, text: String, at: f64, end: f64, over_menu: bool }

fn can_speak(m: &Mob) -> bool {
    !m.gone && !matches!(m.mode, Mode::Sleep | Mode::Flee | Mode::Stagger | Mode::Down | Mode::Dead)
}

fn throat(who: &Person, m: &Mob) -> Throat { Throat::mob(m, Some(who.name)).speaking() }

impl YardVoice {
    pub fn tick(&mut self, world: Option<&World>, events: &[Event], now: f64, paused: bool, fitting: bool) {
        let Some(w) = world.filter(|w| w.is_above() && w.phase == Phase::Play) else { *self = Self::default(); return; };
        let visit = (w.seed, w.cycle, w.ways.dives, w.floor.place);
        if self.visit != Some(visit) { *self = Self { visit: Some(visit), ..Self::default() }; }
        let reply = events.iter().rev().find_map(|e| {
            if e.kind == Ev::Outfit && e.cells == w.seated() as u64 { Some((&OUTFITTER, voice::FITTED)) }
            else { voice::heard(w, e) }
        });
        if let Some((who, text)) = reply {
            // What is written of the answer is all said, if it is theirs to say.
            let all = Some(w.notice.as_str()).filter(|_| text != voice::FITTED && (0. ..0.5).contains(&(w.time - w.notice_at))).and_then(voice::aloud);
            self.say(w, who, all.unwrap_or(text), now, fitting);
            return;
        }
        if paused || self.after > now { return; }
        let returning = w.ways.dives > 0;
        if let Some((who, _)) = w.mobs.iter().filter(|m| can_speak(m) && !self.greeted.contains(&m.kind)).filter_map(|m| {
            let who = person(m.kind)?;
            let p = &w.player;
            let d = (m.x - p.x).hypot(m.y - p.y);
            // Marek calls across the entrance, even if the player is still looking up the road.
            (d <= BESIDE && (who.kind == OUTFITTER.kind || gem_core::nav::clear(&w.floor, p.x, p.y, m.x, m.y, false))).then_some((who, d))
        }).min_by(|a, b| a.1.total_cmp(&b.1)) {
            self.say(w, who, who.greeting(returning), now, false);
        }
    }

    fn say(&mut self, w: &World, who: &'static Person, text: &str, now: f64, over_menu: bool) {
        if self.line.as_ref().is_some_and(|l| l.who.kind == who.kind && l.text == text && l.end > now) { return; }
        let Some(m) = w.mobs.iter().find(|m| m.kind == who.kind) else { return; };
        let end = now + seconds(text, &throat(who, m)) + REST;
        self.line = Some(Line { who, text: text.into(), at: now, end, over_menu });
        self.after = end + WAIT;
        if !self.greeted.contains(&who.kind) { self.greeted.push(who.kind); }
    }

    fn current<'a>(&self, w: &'a World, now: f64) -> Option<(&Line, &'a Mob, f32)> {
        let l = self.line.as_ref().filter(|l| w.is_above() && w.phase == Phase::Play && now < l.end)?;
        let m = w.mobs.iter().find(|m| m.kind == l.who.kind && can_speak(m))?;
        let d = (m.x - w.player.x).hypot(m.y - w.player.y);
        (d <= FAR).then_some((l, m, d))
    }

    pub fn audio(&self, w: &World, now: f64) -> Option<Speech> {
        let (l, m, _) = self.current(w, now)?;
        Some(Speech { words: Words::new(&l.text), throat: throat(l.who, m), within: f32::MAX, starts: l.at, elapsed: now - l.at, x: m.x, y: m.y, over_menu: l.over_menu })
    }

    pub fn subtitle(&self, w: &World, now: f64) -> Option<gem_ui::Speech<'_>> {
        let (l, m, _) = self.current(w, now)?;
        // Its letters come over as long as the noise takes.
        let all = l.text.chars().count();
        let through = (now - l.at) / (l.end - REST - l.at).max(0.01);
        let spoken = ((through * all as f64).ceil().max(0.) as usize).min(all);
        Some(gem_ui::Speech { who: l.who.name, mob: m.id, at: l.at, text: &l.text, spoken, left: (l.end - now) as f32, over_menu: l.over_menu, ..Default::default() })
    }
}
