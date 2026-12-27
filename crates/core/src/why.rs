//! Why did that happen? A short log for the lab: what the last steps did, and by which rule. It is told by the events, by a
//! few places in the rules that know something no event says, and by looking at every body before and after. It also times
//! the parts of a step. Nothing asks it anything: with it or without it a world does the same, and a run has none.

use gem_matter::same::{Alike, Same};
use crate::state::*;
use crate::tuning::{able::{BEATS, BLIND, UNARMED}, ether::ENOUGH, minds::{CRAWLS, FLIES}};
use crate::map::MobKind;
use gem_matter::{Can, Zone, bank};
use std::collections::VecDeque;

/// How many lines are kept, for how many seconds the same thing again is the same line, and how fast a time follows what it is of.
const LINES: usize = 60;
const SAME: f32 = 2.;
const FOLLOWS: f32 = 0.05;
/// Legs carry it as fast as they can; from here down that is slow enough to be seen.
const LIMPS: f32 = 0.95;

#[derive(Clone, Debug)]
pub struct Line { /// Of the world, when it last happened.
    pub at: f32, pub says: String, pub times: u32, /// What it adds up, if it tells of pieces: a roof is fifty of them, and as fifty lines they push out why it fell.
    heap: Option<Heap> }
/// Pieces of one stuff that all came down, or all came apart: how many grains' weight together, and how fast the fastest was.
#[derive(Clone, Copy, Debug)]
struct Heap { kind: Ev, stuff: usize, grains: u64, fast: f32 }
impl Heap {
    fn of(e: &Event) -> Option<Heap> { matches!(e.kind, Ev::PieceDown | Ev::ComesApart).then(|| Heap { kind: e.kind, stuff: e.n as usize, grains: e.cells as u64, fast: e.n.fract() * 10. }) }
    fn says(&self, many: bool) -> String {
        let stuff = gem_matter::Stuff::ALL.get(self.stuff).map_or("something", |s| s.row().name);
        if self.kind == Ev::ComesApart { return format!("{stuff} of {} grains' weight came apart", self.grains); }
        format!("{stuff} came down: {} grains' weight{} at {:.1} a second", self.grains, if many { ", the fastest" } else { "" }, self.fast)
    }
}
/// What a body could do when it was last looked at.
#[derive(Clone)]
struct Was { id: u32, can: [f32; Can::ALL.len()] }
#[derive(Clone, Default)]
pub struct Why {
    /// Newest last.
    pub lines: VecDeque<Line>, /// Milliseconds of a step, by part, smoothed. Empty without a clock.
    pub work: Vec<(&'static str, f32)>,
    clock: Option<fn() -> f64>, last: f64, from: usize, was: Vec<Was>,
}
impl Why {
    fn say(&mut self, at: f32, says: String) {
        if let Some(l) = self.lines.iter_mut().rev().take(8).find(|l| l.says == says && at - l.at < SAME) { (l.at, l.times) = (at, l.times + 1); return; }
        if self.lines.len() == LINES { self.lines.pop_front(); }
        self.lines.push_back(Line { at, says, times: 1, heap: None });
    }
    /// One more piece, in the line of those that came down with it if there is one.
    fn heaps(&mut self, at: f32, h: Heap) {
        for l in self.lines.iter_mut().rev().take(8) {
            let Some(o) = l.heap.as_mut().filter(|o| (o.kind, o.stuff) == (h.kind, h.stuff) && at - l.at < SAME) else { continue };
            *o = Heap { grains: o.grains + h.grains, fast: o.fast.larger(h.fast), ..h };
            (l.says, l.at, l.times) = (o.says(true), at, l.times + 1);
            return;
        }
        self.say(at, h.says(false));
        if let Some(l) = self.lines.back_mut() { l.heap = Some(h); }
    }
}

/// The name of a variant as words: "TorchStub" is a torch stub, "Rubble2" is rubble, "WSword" a sword.
pub fn plain(v: &dyn std::fmt::Debug) -> String {
    let v = format!("{v:?}");
    let v: Vec<char> = v.chars().filter(|c| c.is_alphabetic()).collect();
    // One capital before another only says what sort of thing it is.
    let v = if v.len() > 2 && v[0].is_uppercase() && v[1].is_uppercase() { &v[1..] } else { &v[..] };
    let mut s = String::new();
    for (i, c) in v.iter().enumerate() { if i > 0 && c.is_uppercase() { s.push(' '); } s.extend(c.to_lowercase()); }
    s
}
/// The same with a capital, to begin with.
pub fn title(v: &dyn std::fmt::Debug) -> String { let mut s = plain(v); if let Some(c) = s.get_mut(..1) { c.make_ascii_uppercase(); } s }
fn creature(k: MobKind) -> String { if k == MobKind::Crown { "Crown Warden".into() } else { title(&k) } }

impl World {
    /// From now on it is written down. `clock` gives milliseconds; the rules have none of their own.
    pub fn watch(&mut self, clock: Option<fn() -> f64>) { self.sim.why = Some(Box::new(Why { clock, from: self.events.len(), ..Default::default() })); }
    pub fn forget_why(&mut self) { if let Some(y) = &mut self.sim.why { y.lines.clear(); } }
    pub fn why(&self) -> Option<&Why> { self.sim.why.as_deref() }
    /// Says a thing no rule and no event says.
    pub(crate) fn because(&mut self, says: impl FnOnce() -> String) { let at = self.time; if let Some(y) = &mut self.sim.why { y.say(at, says()); } }

    #[inline]
    pub(crate) fn why_begin(&mut self) { let n = self.events.len(); if let Some(y) = &mut self.sim.why { y.from = n; if let Some(c) = y.clock { y.last = c(); } } }
    /// Everything since the last mark was this.
    #[inline]
    pub(crate) fn why_mark(&mut self, of: &'static str) {
        let Some(y) = &mut self.sim.why else { return };
        let Some(c) = y.clock else { return };
        let (now, k) = (c(), y.work.iter().position(|w| w.0 == of).unwrap_or_else(|| { y.work.push((of, 0.)); y.work.len() - 1 }));
        y.work[k].1 += ((now - y.last) as f32 - y.work[k].1) * FOLLOWS;
        y.last = now;
    }
    #[inline]
    pub(crate) fn why_met(&mut self, row: usize) { self.because(|| bank::fact(row)); }
    #[inline]
    pub(crate) fn why_loose(&mut self, n: usize) { if n > 0 { self.because(|| format!("came loose: {n} grains had no way to the heart")); } }
    pub(crate) fn why_ends(&mut self, m: &Mob, by_blow: bool) {
        self.because(|| {
            let heart = m.body.share(Zone::Heart);
            if by_blow { format!("{} ends: no life left in it", creature(m.kind)) }
            else if let Some((z, needs)) = m.vital_loss() {
                format!("{} ends: {} {:.0}%, needs more than {:.0}%", creature(m.kind), crate::bench::ZONES[z as usize], m.body.share(z) * 100., needs * 100.)
            } else if heart <= BEATS { format!("{} ends: heart {:.0}%, needs {:.0}%", creature(m.kind), heart * 100., BEATS * 100.) } else { format!("{} ends: under {:.0}% of it left", creature(m.kind), ENOUGH * 100.) }
        });
    }

    /// Reads what the step, or somebody in the lab, has just done.
    pub(crate) fn why_end(&mut self) {
        let Some(mut y) = self.sim.why.take() else { return };
        for e in self.events.get(y.from..).unwrap_or(&[]) { if let Some(h) = Heap::of(e) { y.heaps(self.time, h); } else if let Some(l) = self.reads(e) { y.say(self.time, l); } }
        y.from = self.events.len();
        let mut was = std::mem::take(&mut y.was);
        was.retain(|w| self.mobs.iter().any(|m| m.id == w.id && m.mode != Mode::Dead));
        for m in self.mobs.iter().filter(|m| m.mode != Mode::Dead && !m.body.skin.is_empty()) {
            let can: [f32; Can::ALL.len()] = std::array::from_fn(|k| Can::ALL.get(k).map_or(1., |c| m.can(*c)));
            let i = was.iter().position(|w| w.id == m.id).unwrap_or_else(|| { was.push(Was { id: m.id, can: [1.; Can::ALL.len()] }); was.len() - 1 });
            let had = std::mem::replace(&mut was[i].can, can);
            let organs = &gem_matter::anatomy(m.figure()).organs;
            for (k, c) in Can::ALL.iter().enumerate() {
                // Going down past one of these, and no further; coming back up is said by the one that is left.
                let steps: &[(f32, &str)] = match c { Can::See => &[(BLIND, "is blind")], Can::Walk => &[(CRAWLS, "crawls"), (LIMPS, "limps")], Can::Strike => &[(UNARMED, "cannot strike")], Can::Fly => &[(FLIES, "cannot fly")], Can::Grip => &[(f32::MIN_POSITIVE, "cannot hold a thing")], Can::Claw => &[], Can::Talk => &[(f32::MIN_POSITIVE, "cannot talk")] };
                let Some((_, what)) = steps.iter().find(|s| can[k] < s.0) else { if had[k] < steps.last().map_or(0., |s| s.0) { y.say(self.time, format!("{} is whole enough again to {}", creature(m.kind), c.name())); } continue };
                if steps.iter().find(|s| had[k] < s.0).is_some_and(|s| s.1 == *what) { continue; }
                let worst = organs.iter().filter(|o| o.can == *c).flat_map(|o| o.of.iter().copied()).min_by(|a, b| m.body.share(*a).against(&m.body.share(*b)));
                y.say(self.time, match worst { Some(z) => format!("{} {} {:.0}%: {what}", creature(m.kind), crate::bench::ZONES[z as usize], m.body.share(z) * 100.), None => format!("{} {what}", creature(m.kind)) });
            }
        }
        y.was = was;
        self.sim.why = Some(y);
    }
    fn reads(&self, e: &Event) -> Option<String> {
        let who = e.mob.map_or("somebody".into(), creature);
        let figure = |n: usize| gem_matter::Figure::ALL.get(n).map_or("it".into(), |f| plain(f));
        Some(match e.kind {
            Ev::Shed => format!("{who}: {} grains off", e.cells),
            Ev::Crunch => format!("{who}: {:.0}% of the blow came through the iron, and {} grains broke under it", e.n * 100., e.cells),
            Ev::Skids => format!("{who}: the point met whole iron and slid off"),
            Ev::Clang => format!("{who}: armour took {:.0}% of the blow", e.n * 100.),
            Ev::Chip => format!("{}: {} grains out", figure(e.n as usize), e.cells),
            Ev::Smash => format!("{} broke: its top is not joined to its foot any more", figure((e.cells as usize).wrapping_sub(1))),
            Ev::Ignite => format!("fire at {}, {}: fuel for {:.0} s", e.x as i32, e.y as i32, e.n),
            Ev::Consumed => "burnt to nothing".into(),
            Ev::Disarm => "what it held left its hand".into(),
            Ev::Rearm => "took something up from the floor".into(),
            Ev::Knit => "loose grains climbed back on".into(),
            Ev::HuskRise => "loose ether stood up as a Husk".into(),
            Ev::Pour => format!("{} runs out", gem_matter::Stuff::ALL.get(e.n as usize).map_or("something", |s| bank::name(*s))),
            Ev::IronHums => format!("iron out there has {:.0} % of the charge it can hold", e.n * 100.),
            Ev::Arc => format!("a charge ran through {:.0} wet cells", e.n),
            Ev::Freeze => format!("{:.0} cells went to ice", e.n),
            Ev::IceBreaks => format!("ice broke: {:.0} grains", e.n),
            Ev::PillarGives => "a pillar gives: more is asked of what is left than that bears".into(),
            Ev::Holds => "a cracked roof holds: what fell beside it hangs on it no more".into(),
            Ev::RoofFall => "the roof came down where it hung lowest".into(),
            Ev::WallFall => "a cracked wall has had all it can take".into(),
            Ev::DoorFall => "a door fell in: too little of it left".into(),
            Ev::BladeLit => "your blade took fire".into(),
            Ev::Flash => format!("the air went off, {:.0} tiles of it", e.n),
            Ev::Bubble => "something bubbles up out of the low air".into(),
            Ev::Cough => format!("{} cannot breathe this", if e.n > 0. { "you".into() } else { who }),
            Ev::Nick => format!("your edge is {:.0}% gone", e.n * 100.),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Figure, bank::MEETINGS};

    /// Fifty stones of one roof were fifty lines of sixty, and why it fell was not among them any more.
    #[test]
    fn what_comes_down_together_is_one_line() {
        let mut w = World::lab(5);
        w.watch(None);
        let mut tell = |after: f32, kind, n: f32, cells| { w.time += after; w.why_begin(); w.events.push(Event { kind, n, cells, ..Default::default() }); w.why_end(); w.why().unwrap().lines.iter().map(|l| (l.says.clone(), l.times)).collect::<Vec<_>>() };
        let (stone, iron) = (gem_matter::Stuff::Stone as usize as f32, gem_matter::Stuff::Iron as usize as f32);
        tell(0., Ev::RoofFall, 1., 0);
        assert_eq!(tell(0., Ev::PieceDown, stone + 0.25, 7)[1], ("stone came down: 7 grains' weight at 2.5 a second".into(), 1));
        for _ in 0..98 { tell(0.02, Ev::PieceDown, stone + 0.5, 10); }
        tell(0., Ev::ComesApart, stone, 4);
        tell(0., Ev::PieceDown, iron + 0.25, 1);
        let all = tell(0., Ev::PieceDown, stone + 0.25, 3);
        assert_eq!(all.len(), 4, "{all:?}");
        assert!(all[0].0.contains("the roof came down"));
        assert_eq!(all[1], ("stone came down: 990 grains' weight, the fastest at 5.0 a second".into(), 100));
        // Another fall, later, is another line.
        assert_eq!(tell(SAME * 1.5, Ev::PieceDown, stone + 0.25, 3).len(), 5);
    }

    /// "resin met ember: Soak" stood on this page. Whatever is added to the tables, only words come out here.
    #[test]
    fn no_code_name_reaches_the_page() {
        let mut w = World::lab(5);
        w.watch(None);
        for (i, (_, _, how)) in MEETINGS.into_iter().enumerate() {
            w.why_met(i);
            let how = format!("{how:?}");
            let code = how.split('(').next().unwrap();
            let says = &w.why().unwrap().lines.back().unwrap().says;
            assert!(says.ends_with('.') && says.starts_with(char::is_uppercase) && !says[1..].contains(char::is_uppercase), "{says}");
            assert!(says.split(|c: char| !c.is_alphabetic()).skip(1).all(|t| t != code) && !says.contains("ember"), "{says}");
        }
        let words = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_lowercase() || c == ' ') && s.split(' ').all(|t| t.len() > 1);
        for f in Figure::ALL { assert!(words(&plain(f)), "{f:?}: {}", plain(f)); }
        assert_eq!([plain(&Figure::TorchStub), plain(&Figure::Rubble2), plain(&Figure::WSword), creature(MobKind::Bonehand)], ["torch stub", "rubble", "sword", "Bonehand"]);
        for (k, f) in Figure::ALL.iter().enumerate() {
            let says = w.reads(&Event { kind: Ev::Smash, cells: k as u64 + 1, ..Default::default() }).unwrap();
            assert!(!says.contains(&format!("{f:?}")), "{says}");
        }
    }
}
