//! A room, furnished line by line, seen as the dungeon would really have it, and kept as a sheet that the game reads. The
//! sheet's own text is all there is to it: a page adds a line to it, or takes one away.

use gem_matter::same::Alike;
use super::{Done, Leaf, turn};
use crate::kept::BIOMES;
use crate::made::Made;
use crate::map::ThingKind;
use crate::plans::{self, THINGS};
use crate::scene::Place;
use crate::state::World;
use crate::tries::Aim;
use gem_matter::Stuff;

const TABS: [&str; 6] = ["put", "lie", "clad", "its lines", "what it is", "the sheet"];
const MANY: [&str; 7] = ["1", "2", "3", "1..2", "2..3", "2..4", "3..5"];
const WHERE: [&str; 7] = ["anywhere", "by wall", "in corner", "in open", "before it", "beside it", "under it"];
/// For what lies there, as well: it runs out of a thing, and goes on doing so.
const RUNS: [&str; 2] = ["out of it, before", "out of it, under"];
const FAR: [&str; 9] = ["1", "1.5", "2", "2.5", "3", "4", "5", "6", "8"];
const MUCH: [&str; 8] = ["4", "8", "12", "16", "22", "30", "40", "60"];
const RARE: [&str; 7] = ["0", "0.1", "0.2", "0.3", "0.4", "0.6", "0.8"];
const DEEDS: [&str; 4] = ["go there", "undo", "begin with", "keep it"];
const UNDO: usize = 40;

#[derive(Default)]
pub(super) struct Room { tab: usize, thing: usize, many: usize, stuff: usize, much: usize, place: usize, near: usize, far: usize, line: usize, fact: usize, deed: usize, from: usize, was: Vec<String>, said: String }

fn lies() -> Vec<Stuff> { Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some() || s.row().grows.is_some()).collect() }
fn word(s: Stuff) -> String { s.row().name.replace(' ', "_") }
/// The lines that say something, and which each is in the text.
fn lines(text: &str) -> Vec<(usize, &str)> { text.lines().enumerate().filter(|l| !l.1.trim().is_empty() && !l.1.starts_with('#')).collect() }
/// What can be named: a sleeper, a door, and whatever has a name.
fn named(text: &str) -> Vec<String> { ["sleeper", "door"].map(String::from).into_iter().chain(text.lines().filter_map(|l| l.split('#').next()?.rsplit_once(", as ").map(|n| n.1.split(',').next().unwrap_or("").trim().to_string()))).collect() }
fn said<'a>(text: &'a str, k: &str) -> Option<&'a str> { text.lines().find_map(|l| l.strip_prefix(k)).map(str::trim) }
/// The rooms that are sheets already.
fn kept() -> Vec<Made> { std::iter::once(Made::Draft).chain(Made::ALL.into_iter().filter(|m| plans::of(*m).is_some())).collect() }

impl Room {
    fn change(&mut self, w: &mut World, text: String) -> Done {
        let was = w.plan_text().to_string();
        match w.lab_plan(&text) {
            Ok(()) => { if self.was.len() == UNDO { self.was.remove(0); } self.was.push(was); self.said.clear(); Done::Nothing }
            Err(e) => { self.said = e.clone(); Done::Say(e) }
        }
    }
    /// The line these rows say, with a name of its own.
    fn step(&self, text: &str) -> Result<String, &'static str> {
        let all = named(text);
        let near = self.near.checked_sub(1).and_then(|i| all.get(i));
        let it = || near.filter(|n| *n != "sleeper" && *n != "door").ok_or("Say what `it` is: near which of the others");
        if self.tab == 2 { return Ok(format!("clad sleeper near {}", it()?)); }
        let (what, mut line) = if self.tab == 0 {
            let k = THINGS[self.thing];
            // An open fire that is there will do, and what has a fire in it is lit.
            let fire = match k { ThingKind::Brazier => ", lit, or one there", ThingKind::Forge | ThingKind::Cauldron => ", lit", _ => "" };
            (format!("{k:?}").to_lowercase(), format!("put {k:?} {}{fire}", MANY[self.many]))
        } else { let s = lies()[self.stuff]; (word(s), format!("lie {} {}", word(s), MUCH[self.much])) };
        match self.place {
            0 => {} 4 => line += &format!(", before {}", it()?), 5 => line += &format!(", beside {}", it()?), 6 => line += &format!(", under {}", it()?),
            7 => line += &format!(", from {0}, before {0}", it()?), 8 => line += &format!(", from {0}, under {0}", it()?),
            i => line += &format!(", {}", WHERE[i]),
        }
        if self.place < 4 && let Some(n) = near { line += &format!(", near {n} {}", FAR[self.far]); }
        if self.many > 0 && self.tab == 0 { line += ", apart 2"; }
        let name = (1..).map(|k| if k == 1 { what.clone() } else { format!("{what}{k}") }).find(|n| !all.contains(n)).unwrap_or_default();
        Ok(line + ", as " + &name)
    }
}
impl Leaf for Room {
    fn rows(&self, w: &World) -> Vec<(&'static str, String)> {
        let text = w.plan_text();
        let near = || ("near", self.near.checked_sub(1).and_then(|i| named(text).get(i).cloned()).unwrap_or("nothing".into()));
        let place = || ("where", WHERE.iter().chain(&RUNS).nth(self.place).unwrap_or(&"").to_string());
        let mut v = vec![("do", TABS[self.tab].to_string())];
        match self.tab {
            0 => v.extend([("what", format!("{:?}", THINGS[self.thing])), ("many", MANY[self.many].into()), place(), near(), ("tiles", FAR[self.far].into())]),
            1 => v.extend([("what", lies()[self.stuff].row().name.into()), ("much", MUCH[self.much].into()), place(), near(), ("tiles", FAR[self.far].into())]),
            2 => v.push(near()),
            3 => { let n = lines(text).len(); v.push(("line", format!("{} of {n}", self.line.smaller(n - 1) + 1))); }
            4 => v.extend([("which", ["at home in", "rare"][self.fact].into()), ("is", said(text, ["suits", "rare"][self.fact]).unwrap_or(["nowhere", "0"][self.fact]).into())]),
            _ => { v.push(("deed", DEEDS[self.deed].into())); if self.deed == 2 { v.push(("this", kept()[self.from.smaller(kept().len() - 1)].name().into())); } }
        }
        v
    }
    fn text(&self, w: &World) -> Vec<String> {
        if !self.said.is_empty() { return vec![self.said.clone()]; }
        let l = lines(w.plan_text());
        if self.tab == 3 { return vec![l[self.line.smaller(l.len() - 1)].1.into()]; }
        l[l.len().saturating_sub(3)..].iter().map(|l| l.1.to_string()).collect()
    }
    fn does(&self) -> &'static str { match self.tab { 0..=2 => "write it", 3 => "take it out", 4 => "", _ => "do it" } }
    fn turn(&mut self, w: &mut World, row: usize, by: i32) {
        self.said.clear();
        let text = w.plan_text().to_string();
        let near = named(&text).len() + 1;
        match (self.tab, row) {
            (_, 0) => { turn(&mut self.tab, by, TABS.len()); self.place = 0; }
            (0, 1) => turn(&mut self.thing, by, THINGS.len()), (0, 2) => turn(&mut self.many, by, MANY.len()), (0, 3) => turn(&mut self.place, by, WHERE.len()),
            (1, 1) => turn(&mut self.stuff, by, lies().len()), (1, 2) => turn(&mut self.much, by, MUCH.len()), (1, 3) => turn(&mut self.place, by, WHERE.len() + RUNS.len()),
            (0 | 1, 4) | (2, _) => turn(&mut self.near, by, near),
            (0 | 1, _) => turn(&mut self.far, by, FAR.len()),
            (3, _) => turn(&mut self.line, by, lines(&text).len()),
            (4, 1) => turn(&mut self.fact, by, 2),
            (4, _) => {
                let key = ["suits", "rare"][self.fact];
                let all: Vec<String> = if self.fact == 1 { RARE.map(String::from).to_vec() } else { BIOMES.iter().enumerate().flat_map(|(i, a)| std::iter::once(format!("{a:?}")).chain(BIOMES[i + 1..].iter().map(move |b| format!("{a:?},{b:?}")))).collect() };
                let mut i = said(&text, key).and_then(|s| all.iter().position(|a| a == s)).unwrap_or(0);
                turn(&mut i, by, all.len());
                let line = format!("{key} {}", all[i]);
                let mut l: Vec<&str> = text.lines().collect();
                match l.iter().position(|l| l.starts_with(key)) { Some(k) => l[k] = &line, None => l.push(&line) }
                let new = l.join("\n") + "\n";
                self.change(w, new);
            }
            (_, 1) => turn(&mut self.deed, by, DEEDS.len()),
            _ => turn(&mut self.from, by, kept().len()),
        }
    }
    fn act(&mut self, w: &mut World, _aim: &Aim) -> Done {
        w.shown();
        let text = w.plan_text().to_string();
        match self.tab {
            0..=2 => match self.step(&text) { Ok(l) => self.change(w, format!("{}\n{l}\n", text.trim_end())), Err(e) => Done::Say(e.into()) },
            3 => { let l = lines(&text); let (gone, _) = l[self.line.smaller(l.len() - 1)]; self.change(w, text.lines().enumerate().filter(|l| l.0 != gone).map(|l| format!("{}\n", l.1)).collect()) }
            4 => Done::Nothing,
            _ => match DEEDS[self.deed] {
                "go there" => match w.lab_fits(w.floor.seed) { Ok(()) => Done::Go(Place::Made(Made::Draft)), Err(e) => { self.said = e.clone(); Done::Say(e) } },
                "undo" => { let Some(t) = self.was.pop() else { return Done::Say("There is nothing to take back".into()) }; self.said.clear(); match w.lab_plan(&t) { Ok(()) => Done::Nothing, Err(e) => Done::Say(e) } }
                "begin with" => { let m = kept()[self.from.smaller(kept().len() - 1)]; let t = if m == Made::Draft { plans::DRAFT.into() } else { plans::of(m).expect("it is a sheet").text.clone() }; self.change(w, t) }
                _ => Done::Write("crates/core/rooms/draft.txt".into(), text),
            },
        }
    }
}
