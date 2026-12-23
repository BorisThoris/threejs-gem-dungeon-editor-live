//! A creature, made by hand: painted where you look, given what it can do and what it carries, tried out at once, and kept as
//! a sheet that the game reads. The sheet's own text is all there is to it, and the World has that; a row that is turned
//! writes a line of it.

use super::{Done, Leaf, turn};
use crate::inspect::What;
use crate::kept::{BIOMES, KEPT, VOICES};
use crate::map::MobKind;
use crate::state::{Mode, World};
use crate::tries::{Aim, Put};
use gem_matter::{Can, Figure, Stuff, V, Zone, sheet};

const TABS: [&str; 6] = ["paint it", "what it can do", "what it is", "its numbers", "carry", "the sheet"];
const TOOLS: [&str; 5] = ["paint", "wear", "bare", "belong", "cut"];
/// How far a dab goes, in tiles, and whether to both sides; and a whole part.
const DABS: [Option<(f32, bool)>; 7] = [Some((0.06, false)), Some((0.06, true)), Some((0.12, false)), Some((0.12, true)), Some((0.25, false)), Some((0.25, true)), None];
const LIMBS: [&str; 8] = ["Head", "LegL,LegR", "ArmR", "ArmL", "ArmL,ArmR", "Held", "Torso", "Loose"];
const FACTS: [&str; 8] = ["bleeds", "mends", "hard", "drinks", "fuel", "shorts", "straps", "chills"];
const NUMBERS: [&str; 15] = ["hp", "speed", "slow", "reach", "flinch", "stride", "size", "voice", "sleeps", "splits", "homes", "most", "worth", "wide", "tall"];
/// What fits a hand, a back or a belt.
const LOADS: [Figure; 14] = { use Figure::*; [WSword, WSpear, WAxe, Torch, Crate, Barrel, Cask, Sac, Urn, Bomb, Gem, Chest, Sporecap, Key] };
const TURNS: [&str; 7] = ["0,0,0", "0,90,0", "0,45,0", "0,180,0", "90,0,0", "180,0,0", "0,0,90"];
const SIZES: [&str; 5] = ["1", "0.75", "0.5", "0.35", "1.25"];
const AS: [Zone; 4] = [Zone::Held, Zone::Loose, Zone::Torso, Zone::Head];
/// Drawn figures that a sheet can begin with.
const SHAPES: [Figure; 9] = { use Figure::*; [Bonehand, Ironhand, Warden, Cutpurse, Husk, Golem, Clockwork, Slime, Gob] };
const DEEDS: [&str; 5] = ["set it down", "set it down asleep", "undo", "begin with", "keep it"];
/// How many changes can be taken back.
const UNDO: usize = 40;

#[derive(Default)]
pub(super) struct Body { tab: usize, tool: usize, stuff: usize, zone: usize, dab: usize, can: usize, fact: usize, number: usize, load: usize, held: usize, turned: usize, size: usize, deed: usize, from: usize,
    was: Vec<String>, /// Why the last change was refused.
    said: String }

/// A line begins so: `hp`, or `can see` and `cannot see`.
fn about(line: &str, word: &str, of: Option<&str>) -> bool {
    let mut w = line.split_whitespace();
    let first = w.next();
    match of { None => first == Some(word), Some(o) => (first == Some(word) || first == Some("cannot")) && w.next() == Some(o) }
}
/// The text with that line in place of the one it has, or after the rest.
fn put(text: &str, word: &str, of: Option<&str>, line: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    match lines.iter().position(|l| about(l, word, of)) { Some(i) => lines[i] = line, None => lines.push(line) }
    lines.join("\n") + "\n"
}
fn said<'a>(text: &'a str, word: &str) -> Option<&'a str> { text.lines().find(|l| about(l, word, None)).and_then(|l| l.trim().split_once(char::is_whitespace)).map(|l| l.1.split('#').next().unwrap_or("").trim()) }
fn word(s: Stuff) -> String { s.row().name.replace(' ', "_") }

/// Everything one of the facts can be, in order, and what it is when nobody has said.
fn may(k: &str, w: &World) -> (Vec<String>, String) {
    let steps = |n: i32, by: f32, from: f32| (0..=n).map(|i| format!("{}", ((from + i as f32 * by) * 100.).round() / 100.)).collect::<Vec<_>>();
    let words = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    w.shown();
    let a = gem_matter::anatomy(Figure::Draft);
    let stuffs = |is: &dyn Fn(Stuff) -> bool| std::iter::once("nothing".to_string()).chain(Stuff::ALL.into_iter().filter(|s| is(*s)).map(word)).collect::<Vec<_>>();
    let one = |s: Option<Stuff>| s.map_or("nothing".into(), word);
    let yes = |b: bool| if b { "yes" } else { "no" }.to_string();
    match k {
        "bleeds" => (stuffs(&|s| s.row().flow.is_some()), one(a.bleeds)), "mends" => (stuffs(&|s| matches!(s, Stuff::Stone)), one(a.mends)),
        "hard" => (words(&["no", "yes"]), yes(a.hard)), "drinks" => (words(&["no", "yes"]), yes(a.drinks)),
        "fuel" => (steps(20, 40., 0.), format!("{}", a.runs_on)), "shorts" => (steps(12, 0.5, 0.), format!("{}", a.shorts)), "straps" => (steps(9, 0.05, 0.), format!("{}", a.straps)), "chills" => (steps(10, 0.2, 0.), format!("{}", gem_matter::chills(Figure::Draft))),
        "hp" => (steps(29, 1., 1.), "5".into()), "speed" => (steps(35, 0.2, 0.4), "3".into()), "slow" => (steps(15, 0.1, 0.5), "1".into()), "reach" => (steps(15, 0.1, 0.5), "1".into()), "flinch" => (steps(15, 0.2, 0.), "1".into()), "stride" => (steps(14, 0.1, 0.1), "0.6".into()),
        "size" => (steps(12, 0.05, 0.7), "1".into()), "worth" => (steps(20, 2., 0.), "8".into()), "wide" => (steps(13, 0.1, 0.2), "0.45".into()), "tall" => (steps(15, 0.2, 0.), "1.7".into()),
        "voice" => (VOICES.iter().map(|v| v.0.to_string()).collect(), "Grind".into()), "sleeps" => (words(&["no", "yes"]), "no".into()),
        "splits" => (words(&["nothing", "Gob"]), "nothing".into()), "most" => (words(&["0,0,0", "0,0,1", "0,1,1", "0,1,2", "1,1,1", "1,1,2", "1,2,2"]), "0,0,0".into()),
        // Each by itself, and each with every other.
        _ => (BIOMES.iter().enumerate().flat_map(|(i, a)| std::iter::once(format!("{a:?}")).chain(BIOMES[i + 1..].iter().map(move |b| format!("{a:?},{b:?}")))).collect(), String::new()),
    }
}

impl Body {
    fn change(&mut self, w: &mut World, text: String) -> bool {
        let was = w.draft_text().to_string();
        match w.lab_do(|w| w.lab_draft(&text)) {
            Ok(()) => { if self.was.len() == UNDO { self.was.remove(0); } self.was.push(was); self.said.clear(); true }
            Err(e) => { self.said = e; false }
        }
    }
    fn done(&mut self, w: &mut World, text: String) -> Done { if self.change(w, text) { Done::Nothing } else { Done::Say(self.said.clone()) } }
    fn key(&self) -> &'static str { if self.tab == 2 { FACTS[self.fact] } else { NUMBERS[self.number] } }
    fn now(&self, w: &World) -> String { let k = self.key(); said(w.draft_text(), k).map_or_else(|| may(k, w).1, str::to_string) }
    fn limbs(&self, w: &World) -> String {
        w.shown();
        gem_matter::anatomy(Figure::Draft).organs.iter().find(|o| o.can == Can::ALL[self.can]).map_or("not at all".into(), |o| o.of.iter().map(|z| format!("{z:?}")).collect::<Vec<_>>().join(","))
    }
    /// The next of these that the sheet can take.
    fn step(&mut self, w: &mut World, all: &[String], now: &str, by: i32, line: impl Fn(&str) -> String, word: &str, of: Option<&str>) {
        let n = all.len() as i32;
        let mut i = all.iter().position(|a| a == now).map_or(if by > 0 { -1 } else { 0 }, |i| i as i32);
        for _ in 0..n { i = (i + by).rem_euclid(n); let text = put(w.draft_text(), word, of, &line(&all[i as usize])); if self.change(w, text) { return; } }
    }
    fn from(&self) -> (String, String) {
        let kept = KEPT.len();
        if self.from < kept { let f = KEPT[self.from].1; (format!("{f:?}").to_lowercase(), if f == Figure::Draft { sheet::DRAFT.into() } else { sheet::of(f).expect("it is kept").text.clone() }) }
        else { let f = SHAPES[self.from - kept]; (format!("a {f:?}"), format!("like {f:?}\nwho a thing half made\n")) }
    }
    /// Which part of a draft is looked at, and where that is on it when it stands still.
    fn spot(&self, w: &World, aim: &Aim) -> Result<(Zone, V), &'static str> {
        w.shown();
        let l = w.look(aim.eye, aim.dir, 12.).ok_or("Look at the creature")?;
        let What::Mob(id) = l.what else { return Err("Look at the creature") };
        let m = w.mobs.iter().find(|m| m.id == id).filter(|m| m.kind == MobKind::Draft).ok_or("That is no draft: set one down")?;
        let (mut pose, mut spare) = (vec![], Default::default());
        m.stand(1., &mut pose, &mut spare);
        let p = gem_matter::plan(Figure::Draft);
        let i = (0..p.slots.len()).filter(|i| m.body.skin.get(*i).is_none_or(|s| s.held)).min_by(|a, b| { let far = |i: usize| (pose[p.slots[i].part as usize].put(p.slots[i].at) - l.at).len(); far(*a).total_cmp(&far(*b)) }).ok_or("There is nothing left of it")?;
        Ok((p.slots[i].zone, sheet::of(Figure::Draft).expect("it is a sheet").spots()[i]))
    }
}
/// In words: a weapon to be carried is called `WAxe` in the sheet, and an axe here.
fn in_words(f: Figure) -> String { let n = format!("{f:?}"); match n.strip_prefix('W') { Some(w) if w.starts_with(char::is_uppercase) => w.to_lowercase(), _ => n.to_lowercase() } }
impl Leaf for Body {
    fn rows(&self, w: &World) -> Vec<(&'static str, String)> {
        let mut v = vec![("do", TABS[self.tab].to_string())];
        match self.tab {
            0 => {
                v.push(("with", TOOLS[self.tool].into()));
                match self.tool { 0 | 1 => v.push(("stuff", Stuff::ALL[self.stuff].row().name.into())), 3 => v.push(("to", super::ZONES[self.zone].into())), _ => {} }
                v.push(("where", DABS[self.dab].map_or("the whole part".into(), |d| format!("{} tile{}", d.0, if d.1 { ", both" } else { "" }))));
            }
            1 => v.extend([("it can", Can::ALL[self.can].name().into()), ("with", self.limbs(w))]),
            2 | 3 => v.extend([("which", self.key().into()), ("is", { let n = self.now(w); if n.is_empty() { "nowhere".into() } else { n.replace('_', " ") } })]),
            4 => v.extend([("what", in_words(LOADS[self.load])), ("as", super::ZONES[AS[self.held] as usize].into()), ("turned", TURNS[self.turned].into()), ("size", SIZES[self.size].into())]),
            _ => { v.push(("deed", DEEDS[self.deed].into())); if self.deed == 3 { v.push(("this", self.from().0)); } }
        }
        v
    }
    /// What was wrong with the last, or the end of the sheet.
    fn text(&self, w: &World) -> Vec<String> {
        if !self.said.is_empty() { return vec![self.said.clone()]; }
        let l: Vec<&str> = w.draft_text().lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        l[l.len().saturating_sub(3)..].iter().map(|l| l.to_string()).collect()
    }
    fn does(&self) -> &'static str { match self.tab { 0 => TOOLS[self.tool], 4 => "fix it there", 5 => "do it", _ => "" } }
    fn turn(&mut self, w: &mut World, row: usize, by: i32) {
        self.said.clear();
        let deed = self.tab;
        match (deed, row) {
            (_, 0) => turn(&mut self.tab, by, TABS.len()),
            (0, 1) => turn(&mut self.tool, by, TOOLS.len()),
            (0, 2) if self.tool < 2 => turn(&mut self.stuff, by, Stuff::ALL.len()),
            (0, 2) if self.tool == 3 => turn(&mut self.zone, by, Zone::COUNT),
            (0, _) => turn(&mut self.dab, by, DABS.len()),
            (1, 1) => turn(&mut self.can, by, Can::ALL.len()),
            (1, _) => {
                let (c, now) = (Can::ALL[self.can].name(), self.limbs(w));
                let all: Vec<String> = std::iter::once("not at all").chain(LIMBS).map(str::to_string).collect();
                self.step(w, &all, &now, by, |l| if l == "not at all" { format!("cannot {c}") } else { format!("can {c} {l}") }, "can", Some(c));
            }
            (2, 1) => turn(&mut self.fact, by, FACTS.len()),
            (3, 1) => turn(&mut self.number, by, NUMBERS.len()),
            (2 | 3, _) => { let (k, now) = (self.key(), self.now(w)); let all = may(k, w).0; self.step(w, &all, &now, by, |v| format!("{k} {v}"), k, None); }
            (4, 1) => turn(&mut self.load, by, LOADS.len()),
            (4, 2) => turn(&mut self.held, by, AS.len()),
            (4, 3) => turn(&mut self.turned, by, TURNS.len()),
            (4, _) => turn(&mut self.size, by, SIZES.len()),
            (_, 1) => turn(&mut self.deed, by, DEEDS.len()),
            _ => turn(&mut self.from, by, KEPT.len() + SHAPES.len()),
        }
    }
    fn act(&mut self, w: &mut World, aim: &Aim) -> Done {
        let more = |w: &World, line: String| format!("{}\n{line}\n", w.draft_text().trim_end());
        match self.tab {
            0 => {
                let (zone, at) = match self.spot(w, aim) { Ok(s) => s, Err(e) => return Done::Say(e.into()) };
                let on = DABS[self.dab].map_or(format!("on {zone:?}"), |(r, both)| format!("at {:.2},{:.2},{:.2} r {r}{}", at.0, at.1, at.2, if both { " both" } else { "" }));
                let of = match self.tool { 0 | 1 => format!(" {}", word(Stuff::ALL[self.stuff])), 3 => format!(" {:?}", Zone::ALL[self.zone]), _ => String::new() };
                let text = more(w, format!("{}{of} {on}", TOOLS[self.tool]));
                self.done(w, text)
            }
            4 => {
                let (_, at) = match self.spot(w, aim) { Ok(s) => s, Err(e) => return Done::Say(e.into()) };
                let text = more(w, format!("bear {:?} as {:?} at {:.2},{:.2},{:.2} turn {} size {}", LOADS[self.load], AS[self.held], at.0, at.1, at.2, TURNS[self.turned], SIZES[self.size]));
                self.done(w, text)
            }
            5 => match DEEDS[self.deed] {
                "undo" => { let Some(t) = self.was.pop() else { return Done::Say("There is nothing to take back".into()) }; self.said.clear(); match w.lab_do(|w| w.lab_draft(&t)) { Ok(()) => Done::Nothing, Err(e) => Done::Say(e) } }
                "begin with" => { let t = self.from().1; self.done(w, t) }
                "keep it" => Done::Write("crates/matter/sheets/draft.txt".into(), w.draft_text().into()),
                how => match w.lab_do(|w| w.lab_put(Put::Mob(MobKind::Draft, false), true, aim)) {
                    Ok(()) => { if let Some(m) = w.mobs.last_mut() { if how == "set it down" { m.set(Mode::Chase); m.timer = 9.; } else { m.set(Mode::Sleep); } } Done::Nothing }
                    Err(e) => Done::Say(e.into()),
                },
            },
            _ => Done::Nothing,
        }
    }
}
