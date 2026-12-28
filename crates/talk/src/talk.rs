//! Turns. One speaks at a time; whoever has the most telling thing to say says it; what is urgent cuts off what is not; a
//! line may ask for a reply, and if nobody has one, that is the answer. What has been said is used up.

use crate::facts::*;
use crate::rules::*;
use gem_core::life::senses::Sense;
use gem_core::rng::{Rng, hash};
use std::collections::BTreeMap;

/// How long a piece takes, as 333 recordings had it: so long before the voice begins and after it ends, and letters a second.
/// Then the breath between two pieces, and the pause between two turns.
pub const LEAD: f64 = 0.12;
pub const TAIL: f64 = 0.3;
pub const RATE: f64 = 23.;
pub const JOIN: f64 = 0.12;
pub const PAUSE: f64 = 0.3;
/// Seconds after which news is old and is not said any more.
pub const STALE: f64 = 2.6;
/// Runs until small talk that has been heard is fresh again, and seconds until any unhurried piece is.
pub const TIRED: u32 = 6;
pub const AGAIN: f64 = 600.;
/// Letters without which a line that was cut off is no line, and seconds that anything urgent is let have.
const HEARD: usize = 9;
const HAS: f64 = 0.8;
/// Seconds of nothing after a talk before the next begins.
const LANDS: f64 = 3.5;
/// Those whose turn it could be are as good as each other within this much.
const TIES: f32 = 0.25;

/// What has been heard, by its number, and in which run last. It goes into the records.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said(pub BTreeMap<u32, u32>);
/// As many as are kept: the oldest go first.
pub const KEPT: usize = 300;
impl Said {
    pub fn ran(&self, id: u32) -> Option<u32> { self.0.get(&id).copied() }
    pub fn text(&self) -> String {
        let mut all: Vec<(u32, u32)> = self.0.iter().map(|(k, r)| (*r, *k)).collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.truncate(KEPT);
        all.iter().map(|(r, k)| format!("{k:x}.{r:x}")).collect::<Vec<_>>().join(",")
    }
    /// What cannot be read is passed over.
    pub fn read(text: &str) -> Said { Said(text.split(',').filter_map(|p| { let (k, r) = p.split_once('.')?; Some((u32::from_str_radix(k, 16).ok()?, u32::from_str_radix(r, 16).ok()?)) }).take(KEPT).collect()) }
    /// What was heard on either of two machines, and when last.
    pub fn with(mut self, o: Said) -> Said { for (k, r) in o.0 { let n = self.0.entry(k).or_insert(r); *n = r.max(*n); } self }
}

/// Something said. Times are seconds of play.
#[derive(Clone, Debug)]
pub struct Line {
    pub who: Who, pub at: f64, pub end: f64, /// What is written. Shorter than what was meant if they were cut off.
    pub text: String,
    pub pieces: Vec<String>, pub reading: Reading, pub rule: usize, pub haste: f32, pub mood: Mood, pub cut: bool,
}
impl Line {
    /// When each piece begins, and with which letter of the text.
    fn starts(&self) -> impl Iterator<Item = (f64, usize, usize)> { let (mut t, mut i) = (self.at, 0); self.pieces.iter().map(move |p| { let n = p.chars().count(); let at = (t, i, n); (t, i) = (t + takes(n) + JOIN, i + n + 1); at }) }
    /// When a letter is spoken, and how many letters have been by some time.
    pub fn when(&self, letter: usize) -> f64 { self.starts().filter(|s| s.1 <= letter).last().map_or(self.at, |(t, i, _)| t + LEAD + (letter - i) as f64 / RATE) }
    pub fn spoken(&self, t: f64) -> usize { self.starts().filter(|s| s.0 <= t).last().map_or(0, |(at, i, n)| i + (((t - at - LEAD).max(0.) * RATE) as usize).min(n)) }
    /// Which piece has the turn now, and when its words begin.
    pub fn piece_at(&self, t: f64) -> Option<(&str, f64)> {
        if t < self.at || t >= self.end { return None; }
        let mut at = self.at;
        for piece in &self.pieces {
            let end = at + takes(piece.chars().count());
            if t < end { return Some((piece, at + LEAD)); }
            at = end + JOIN;
        }
        None
    }
    pub fn lie(&self) -> bool { !RULES[self.rule].row.lie.is_empty() } pub fn id(&self) -> &'static str { &RULES[self.rule].id }
}
/// Seconds for a piece of so many letters.
pub fn takes(letters: usize) -> f64 { LEAD + letters as f64 / RATE + TAIL }

/// Something that asks to be answered, when, and by whom not.
#[derive(Clone, Debug)]
struct Cue { due: f64, nth: u32, /// When it was news.
    since: f64, on: String, not: Option<Who>, way: Option<usize> }

pub struct Talk {
    seed: u32, run: u32, pub said: Said, /// Everybody within earshot who could speak.
    pub folk: Vec<Speaker>,
    /// Whether anybody may say what can wait. Not while the Warden is near and unseen.
    pub small: bool, /// How many more lines there is room for here.
    pub room: u32,
    /// The newest line, over or not. Those that are done with, and how often something was asked and nobody had an answer.
    pub now: Option<Line>, pub done: Vec<Line>, pub hushes: u32,
    here: Vec<Option<f64>>, heard: BTreeMap<(Who, String), f64>, cues: Vec<Cue>, nth: u32,
}

impl Talk {
    pub fn new(seed: u32, run: u32, said: Said) -> Talk { Talk { seed, run, said, folk: vec![], small: true, room: u32::MAX, now: None, done: vec![], hushes: 0, here: vec![None; RULES.len()], heard: BTreeMap::new(), cues: vec![], nth: 0 } }
    fn dice(&self, why: &str) -> Rng { Rng::named(self.seed, &format!("talk/{}/{why}", self.run)) }
    pub fn who(&mut self, who: Who) -> Option<&mut Speaker> { self.folk.iter_mut().find(|s| s.who == who) }
    pub fn talking(&self, t: f64) -> bool { self.now.as_ref().is_some_and(|l| t < l.end) }
    /// Nothing is being said, nothing is about to be, and the last of it has had time to land.
    pub fn quiet(&self, t: f64) -> bool { !self.talking(t) && self.cues.is_empty() && self.done.last().is_none_or(|l| t - l.end > LANDS) }

    /// How good a thing this is to say for somebody now; nothing if it is not.
    fn score(&self, r: usize, s: &Speaker, t: f64, on: &str) -> Option<f32> {
        let (rule, row) = (&RULES[r], &RULES[r].row);
        if !rule.on.iter().any(|o| o == on) || !rule.who.iter().all(|w| s.is(w)) || !self.small && row.haste < 1. { return None; }
        let mut sum = 1. + row.haste + row.tells;
        for a in &rule.when { sum += a.holds(s)?; }
        let id = hash(&rule.id);
        let ever = self.said.ran(id);
        if row.ever { if ever.is_some() { return None; } } else if self.here[r].is_some_and(|at| t - at < AGAIN) { return None; }
        if row.odds < 100. { if self.dice(&format!("rare/{}", rule.id)).unit() * 100. >= row.odds { return None; } sum += 2.; }
        // Small talk that this player has had is let be for a while, however else it could be put: the rest of it would be the
        // same. Warnings, pain and answers are not.
        if matches!(on, "quiet" | "smelt") && ever.is_some_and(|k| self.run.saturating_sub(k) < TIRED) { return None; }
        // Nobody chats who is afraid.
        if on == "quiet" && s.mood() > Mood::Uneasy { return None; }
        if rule.when.iter().any(|a| s.belief(a.fact).is_some_and(|b| t - b.at < 3.)) { sum += 1.5; }
        Some(sum - ever.is_some() as u8 as f32)
    }
    fn best(&self, c: &Cue, t: f64) -> Option<(usize, usize)> {
        let mut all = vec![];
        for (i, s) in self.folk.iter().enumerate().filter(|s| Some(s.1.who) != c.not && !s.1.holds(Fact::MeDown)) { for r in 0..RULES.len() { if let Some(k) = self.score(r, s, t, &c.on) { all.push((k, r, i)); } } }
        let top = all.iter().map(|a| a.0).fold(f32::MIN, f32::max);
        all.retain(|a| a.0 > top - TIES);
        (!all.is_empty()).then(|| { let k = self.dice(&format!("tie/{}/{t:.0}", c.on)).pick(&all).to_owned(); (k.1, k.2) })
    }
    /// A way of putting it that this player has not had, or had longest ago; without haste, none of which a piece was heard just now.
    fn words(&mut self, r: usize, who: usize, way: Option<usize>, t: f64) -> Option<(Vec<String>, usize)> {
        let (rule, row, s) = (&RULES[r], &RULES[r].row, &self.folk[who]);
        let mut fits: Vec<(usize, Vec<String>)> = (0..row.say.len()).filter_map(|w| Some((w, pieces(row.say[w], s, &mut self.dice(&format!("parts/{}", rule.id)))?))).collect();
        if row.haste < 1. { fits.retain(|f| f.1.iter().all(|p| self.heard.get(&(s.who, p.clone())).is_none_or(|at| t - at >= AGAIN))); }
        if row.pairs && let Some(way) = way && fits.iter().any(|f| f.0 == way) { fits.retain(|f| f.0 == way); }
        let last = |w: usize| self.said.ran(rule.wording(w)).unwrap_or(0);
        let least = fits.iter().map(|f| last(f.0)).min()?;
        fits.retain(|f| last(f.0) == least);
        let (way, ps) = self.dice(&format!("way/{}", rule.id)).pick(&fits).clone();
        self.said.0.insert(rule.wording(way), self.run);
        for p in &ps { self.heard.insert((s.who, p.clone()), t); }
        Some((ps, way))
    }

    fn push(&mut self, due: f64, since: f64, on: &str, not: Option<Who>, way: Option<usize>) { self.nth += 1; self.cues.push(Cue { due, nth: self.nth, since, on: on.into(), not, way }); }
    /// Something has happened that somebody may have a word for.
    pub fn cue(&mut self, t: f64, on: &str) {
        self.upto(t);
        // Whoever has been seen, nobody asks who that may be.
        if on == "saw" { self.cues.retain(|c| c.on != "ours" && c.on != "drag"); }
        self.answer(Cue { due: t, nth: 0, since: t, on: on.into(), not: None, way: None });
    }
    /// Whatever was to be said before `t` is.
    pub fn upto(&mut self, t: f64) {
        while let Some(i) = (0..self.cues.len()).filter(|i| self.cues[*i].due < t).min_by(|a, b| { let (a, b) = (&self.cues[*a], &self.cues[*b]); a.due.total_cmp(&b.due).then(a.nth.cmp(&b.nth)) }) { let c = self.cues.remove(i); self.answer(c); }
        if self.now.as_ref().is_some_and(|l| l.end < t) && self.cues.is_empty() { let l = self.now.take(); self.done.extend(l); }
    }
    /// A blow stops the voice where it is, and somebody may ask about that.
    pub fn struck(&mut self, t: f64, who: Who) {
        self.upto(t);
        if !self.talking(t) || self.now.as_ref().is_none_or(|l| l.who != who) { return; }
        if self.cut(t) {
            for s in &mut self.folk { s.learns(Fact::LineCut, Val::Yes, t, Sense::Ear); }
            self.push(t + 0.7, t + 0.7, "cut", Some(who), None);
        }
    }
    /// Everybody falls silent: they are out of hearing, or gone.
    pub fn stop(&mut self, t: f64) { self.cues.clear(); if self.talking(t) { self.cut(t); } }
    /// Ends the line where it has got to. Says whether anything was missed.
    fn cut(&mut self, t: f64) -> bool {
        let Some(l) = &mut self.now else { return false };
        let full: Vec<char> = l.text.chars().collect();
        let left = l.spoken(t).max(1);
        l.end = t;
        if left >= full.len().saturating_sub(2) { return false; }
        // Nobody answers what was not finished.
        let who = l.who;
        self.cues.retain(|c| c.not != Some(who) || c.due <= t);
        // They had only drawn breath: nothing was said, and nothing is written.
        if left < HEARD { self.now = None; return false; }
        let part: String = full[..left].iter().collect();
        l.text = part.trim_end_matches([' ', '.', ',', '?', '!']).to_string() + "\u{2014}";
        l.cut = true;
        true
    }
    fn answer(&mut self, c: Cue) {
        let t = c.due;
        let Some((r, who)) = self.best(&c, t) else { self.hushes += 1; return };
        if self.room == 0 { self.hushes += 1; return; }
        let row = &RULES[r].row;
        if self.talking(t) && let Some(now) = &self.now {
            // Small talk gives way at once. A warning is let have its moment, and nobody cuts off their own.
            if row.haste > now.haste && (now.haste < 1. || now.who != self.folk[who].who && t - now.at >= HAS) { self.cut(t); }
            else if now.end + 0.1 - c.since < STALE { let due = now.end + 0.1; self.push(due, c.since, &c.on, c.not, c.way); return; }
            else { self.hushes += 1; return; }
        }
        let Some((ps, way)) = self.words(r, who, c.way, t) else { self.hushes += 1; return };
        (self.here[r], _) = (Some(t), self.said.0.insert(hash(&RULES[r].id), self.run));
        let (text, mood, name) = (ps.join(" "), self.folk[who].mood(), self.folk[who].who);
        let end = t + crate::pieces::seconds(ps.iter().map(String::as_str));
        let line = Line { who: name, at: t, end, text, pieces: ps, reading: RULES[r].reading(mood), rule: r, haste: row.haste, mood, cut: false };
        self.room -= 1;
        let old = self.now.replace(line);
        self.done.extend(old);
        if let Some(f) = row.sets { for s in &mut self.folk { s.learns(f, Val::Yes, t, Sense::Told); } }
        if !RULES[r].asks.is_empty() { self.push(end + PAUSE, end + PAUSE, &RULES[r].asks, Some(name), Some(way)); }
    }
}
