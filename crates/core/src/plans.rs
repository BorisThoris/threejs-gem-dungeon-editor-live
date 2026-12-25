//! Rooms made without programming: one text file each in `crates/core/rooms`, a step to a line, in the order in which things
//! are put down. A step says what, how many, and what has to be true of its place; `delve::dress::stock::plan` finds one.
//! Rust only knows the name: see `KEPT`.

use gem_matter::same::Alike;
use crate::made::Made;
use crate::map::{Biome, ThingKind};
use crate::state::World;
use gem_matter::Stuff;
use std::cell::Cell;
use std::sync::OnceLock;

/// Which of them are sheets, and what is in each. New ones go at the end, on a line of their own.
const KEPT: &[(Made, &str, &str)] = &[
    (Made::Draft, "draft", DRAFT),
    (Made::Washhouse, "washhouse", include_str!("../rooms/washhouse.txt")),
    (Made::Limepit, "limepit", include_str!("../rooms/limepit.txt")),
];
/// What the draft is before anybody has changed it.
pub const DRAFT: &str = include_str!("../rooms/draft.txt");
/// The most lies a room has, and the most of one, in full cells: it is walked over by everybody in it.
const LIES: usize = 3;
const MUCH: f32 = 60.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Of { Sleeper, Door, /// The step that is called so.
    Step(usize) }
/// What is asked of a place. `Near` is only better or worse; the rest have to be so.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want { Wall, Corner, Open, Near(Of, f32), Within(f32, f32, Of), /// The tile it faces, or next to it on either side, or the same.
    Before(usize), Beside(usize), Under(usize), /// From the others of the same step.
    Apart(f32) }
#[derive(Clone, PartialEq, Debug)]
pub enum Step { Put { kind: ThingKind, least: usize, most: usize, lit: Option<bool>, /// One that stands there already will do.
        there: bool, n: Option<i32>, wants: Vec<Want>, maybe: bool },
    Lie { stuff: Stuff, much: f32, /// It runs out of that, for as long as that stands.
        from: Option<usize>, wants: Vec<Want>, maybe: bool }, /// The nearest sleeper wears armour.
    Clad(usize) }
pub struct Plan { /// As it was written.
    pub text: String, pub line: &'static str, pub suits: Vec<Biome>, pub rare: f32, /// Which line, what it is called, and what it says.
    pub steps: Vec<(usize, String, Step)> }

/// Everything that can be put down in a room without there being more to say about it.
pub const THINGS: [ThingKind; 19] = { use ThingKind::*; [Brazier, Barrel, Crate, Urn, Statue, Table, Shelf, Bones, Rubble, Mushroom, Forge, Anvil, Tub, Cask, Cauldron, Sac, Sporecap, Charges, Bomb] };
pub const HOW: &str = "line, suits, rare, put, lie or clad";

thread_local! {
    static NOW: Cell<Option<&'static Plan>> = const { Cell::new(None) };
    /// While a floor is being drawn for the draft and nothing else; and how far any room got with it.
    static TRYING: Cell<bool> = const { Cell::new(false) };
    static FAR: Cell<usize> = const { Cell::new(0) };
}
/// A room got as far as this step.
pub(crate) fn got(k: usize) { FAR.set(FAR.get().larger(k)); }
/// The draft of whichever world is run or drawn: it says so itself, each time.
pub fn show(p: Option<&'static Plan>) { NOW.set(p); }
/// The sheet of a room that has one.
pub fn of(m: Made) -> Option<&'static Plan> {
    static ALL: OnceLock<Vec<Plan>> = OnceLock::new();
    let i = KEPT.iter().position(|k| k.0 == m)?;
    if m == Made::Draft && let Some(p) = NOW.get() { return Some(p); }
    ALL.get_or_init(|| KEPT.iter().map(|k| read(k.2).unwrap_or_else(|e| panic!("rooms/{}.txt, {e}", k.1))).collect()).get(i)
}
pub fn name(m: Made) -> Option<&'static str> { KEPT.iter().find(|k| k.0 == m).map(|k| k.1) }
/// Draws floors with this one room in them until there is one. If there is none, which line it was that never fitted.
pub(crate) fn drawn(seed: u32, p: &'static Plan) -> Result<crate::map::Floor, String> {
    struct Over;
    impl Drop for Over { fn drop(&mut self) { TRYING.set(false); } }
    show(Some(p));
    TRYING.set(true);
    FAR.set(0);
    let _over = Over;
    for k in 0..45 { let f = crate::map::Floor::generate(seed.wrapping_add(k / 3), k % 3 + 1, Default::default()); if f.made.iter().any(|m| m.what == Made::Draft) { return Ok(f); } }
    Err(match p.steps.get(FAR.get()) { Some(s) => format!("line {}: on 45 floors there was no place for it", s.0), None => "with that in it, nobody could get at what else is in the room".into() })
}
/// Which kinds a room may become, just now.
pub(crate) fn may() -> impl Iterator<Item = Made> { let draft = TRYING.get(); draft.then_some(Made::Draft).into_iter().chain(Made::ALL.into_iter().filter(move |_| !draft)) }

/// A floor with the draft in it, for the lab: as it was at first, if no floor will have it as it is.
pub(crate) fn lab_floor(seed: u32) -> crate::map::Floor {
    let p = of(Made::Draft).expect("it is a sheet");
    drawn(seed, p).unwrap_or_else(|_| { let f = drawn(seed, Box::leak(Box::new(read(DRAFT).expect("it is tested")))).expect("it is tested"); show(Some(p)); f })
}

fn number(w: Option<&&str>, low: f32, high: f32) -> Result<f32, String> { w.and_then(|w| w.parse::<f32>().ok()).filter(|n| (low..=high).contains(n)).ok_or(format!("a number from {low} to {high}")) }
/// What a text says, or which line of it cannot be and what was wanted there.
pub fn read(text: &str) -> Result<Plan, String> {
    let mut p = Plan { text: text.into(), line: "", suits: vec![], rare: 0., steps: vec![] };
    for (i, l) in text.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() { continue; }
        one(&mut p, i + 1, l).map_err(|e| format!("line {}: {e}", i + 1))?;
    }
    if p.line.is_empty() { return Err("it has no `line`: what is said once on the way in".into()); }
    if p.steps.is_empty() { return Err("there is nothing in it".into()); }
    if p.steps.iter().filter(|s| matches!(s.2, Step::Lie { .. })).count() > LIES { return Err(format!("no more than {LIES} lies in one room")); }
    Ok(p)
}
fn one(p: &mut Plan, line: usize, l: &str) -> Result<(), String> {
    let (word, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
    let step = |p: &Plan, w: Option<&&str>| w.and_then(|w| p.steps.iter().position(|s| s.1 == **w)).ok_or(format!("the name of a line above it, not {:?}", w.unwrap_or(&"")));
    let of = |p: &Plan, w: Option<&&str>| Ok::<Of, String>(match w { Some(&"sleeper") => Of::Sleeper, Some(&"door") => Of::Door, w => Of::Step(step(p, w)?) });
    match word {
        "line" => { if !rest.ends_with('.') { return Err("a sentence, with its full stop".into()); } p.line = rest.to_string().leak(); }
        "suits" => p.suits = rest.split(',').map(|b| crate::kept::BIOMES.into_iter().find(|x| format!("{x:?}") == b.trim()).ok_or(format!("biomes, of {:?}", crate::kept::BIOMES))).collect::<Result<_, _>>()?,
        "rare" => p.rare = number(Some(&rest), 0., 1.)?,
        "clad" => match rest.split_whitespace().collect::<Vec<_>>()[..] { ["sleeper", "near", w] => { let to = step(p, Some(&w))?; p.steps.push((line, String::new(), Step::Clad(to))); } _ => return Err("`clad sleeper near` and the name of a line above it".into()) },
        "put" | "lie" => {
            let mut parts = rest.split(',').map(str::trim);
            let what: Vec<&str> = parts.next().unwrap_or("").split_whitespace().collect();
            let (mut wants, mut maybe, mut lit, mut there, mut n, mut from, mut name) = (vec![], false, None, false, None, None, String::new());
            for c in parts {
                let w: Vec<&str> = c.split_whitespace().collect();
                match w[..] {
                    ["by", "wall"] => wants.push(Want::Wall), ["in", "corner"] => wants.push(Want::Corner), ["in", "open"] => wants.push(Want::Open),
                    ["near", x, d] => wants.push(Want::Near(of(p, Some(&x))?, number(Some(&d), 0., 12.)?)),
                    ["within", d, x] => { let (a, b) = d.split_once("..").ok_or("as `within 2..4.5 oil`")?; wants.push(Want::Within(number(Some(&a), 0., 20.)?, number(Some(&b), 0.5, 20.)?, of(p, Some(&x))?)); }
                    ["before", x] => wants.push(Want::Before(step(p, Some(&x))?)), ["beside", x] => wants.push(Want::Beside(step(p, Some(&x))?)), ["under", x] => wants.push(Want::Under(step(p, Some(&x))?)),
                    ["apart", d] => wants.push(Want::Apart(number(Some(&d), 1., 8.)?)),
                    ["from", x] if word == "lie" => from = Some(step(p, Some(&x))?),
                    ["lit"] if word == "put" => lit = Some(true), ["out"] if word == "put" => lit = Some(false),
                    ["or", "one", "there"] if word == "put" => there = true,
                    ["holds", k] if word == "put" => n = Some(number(Some(&k), 0., 9.)? as i32),
                    ["maybe"] => maybe = true,
                    ["as", x] => { if p.steps.iter().any(|s| s.1 == x) || ["sleeper", "door"].contains(&x) { return Err(format!("{x} is something else already")); } name = x.into(); }
                    _ => return Err(format!("{c:?} is none of: by wall, in corner, in open, near X d, within a..b X, before X, beside X, under X, apart d, {}maybe, as NAME", if word == "lie" { "from X, " } else { "lit, out, or one there, holds n, " })),
                }
            }
            let s = if word == "put" {
                let kind = what.first().and_then(|w| THINGS.into_iter().find(|k| format!("{k:?}") == *w)).ok_or(format!("one of {THINGS:?}"))?;
                let (least, most) = match what.get(1) { None => (1, 1), Some(c) => { let (a, b) = c.split_once("..").unwrap_or((c, c)); (number(Some(&a), 1., 8.)? as usize, number(Some(&b), 1., 8.)? as usize) } };
                if least > most || what.len() > 2 { return Err("how many, as `3` or `2..4`".into()); }
                Step::Put { kind, least, most, lit, there, n, wants, maybe }
            } else {
                let stuff = what.first().and_then(|w| gem_matter::sheet::stuff(w)).ok_or("a stuff of the bank")?;
                if stuff.row().flow.is_none() && stuff.row().grows.is_none() { return Err(format!("{} neither runs nor grows", stuff.row().name)); }
                Step::Lie { stuff, much: number(what.get(1), 1., MUCH)?, from, wants, maybe }
            };
            p.steps.push((line, name, s));
        }
        w => return Err(format!("{w:?} is none of {HOW}")),
    }
    Ok(())
}

impl World {
    pub fn plan_text(&self) -> &str { self.sim.room.map_or(DRAFT, |p| &p.text) }
    /// The draft of a room is this from now on. It is seen when somebody goes there.
    pub fn lab_plan(&mut self, text: &str) -> Result<(), String> { self.sim.room = Some(Box::leak(Box::new(read(text)?))); self.shown(); Ok(()) }
    /// Whether any floor would have it, and if not, which line is in the way.
    pub fn lab_fits(&self, seed: u32) -> Result<(), String> { drawn(seed, of(Made::Draft).expect("it is a sheet")).map(|_| ()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_room_in_the_folder_is_read_and_named_once() {
        let mut files: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/rooms")).unwrap().map(|f| f.unwrap().path().file_stem().unwrap().to_str().unwrap().to_string()).collect();
        files.sort();
        let mut names: Vec<String> = KEPT.iter().map(|k| k.1.to_string()).collect();
        names.sort();
        assert_eq!(files, names, "a file without a name in `KEPT`, or the other way round");
        for (m, n, _) in KEPT { assert!(of(*m).is_some() && m.name() == *n && (*m == Made::Draft) != Made::ALL.contains(m)); }
    }
    #[test]
    fn what_is_wrong_is_told_by_its_line() {
        for (text, says) in [("put Tub", "no `line`"), ("line So.", "nothing in it"), ("line So", "line 1: a sentence"), ("line So.\nput Tubb", "line 2: one of"), ("line So.\nput Tub, near bath 2", "line 2: the name of a line above it, not \"bath\""), ("line So.\n\nput Tub 4..2", "line 3: how many"),
            ("line So.\nlie iron 5", "neither runs nor grows"), ("line So.\nlie water 500", "line 2: a number from 1 to 60"), ("line So.\nput Tub, at once", "\"at once\" is none of"), ("line So.\npour water", "\"pour\" is none of"), ("line So.\nput Tub, as a\nput Tub, as a", "line 3: a is something else already"),
            ("line So.\nlie water 5\nlie water 5\nlie water 5\nlie water 5", "no more than 3")] {
            match read(text) { Ok(_) => panic!("{text:?} passed"), Err(e) => assert!(e.contains(says), "{text:?}: {e}") }
        }
    }
}
