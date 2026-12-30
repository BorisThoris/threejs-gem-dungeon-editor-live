//! The lab's workbench: a few pages with a few rows each, one of which is under the hand. A row is turned, a page is done.
//! What the lists hold is asked of the game (the bank, the creatures, the rooms), so whatever is added there is here as
//! well. The interface only draws `Sheet`s and knows none of the pages; whoever runs the world does what `act` hands back.

mod body;
mod meets;
mod might;
mod mind;
mod room;

use gem_matter::same::Same;
use crate::scene::Place;
use crate::state::World;
use crate::stress::Load;
use crate::tries::{Aim, Harm, MOBS, Put, SLANTS, THINGS};
use gem_matter::trial::{self, Number};
use gem_matter::{Stuff, Zone, bank::{Meet, carries, sears, slick}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page { /// What is under the crosshair: the inspector's own.
    #[default] Look, Paint, SetDown, Harm, Why, Bank, Scene, Cost, /// From here on each is a `Leaf` in a file of its own.
    Body, Meets, Room, Mind,
    Might }
impl Page {
    pub const ALL: [Page; 13] = [Page::Look, Page::Paint, Page::SetDown, Page::Harm, Page::Why, Page::Bank, Page::Scene, Page::Cost, Page::Body, Page::Meets, Page::Room, Page::Mind,
        Page::Might];
    pub fn name(self) -> &'static str { match self { Page::Look => "look", Page::Paint => "paint", Page::SetDown => "set down", Page::Harm => "harm", Page::Why => "why", Page::Bank => "bank", Page::Scene => "scene", Page::Cost => "cost", Page::Body => "creature", Page::Meets => "meetings", Page::Room => "room", Page::Mind => "mind", Page::Might => "tools" } }
}
/// How far a dab goes to each side, in tiles.
const BRUSHES: [f32; 6] = [0.06, 0.12, 0.25, 0.5, 1., 2.];
/// The most a blow can be set to, how many set-ups can be kept, and how many lines a page can show.
const MOST: i32 = 12;
pub const SLOTS: usize = 5;
pub const ROWS: usize = 6;
/// By `Zone`.
pub const ZONES: [&str; Zone::COUNT] = ["head", "heart", "trunk", "left arm", "right arm", "left leg", "right leg", "in hand", "loose on it"];
/// What the scene page does.
const DEEDS: [&str; 4] = ["go there", "keep it", "bring it back", "stress"];

/// One page, as it is to be shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet { pub title: &'static str, /// Which of how many.
    pub nth: (usize, usize), /// A name and what it is set to.
    pub rows: Vec<(&'static str, String)>, /// The row under the hand.
    pub at: usize, /// Running text under the rows: as much of it as there is room for, the first first.
    pub text: Vec<String>, /// What doing it does. Empty where there is nothing to do.
    pub does: &'static str }
/// What only whoever runs the world can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Done { Nothing, Say(String), Go(Place), Keep(usize), Bring(usize), Load(Load), /// A row of the bank to paste.
    Print(String), /// A file of the game's own source, from its root, and what is to be in it.
    Write(String, String) }

/// A page that keeps itself: what its rows are called and set to, and what turning one or doing it does.
trait Leaf {
    /// No more than `ROWS`, with what each is set to.
    fn rows(&self, w: &World) -> Vec<(&'static str, String)>;
    fn text(&self, _w: &World) -> Vec<String> { vec![] }
    /// What the button says; empty when there is nothing to do.
    fn does(&self) -> &'static str { "" }
    fn turn(&mut self, _w: &mut World, _row: usize, _by: i32) {}
    fn act(&mut self, _w: &mut World, _aim: &Aim) -> Done { Done::Nothing }
}
#[derive(Default)]
struct Leaves { body: body::Body, meets: meets::Meets, room: room::Room, mind: mind::Mind, might: might::Might }
impl Leaves {
    fn of(&self, p: Page) -> Option<&dyn Leaf> { Some(match p { Page::Body => &self.body, Page::Meets => &self.meets, Page::Room => &self.room, Page::Mind => &self.mind, Page::Might => &self.might, _ => return None }) }
    fn of_mut(&mut self, p: Page) -> Option<&mut dyn Leaf> { Some(match p { Page::Body => &mut self.body, Page::Meets => &mut self.meets, Page::Room => &mut self.room, Page::Mind => &mut self.mind, Page::Might => &mut self.might, _ => return None }) }
}

pub struct Bench { pub page: Page, at: [usize; Page::ALL.len()],
    stuff: usize, brush: usize, air: bool, rub: bool,
    put: usize, awake: bool,
    harm: usize, much: i32, slant: usize, part: usize,
    back: usize, row: usize, number: usize,
    deed: usize, place: usize, load: usize, slot: usize, leaves: Leaves }
impl Default for Bench { fn default() -> Bench { Bench { page: Page::Look, at: [0; Page::ALL.len()], stuff: Stuff::Water as usize, brush: 3, air: false, rub: false, put: 0, awake: false, harm: 0, much: 3, slant: 0, part: 0, back: 0, row: Stuff::Iron as usize, number: 0, deed: 0, place: 0, load: 0, slot: 0, leaves: Leaves::default() } } }

fn puts() -> impl Iterator<Item = Option<Put>> {
    // Only one of them can wear armour.
    MOBS.iter().flat_map(|k| [Some(Put::Mob(*k, false)), (*k == crate::map::MobKind::Bonehand).then_some(Put::Mob(*k, true))]).flatten()
        .chain([Put::Thing(crate::map::ThingKind::Pillar, 0), Put::Weak]).chain(THINGS.iter().map(|t| Put::Thing(t.0, t.1))).map(Some).chain([None])
}
fn turn(i: &mut usize, by: i32, of: usize) { *i = (*i as i32 + by).rem_euclid(of.max(1) as i32) as usize; }
fn number(n: f32) -> String { if n.is_infinite() { "for ever".into() } else { format!("{}", (n * 100.).round() / 100.) } }

impl Bench {
    /// Open at a page.
    pub fn on(page: Page) -> Bench { Bench { page, ..Bench::default() } }
    pub fn next_page(&mut self, by: i32) { let mut i = self.page as usize; turn(&mut i, by, Page::ALL.len()); self.page = Page::ALL[i]; }
    pub fn next_row(&mut self, w: &World) { let n = self.leaves.of(self.page).map_or(self.rows().len(), |l| l.rows(w).len()); turn(&mut self.at[self.page as usize], 1, n); }
    /// Whether nothing is to harm the player. Whoever runs the world tells it so in every step, for places and copies of it change.
    pub fn unharmed(&self) -> bool { self.leaves.might.unharmed }
    /// Another run: things harm again.
    pub fn harms(&mut self) { self.leaves.might.unharmed = false; }
    /// Whether what the page does goes on for as long as it is held down.
    pub fn goes_on(&self) -> bool { self.page == Page::Paint || self.page == Page::Might && self.leaves.might.goes_on() }
    /// Whether turning the row under the hand changes the world, and not only what the page would do to it.
    pub fn turning_tells(&self) -> bool { match self.page { Page::Bank | Page::Body | Page::Meets | Page::Room => true, Page::Might => self.at[self.page as usize] == 2, _ => false } }
    pub fn stuff(&self) -> Stuff { Stuff::ALL[self.stuff] }
    /// Goes to a page and turns a row of it to this, for scripts and tests. False when it cannot be.
    pub fn set(&mut self, w: &mut World, page: Page, row: &str, to: &str) -> bool {
        self.page = page;
        let Some(i) = self.sheet(w).rows.iter().position(|r| r.0 == row) else { return false };
        self.at[page as usize] = i;
        // Some rows go round and some have ends: up first, and then down.
        [1, -1].into_iter().any(|by| (0..400).any(|_| { if self.sheet(w).rows[i].1 == to { return true; } self.turn(w, by); false }))
    }

    fn rows(&self) -> &'static [&'static str] {
        match self.page {
            Page::Look | Page::Cost => &[], Page::Paint => &["stuff", "brush", "where", "how"], Page::SetDown => &["what", "it is"],
            Page::Harm => &["what", "how hard", "edge", "aimed at"], Page::Why => &["back"], Page::Bank => &["stuff", "number", "value"], Page::Scene => &["do", "room", "load", "shelf"], _ => &[],
        }
    }
    pub fn sheet(&self, w: &World) -> Sheet {
        if let Some(l) = self.leaves.of(self.page) { return Sheet { title: self.page.name(), nth: (self.page as usize + 1, Page::ALL.len()), rows: l.rows(w), at: self.at[self.page as usize], text: l.text(w), does: l.does() }; }
        let values: Vec<String> = match self.page {
            Page::Look | Page::Cost => vec![],
            Page::Paint => vec![self.stuff().row().name.into(), format!("{} tile", BRUSHES[self.brush]), if self.air { "in the air" } else { "where I look" }.into(), if self.rub { "rub out" } else { "put on" }.into()],
            Page::SetDown => vec![puts().nth(self.put).flatten().map_or("take it away".into(), Put::name), if self.awake { "awake" } else { "asleep" }.into()],
            Page::Harm => vec![Harm::ALL[self.harm].name().into(), self.much.to_string(), SLANTS[self.slant].0.into(), match self.part { 0 => "where I look", k => ZONES[k - 1] }.into()],
            Page::Why => vec![if self.back == 0 { "now".into() } else { format!("{} lines", self.back) }],
            Page::Bank => { let (s, n) = (Stuff::ALL[self.row], Number::ALL[self.number]); let (now, was) = (n.of(trial::seen(w.trial(), s)), n.of(s.written())); vec![s.row().name.into(), n.name().into(), match (now, was) { (Some(a), Some(b)) if a != b => format!("{}, was {}", number(a), number(b)), (Some(a), _) => number(a), _ => "it has none".into() }] }
            Page::Scene => vec![DEEDS[self.deed].into(), Place::ALL[self.place].name(), Load::ALL[self.load].name().into(), (self.slot + 1).to_string()],
            _ => vec![],
        };
        let text = match self.page {
            Page::Why if w.why().is_none_or(|y| y.lines.is_empty()) => vec!["nothing has happened yet".into()],
            Page::Why => w.why().map_or(vec![], |y| y.lines.iter().rev().skip(self.back).take(ROWS).map(|l| if l.times > 1 { format!("{} (x{})", l.says, l.times) } else { l.says.clone() }).collect()),
            Page::Bank => meets(Stuff::ALL[self.row]),
            Page::Cost => cost(w),
            _ => vec![],
        };
        Sheet { title: self.page.name(), nth: (self.page as usize + 1, Page::ALL.len()), rows: self.rows().iter().copied().zip(values).collect(), at: self.at[self.page as usize], text, does: match self.page { Page::Look | Page::Cost => "", Page::Paint => if self.rub { "rub" } else { "paint" }, Page::SetDown => "set down", Page::Harm => "do it", Page::Why => "clear", Page::Bank => "print", Page::Scene => "do it", _ => "" } }
    }

    /// The row under the hand, one further or one back.
    pub fn turn(&mut self, w: &mut World, by: i32) {
        let row = self.at[self.page as usize];
        if let Some(l) = self.leaves.of_mut(self.page) { return l.turn(w, row, by); }
        match (self.page, row) {
            (Page::Paint, 0) => turn(&mut self.stuff, by, Stuff::ALL.len()),
            (Page::Paint, 1) => self.brush = (self.brush as i32 + by).clamp(0, BRUSHES.len() as i32 - 1) as usize,
            (Page::Paint, 2) => self.air = !self.air,
            (Page::Paint, _) => self.rub = !self.rub,
            (Page::SetDown, 0) => turn(&mut self.put, by, puts().count()),
            (Page::SetDown, _) => self.awake = !self.awake,
            (Page::Harm, 0) => turn(&mut self.harm, by, Harm::ALL.len()),
            (Page::Harm, 1) => self.much = (self.much + by).clamp(1, MOST),
            (Page::Harm, 2) => turn(&mut self.slant, by, SLANTS.len()),
            (Page::Harm, _) => turn(&mut self.part, by, Zone::COUNT + 1),
            (Page::Why, _) => self.back = (self.back as i32 + by).clamp(0, w.why().map_or(0, |y| y.lines.len() as i32 - 1).max(0)) as usize,
            (Page::Bank, 0) => turn(&mut self.row, by, Stuff::ALL.len()),
            (Page::Bank, 1) => turn(&mut self.number, by, Number::ALL.len()),
            (Page::Bank, _) => if let Some(rows) = trial::turned(w.trial(), Stuff::ALL[self.row], Number::ALL[self.number], by > 0) { w.lab_rows(Some(rows)); },
            (Page::Scene, 0) => turn(&mut self.deed, by, DEEDS.len()),
            (Page::Scene, 1) => turn(&mut self.place, by, Place::ALL.len()),
            (Page::Scene, 2) => turn(&mut self.load, by, Load::ALL.len()),
            (Page::Scene, _) => turn(&mut self.slot, by, SLOTS),
            _ => {}
        }
    }
    /// Does what the page is for, where somebody looks.
    pub fn act(&mut self, w: &mut World, aim: &Aim) -> Done {
        if let Some(l) = self.leaves.of_mut(self.page) { return l.act(w, aim); }
        let did = match self.page {
            Page::Paint => { let (s, r, air) = ((!self.rub).then(|| self.stuff()), BRUSHES[self.brush], self.air); w.lab_do(|w| w.lab_paint(s, r, air, aim)) }
            Page::SetDown => { let (p, awake) = (puts().nth(self.put).flatten(), self.awake); w.lab_do(|w| match p { Some(p) => w.lab_put(p, awake, aim), None => w.lab_away(aim) }) }
            Page::Harm => { let (h, much, slant, part) = (Harm::ALL[self.harm], self.much, SLANTS[self.slant].1, self.part.checked_sub(1).map(|z| Zone::ALL[z])); w.lab_do(|w| w.lab_harm(h, much, slant, part, aim)) }
            Page::Why => { self.back = 0; w.forget_why(); return Done::Nothing; }
            Page::Bank => return Done::Print(trial::printed(w.trial(), Stuff::ALL[self.row])),
            Page::Scene => return match self.deed { 0 => Done::Go(Place::ALL[self.place]), 1 => Done::Keep(self.slot), 2 => Done::Bring(self.slot), _ => Done::Load(Load::ALL[self.load]) },
            _ => return Done::Nothing,
        };
        match did { Ok(()) => Done::Nothing, Err(e) => Done::Say(e.into()) }
    }
}

/// Everything the bank has a stuff do when it meets another, and what it does by itself.
fn meets(s: Stuff) -> Vec<String> {
    let mut v: Vec<String> = trial::meetings().iter().enumerate().filter(|(_, m)| m.0 == s || m.1 == s).map(|(i, m)| {
        let o = gem_matter::bank::name(if m.0 == s { m.1 } else { m.0 });
        let how = match (m.2, m.0 == s) { (Meet::Quench, _) => "both are spent".into(), (Meet::Light, true) => "takes fire".into(), (Meet::Light, _) => "lights it".into(), (Meet::Set(x), _) => format!("makes {}", x.row().name), (Meet::Eat, true) => "eats it".into(), (Meet::Eat, _) => "is eaten".into(), (Meet::Temper, _) => "hot, goes brittle".into(), (Meet::Toughen, _) => "hot but dark, goes tough".into(), (Meet::Melt, _) => "melts".into(), (Meet::Feed, true) => "grows there".into(), (Meet::Feed, _) => "feeds it".into(), (Meet::Float, true) => "floats on it".into(), (Meet::Float, _) => "bears it up".into(), (Meet::Foul, true) => "fouls all of it".into(), (Meet::Foul, _) => "is fouled by it".into(), (Meet::Slake(x), true) => format!("boils it, leaves {}", x.row().name), (Meet::Slake(_), _) => "is boiled by it".into(), (Meet::Smother, true) => "puts it out and stays".into(), (Meet::Smother, _) => "is put out by it".into(), (Meet::Sicken, true) => "poisons it".into(), (Meet::Sicken, _) => "poisoned by it".into(), (Meet::Mend, _) => "closes its wounds".into(), (Meet::Cure, _) => "each undoes the other".into(), (Meet::Flash, true) => "goes off".into(), (Meet::Flash, _) => "sets it off".into(), (Meet::Wake, true) => "warmed, takes its old shape".into(), (Meet::Wake, _) => "gives it its old shape".into(), (Meet::Draw, true) => "draws it".into(), (Meet::Draw, _) => "drawn to it".into() };
        format!("{o}: {how} ({})", i + 1)
    }).collect();
    let is: Vec<&str> = [(carries(s), "carries a charge"), (slick(s), "slick"), (sears(s), "sears")].into_iter().filter(|k| k.0).map(|k| k.1).collect();
    if !is.is_empty() { v.push(is.join(", ")); }
    if v.is_empty() { v.push("meets nothing".into()); }
    v
}
/// What a step costs and what there is of everything.
fn cost(w: &World) -> Vec<String> {
    let awake = w.mobs.iter().filter(|m| !m.gone && !matches!(m.mode, crate::state::Mode::Dead | crate::state::Mode::Sleep)).count();
    let mut v = vec![format!("grains {}, cells {}", w.grains.len(), w.pools.cells.len()), format!("awake {awake}, fires {}", w.fires.len())];
    let work = w.why().map_or(&[][..], |y| &y.work);
    if !work.is_empty() { v.push(format!("a step {:.2} ms", work.iter().map(|k| k.1).sum::<f32>())); }
    let mut by: Vec<_> = work.iter().collect();
    by.sort_by(|a, b| b.1.against(&a.1));
    v.extend(by.iter().map(|k| format!("{} {:.2}", k.0, k.1)));
    v
}
