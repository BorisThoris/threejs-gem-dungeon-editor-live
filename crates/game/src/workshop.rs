//! Creatures and rooms that strangers have made, off Steam's Workshop. Each is one text file, a sheet of numbers and names out of the
//! game's own lists: it says what the game shall do with what it has, and there is nothing in it that could be carried out.
//!
//! What a stranger's folder may do here: hold `creature.txt` or `room.txt`. No other file in it is opened, no link is followed, nothing is
//! written. The text is short, and before the game takes it in, a program of its own (`aside`) builds it and lives with it for a while. It
//! is only ever seen in the lab, which counts for no record, no deed, no save, no board, and in which nobody else is.

use crate::aside::{Aside, Done};
use gem_core::map::MobKind;
use gem_core::{Input, World};
use gem_matter::Figure;
use gem_ui::{Guest, Taken};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const ASKED: &str = "--try-out";
/// The longest text, how many lines it may have, and how long one may be.
pub const LETTERS: usize = 16 << 10;
const LINES: usize = 200;
const WIDE: usize = 240;
/// The most grains a creature may have, and how many at most it may carry of what others are.
const GRAINS: usize = 30_000;
const BEARS: usize = 6;
/// Seconds it may take to build one here, how long it is lived with, and how long all of that may take.
const BUILD: f32 = 4.;
const LIVES: u32 = 30 * 60;
const PATIENCE: f32 = 90.;
/// As many are looked at as fit the page.
const MOST: usize = 12;
const SEED: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Creature, Room }
impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Creature, Kind::Room];
    pub fn name(self) -> &'static str { match self { Kind::Creature => "creature", Kind::Room => "room" } }
}

/// What is in the folder, or why it is not taken.
pub fn open(folder: &Path) -> Result<(Kind, String), String> {
    let there: Vec<(Kind, PathBuf)> = Kind::ALL.into_iter().map(|k| (k, folder.join(format!("{}.txt", k.name())))).filter(|f| f.1.symlink_metadata().is_ok()).collect();
    let [(kind, at)] = &there[..] else { return Err(if there.is_empty() { "There is no creature.txt and no room.txt in it." } else { "It is a creature and a room at once." }.into()) };
    let what = at.symlink_metadata().map_err(|e| e.to_string())?;
    // What a link leads to is somebody else's, and a pipe never ends.
    if !what.is_file() { return Err("That is no file.".into()); }
    let mut bytes = vec![];
    std::fs::File::open(at).and_then(|f| f.take(LETTERS as u64 + 1).read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "It is not text.".to_string())?.replace('\r', "");
    fits(&text)?;
    Ok((*kind, text))
}
/// Whether it is short enough to be looked at.
fn fits(text: &str) -> Result<(), String> {
    if text.len() > LETTERS || text.lines().count() > LINES { return Err("It is too long.".into()); }
    if let Some(i) = text.lines().position(|l| l.chars().count() > WIDE) { return Err(format!("Line {} is too long.", i + 1)); }
    if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') { return Err("It is not text.".into()); }
    if text.lines().filter(|l| l.trim_start().starts_with("bear")).count() > BEARS { return Err(format!("It carries more than {BEARS} things.")); }
    Ok(())
}
/// The lab with it inside.
pub fn world(kind: Kind, text: &str) -> Result<World, String> {
    let mut w = World::lab(SEED);
    match kind {
        Kind::Creature => {
            w.lab_draft(text)?;
            let grains = gem_matter::plan(Figure::Draft).slots.len();
            if grains > GRAINS { return Err(format!("It has {grains} grains, and {GRAINS} is the most.")); }
            w.mobs.clear();
            let (x, y) = (w.player.x + w.player.face.cos() * 4., w.player.y + w.player.face.sin() * 4.);
            w.lab_beast(MobKind::Draft, x, y);
            Ok(w)
        }
        Kind::Room => {
            w.lab_plan(text)?;
            w.lab_fits(SEED)?;
            let mut r = World::lab_room(SEED, gem_core::made::Made::Draft);
            r.lab_drafts(&w);
            Ok(r)
        }
    }
}
/// In the other program: it is built and lived with, and there somebody hits it. What the game hears is `fits`, or what is wrong.
pub fn answer(kind: &str, text: &str) -> String {
    let Some(kind) = Kind::ALL.into_iter().find(|k| k.name() == kind) else { return "Nobody knows what that is.".into() };
    let from = std::time::Instant::now();
    let mut w = match fits(text).and_then(|_| world(kind, text)) { Ok(w) => w, Err(e) => return e };
    if from.elapsed().as_secs_f32() > BUILD { return "It takes too long to build.".into(); }
    for i in 0..LIVES {
        w.player.lives = 9;
        w.step(&Input { mx: ((i / 90) as f32).sin(), my: ((i / 70) as f32).cos(), attack: i % 40 == 0, ..Input::default() });
        w.events.clear();
        if let Err(e) = w.audit() { return format!("It does not add up: {e}"); }
    }
    "fits".into()
}

struct One { id: u64, folder: PathBuf, kind: Kind, text: String, taken: Taken }
/// What has been subscribed to, tried one after another while the game goes on.
#[derive(Default)]
pub struct Shelf { all: Vec<One>, at: Option<(u64, Aside)> }
impl Shelf {
    /// Steam says what lies where. What is here already is not read again.
    pub fn there(&mut self, folders: &[(u64, PathBuf)]) {
        self.all.retain(|o| folders.iter().any(|f| f.0 == o.id && f.1 == o.folder));
        for (id, folder) in folders.iter().take(MOST) {
            if self.all.iter().any(|o| o.id == *id) { continue; }
            let (kind, text, taken) = match open(folder) { Ok((k, t)) => (k, t, Taken::Trying), Err(e) => (Kind::Creature, String::new(), Taken::No(e)) };
            self.all.push(One { id: *id, folder: folder.clone(), kind, text, taken });
        }
    }
    /// Once a frame. True when something has been decided.
    pub fn turn(&mut self, by: &PathBuf) -> bool {
        if let Some((id, a)) = &mut self.at {
            let Some(done) = a.turn() else { return false };
            let taken = match done { Done::Said(s) if s == "fits" => Taken::Yes, Done::Said(s) => Taken::No(s), Done::Fell => Taken::No("The game falls over with it.".into()), Done::Late => Taken::No("It takes too long.".into()) };
            if let Some(o) = self.all.iter_mut().find(|o| o.id == *id) { o.taken = taken; }
            self.at = None;
            return true;
        }
        let Some(o) = self.all.iter_mut().find(|o| o.taken == Taken::Trying) else { return false };
        match Aside::begin(by, &[ASKED, o.kind.name()], o.text.clone(), PATIENCE) { Ok(a) => { self.at = Some((o.id, a)); false } Err(e) => { o.taken = Taken::No(e.to_string()); true } }
    }
    /// For the page. What a stranger calls their thing is cut short there.
    pub fn guests(&self) -> Vec<Guest> { self.all.iter().map(|o| Guest { name: called(o), room: o.kind == Kind::Room, taken: o.taken.clone() }).collect() }
    /// The lab with one of them, if it was found to be sound.
    pub fn world(&self, n: usize) -> Option<World> { self.all.get(n).filter(|o| o.taken == Taken::Yes).and_then(|o| world(o.kind, &o.text).ok()) }
}
/// By its own words: what somebody is put down to, or what is said on the way in.
fn called(o: &One) -> String {
    let word = match o.kind { Kind::Creature => "who ", Kind::Room => "line " };
    o.text.lines().find_map(|l| l.trim().strip_prefix(word)).map_or(format!("Number {}", o.id), |s| s.split('#').next().unwrap_or("").trim().chars().take(60).collect())
}
