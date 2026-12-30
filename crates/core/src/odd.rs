//! Places that are absurd, or rare, or only quiet: at most one of them in a run, and never beside a wonder. Which one, and from
//! which floor down it is looked for, is drawn once, as the run begins, and goes with the run from then on: into its save and
//! onto its tape. What somebody has found before only counts there. No floor that is opened later asks about it.
//!
//! This is the draw and what all of them have in common. Each has a row in `Odd::row`, and a file of its own in `odd/` that lays
//! it. For all of them: off the way on, never a room that can shut somebody in, no gem that a run needs, no key, nothing that
//! makes the next run stronger, and not a word that explains the joke.

use gem_matter::same::Alike;
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::odd::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Odd {
    /// It is sitting down.
    Evening,
    Mousehole,
    Bakery,
    /// Under the snore.
    Snore,
    Cupboard,
    /// The wakeful one.
    Lake,
    /// Below stairs, at a mouse's size.
    Kitchen,
    Supper,
    Queue,
    Brittle,
    Cloud,
    Exchange,
    Tabletop,
}

/// Lays a place somewhere on this floor before anybody has set foot on it. None: there is no room for it here, and nothing has
/// been touched; then the next floor down is asked.
pub type Lay = fn(&mut World, &mut Rng) -> Option<Here>;

#[derive(Clone, Copy)]
pub struct Row {
    /// One word, for saves and for the lab: rows may be put in another order, names stay.
    pub name: &'static str,
    /// How often it is drawn, beside the others.
    pub weight: u32,
    /// The first and the last floor it may be on.
    pub floors: (u32, u32),
    /// The place that is laid when this one is drawn, if one gets there by way of another.
    pub by: Option<Odd>,
    /// Finished. Until then no run draws it, and only the lab shows it.
    pub ready: bool,
    pub lay: Option<Lay>,
    /// What goes on there, sixty times a second, for as long as somebody is on its floor.
    pub step: Option<fn(&mut World)>,
    /// Said once, on the way in: what is there, never why. Empty: nothing is said.
    pub line: &'static str,
}
const fn row(name: &'static str, weight: u32, floors: (u32, u32)) -> Row { Row { name, weight, floors, by: None, ready: false, lay: None, step: None, line: "" } }

impl Odd {
    pub const ALL: [Odd; 13] = { use Odd::*; [Evening, Mousehole, Bakery, Snore, Cupboard, Lake, Kitchen, Supper, Queue, Brittle, Cloud, Exchange, Tabletop] };
    pub fn row(self) -> Row {
        const ANY: (u32, u32) = (1, crate::tuning::FLOORS);
        match self {
            Odd::Evening => row("evening", 2, (2, 3)),
            Odd::Mousehole => row("mousehole", 4, ANY),
            Odd::Bakery => row("bakery", 4, (1, 2)),
            Odd::Snore => row("snore", 3, (2, 3)),
            Odd::Cupboard => row("cupboard", 4, ANY),
            Odd::Lake => row("lake", 3, (2, 3)),
            Odd::Kitchen => Row { by: Some(Odd::Mousehole), ..row("kitchen", 2, ANY) },
            Odd::Supper => row("supper", 3, ANY),
            Odd::Queue => row("queue", 4, ANY),
            Odd::Brittle => row("brittle", 3, (2, 3)),
            Odd::Cloud => row("cloud", 2, ANY),
            Odd::Exchange => row("exchange", 4, ANY),
            Odd::Tabletop => row("tabletop", 1, (2, 3)),
        }
    }
    pub fn named(s: &str) -> Option<Odd> { Odd::ALL.into_iter().find(|o| o.row().name == s) }
    /// Those a run may draw.
    pub fn ready() -> Vec<Odd> { Odd::ALL.into_iter().filter(|o| o.row().ready).collect() }
    /// What is laid for it.
    fn laid(self) -> Odd { self.row().by.unwrap_or(self) }
}

/// What somebody has found of all this, over all their runs. It is kept with the machine's records, and each run begins with a copy.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub met: Vec<Odd>,
    /// The last few found, the latest first.
    pub last: Vec<Odd>,
    /// Runs begun since one had any.
    pub dry: u32,
    /// Runs begun since one gave something there is only one of. See `crate::uniques`.
    pub bare: u32,
}
fn names(v: &[Odd]) -> String { v.iter().map(|o| o.row().name).collect::<Vec<_>>().join("+") }
fn named(s: &str) -> Vec<Odd> { let mut v = vec![]; for o in s.split('+').filter_map(Odd::named) { if !v.contains(&o) { v.push(o); } } v }
crate::pack::pack_all!(Odd);
crate::pack::pack!(Known { met, last, dry } gifts { bare });
impl Known {
    /// In one word.
    pub fn to_text(&self) -> String { format!("{}/{}/{}{}", names(&self.met), names(&self.last), self.dry, if self.bare > 0 { format!("/{}", self.bare) } else { String::new() }) }
    /// What a row no longer stands for is forgotten.
    pub fn from_text(s: &str) -> Option<Known> {
        let parts: Vec<&str> = s.split('/').collect();
        let (met, last, dry, bare) = match parts[..] { [met, last, dry] => (met, last, dry, 0), [met, last, dry, bare] => (met, last, dry, bare.parse().ok()?), _ => return None };
        let mut last = named(last);
        last.truncate(LAST);
        Some(Known { met: named(met), last, dry: dry.parse().ok()?, bare })
    }
    fn found(&mut self, o: Odd) {
        if !self.met.contains(&o) { self.met.push(o); }
        self.last.retain(|l| *l != o);
        self.last.insert(0, o);
        self.last.truncate(LAST);
    }
    /// The records take over what the run being played has found. True when there was something new. A run whose seed was typed
    /// in counts for what was seen in it, and for nothing else.
    pub fn watch(&mut self, w: &World) -> bool {
        let was = self.clone();
        if let Some(k) = &w.odds.known { (self.last, self.dry, self.bare) = (k.last.clone(), k.dry, k.bare); }
        for o in w.odds.known.iter().flat_map(|k| &k.met).chain(&w.odds.found) { if !self.met.contains(o) { self.met.push(*o); } }
        *self != was
    }
}

/// What a run has, if it has anything, and the first floor that is asked whether there is room for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Draw { pub what: Option<Odd>, pub deep: u32 }
crate::pack::pack!(Draw { what, deep });

/// The one draw of a run. It follows from the seed, from what somebody has found before, and from which places there are.
/// Nothing known: the seed alone says it, as for one that was typed in.
pub fn draw(seed: u32, known: Option<&Known>, ready: &[Odd]) -> Draw {
    let mut rng = Rng::named(seed, "odd");
    let chance = (ready.len() as f32 * EACH).smaller(MOST);
    let many = ready.len() >= MANY;
    let hit = rng.unit() < chance;
    if ready.is_empty() || !hit && !(many && known.is_some_and(|k| k.dry >= DRY)) { return Draw::default(); }
    // Of few places not all of the last ones can be left out, or there would be nothing to draw.
    let out: &[Odd] = known.map_or(&[], |k| &k.last[..k.last.len().smaller(ready.len() / 2)]);
    let weighs = |o: Odd| if out.contains(&o) { 0 } else { o.row().weight * if many && known.is_some_and(|k| !k.met.contains(&o)) { UNMET } else { 1 } };
    let all: u32 = ready.iter().map(|o| weighs(*o)).sum();
    let mut n = rng.int(1, all.max(1) as i32) as u32;
    let what = ready.iter().copied().find(|o| { let w = weighs(*o); if n <= w { return w > 0; } n -= w; false });
    let deep = what.map_or(0, |o| { let f = o.laid().row().floors; rng.int(f.0 as i32, f.1 as i32) as u32 });
    Draw { what, deep }
}

/// A place that has been laid on this floor.
#[derive(Clone, Debug)]
pub struct Here {
    pub what: Odd,
    /// The rooms it has taken: no coffer, scene or wonder is put into them.
    pub rooms: Vec<usize>,
    /// What to look at.
    pub at: (f32, f32),
    /// Somebody has been in.
    pub seen: bool,
    /// What it remembers, in numbers of its own: how warm a kettle is, how much coal is left.
    pub state: [f32; 4],
}
crate::pack::pack!(Here { what, rooms, at, seen, state });
impl Here {
    pub fn new(what: Odd, rooms: Vec<usize>, at: (f32, f32)) -> Here { Here { what, rooms, at, seen: false, state: [0.; 4] } }
}

/// The draw as a run carries it.
#[derive(Clone, Debug, Default)]
pub struct Odds {
    /// None where the seed was typed in, or nobody keeps records.
    pub known: Option<Known>,
    pub draw: Draw,
    /// The floor it was laid on, once there was room.
    pub on: Option<u32>,
    pub here: Option<Here>,
    /// What this run has come upon, for the records.
    pub found: Vec<Odd>,
    /// What there is only one of, and whether it is still to be found.
    pub gift: crate::uniques::Gift,
    #[cfg(test)]
    stands_in: Option<Lay>,
}
#[cfg(not(test))]
crate::pack::pack!(Odds { known, draw, on, here, found } gifts { gift });
#[cfg(test)]
crate::pack::pack!(Odds { known, draw, on, here, found } gifts { gift } anew { stands_in: None });
impl Odds {
    pub fn begun(seed: u32, known: Option<Known>) -> Odds { Odds::begun_of(seed, known, &Odd::ready()) }
    fn begun_of(seed: u32, mut known: Option<Known>, ready: &[Odd]) -> Odds {
        let draw = draw(seed, known.as_ref(), ready);
        let gift = crate::uniques::Gift::drawn(seed, known.as_ref().map_or(0, |k| k.bare));
        if let Some(k) = &mut known { k.bare = k.bare.saturating_add(1); k.dry = if draw.what.is_some() { 0 } else { k.dry.saturating_add(1) }; }
        Odds { known, draw, gift, ..Default::default() }
    }
    /// Another run begins in the same world: from above again, or once more round.
    pub(crate) fn again(&mut self, seed: u32) { *self = Odds { found: std::mem::take(&mut self.found), ..Odds::begun(seed, self.known.take()) }; }
    /// Whether this run has it, on whichever floor, found or not.
    pub fn has(&self, o: Odd) -> bool { self.draw.what.is_some_and(|w| w == o || w.laid() == o) }
    /// Nothing is written for a run that has none and knows of none, so a save from before all this reads the same.
    pub(crate) fn to_text(&self) -> String {
        let mut s = self.draw.what.map_or(String::new(), |o| format!(" odd={}:{}:{}", o.row().name, self.draw.deep, self.on.unwrap_or(0)));
        s += &self.gift.to_text();
        if let Some(k) = &self.known { s += &format!(" knew={}", k.to_text()); }
        s
    }
    pub(crate) fn from_text(odd: Option<&str>, knew: Option<&str>) -> Odds {
        let read = |s: &str| { let [name, deep, on] = s.split(':').collect::<Vec<_>>()[..] else { return None }; Some((Odd::named(name)?, deep.parse().ok()?, on.parse().ok()?)) };
        let (draw, on) = odd.and_then(read).map_or((Draw::default(), 0), |(o, deep, on): (Odd, u32, u32)| (Draw { what: Some(o), deep }, on));
        Odds { known: knew.and_then(Known::from_text), draw, on: Some(on).filter(|n| *n > 0), ..Default::default() }
    }
}

impl World {
    /// Before wonders, secrets and coffers, which leave its rooms alone.
    pub(crate) fn lay_odd(&mut self) {
        self.odds.here = None;
        let Some(what) = self.odds.draw.what.map(Odd::laid) else { return };
        let (row, d) = (what.row(), self.depth);
        // Where it was laid it is laid again, for whoever comes back to that floor.
        if !self.odds.on.map_or(d >= self.odds.draw.deep && d <= row.floors.1, |on| on == d) { return; }
        let lay = row.lay;
        #[cfg(test)]
        let lay = self.odds.stands_in.or(lay);
        let mut rng = Rng::named(self.floor.seed, &format!("odd{d}"));
        let Some(here) = lay.and_then(|lay| lay(self, &mut rng)) else { return };
        (self.odds.on, self.odds.here) = (Some(d), Some(here));
        self.sim.dirty = true;
    }
    /// Whether an odd place has a room for itself.
    pub(crate) fn odd_in(&self, room: usize) -> bool { self.odds.here.as_ref().is_some_and(|h| h.rooms.contains(&room)) }
    /// Rooms one of these could be in: plain ones, so wide at least, with nobody's trade in them, that everybody can walk past on
    /// the way to everywhere else, and that have two ways out or one that nothing shuts.
    pub fn odd_rooms(&self, least: i32) -> Vec<usize> {
        let f = &self.floor;
        let whole = f.reachable(false);
        f.rooms.iter().filter(|r| r.kind == RoomKind::Normal && r.dist > 0 && r.w.smaller(r.h) >= least && f.made_of(r.id).is_none()).map(|r| r.id).filter(|&r| {
            let ways: Vec<&Door> = f.doors.iter().filter(|d| (d.room == r || d.other == r) && matches!(d.kind, DoorKind::Door | DoorKind::Arch)).collect();
            if ways.len() < 2 && !ways.iter().any(|d| d.kind == DoorKind::Arch) { return false; }
            let own = |i: usize| f.room_at[i] == r as i16;
            let mut without = f.clone();
            for i in 0..without.flags.len() { if own(i) { without.flags[i] |= SOLID; } }
            without.reachable(false).iter().enumerate().all(|(i, on)| *on || !whole[i] || own(i))
        }).collect()
    }
    /// Somebody has come upon it. A place that is reached by way of another says so itself.
    pub(crate) fn odd_met(&mut self, o: Odd) {
        if self.odds.found.contains(&o) { return; }
        self.odds.found.push(o);
        let Some(k) = &mut self.odds.known else { return };
        k.found(o);
        // The save is of how the floor began, but what has been seen stays seen.
        let knew = format!(" knew={}", k.to_text());
        let kept: String = self.sim.checkpoint.split(' ').filter(|p| !p.starts_with("knew=")).collect::<Vec<_>>().join(" ");
        if !kept.is_empty() { self.sim.checkpoint = kept + &knew; }
    }
    pub(crate) fn odd_step(&mut self) {
        let Some(what) = self.odds.here.as_ref().map(|h| h.what) else { return };
        if let Some(step) = what.row().step { step(self); }
        let k = self.odds.here.as_ref().map_or(0, |h| self.party_where(|p| h.rooms.iter().any(|r| *r as i32 == p.room)));
        self.sit(k);
        let room = self.player.room;
        let Some(h) = self.odds.here.as_mut().filter(|h| !h.seen && h.rooms.iter().any(|r| *r as i32 == room)) else { return };
        h.seen = true;
        self.odd_met(what);
        let line = what.row().line;
        if !line.is_empty() { self.say(line); }
    }
    /// A run that has this one, on this floor. For the lab: it need not be finished.
    pub(crate) fn odd_forced(seed: u32, depth: u32, what: Odd) -> World {
        let mut w = World::arriving(seed, crate::data::Delver::ALL[0], Floor::generate(seed, depth, Options::default()));
        w.depth = depth;
        w.odds = Odds { draw: Draw { what: Some(what), deep: depth }, ..Default::default() };
        let f = std::mem::replace(&mut w.floor, blank(0, 0, 1, 1, vec![]));
        w.open(f);
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Delver;

    /// Takes the first room there is, and does nothing to it.
    fn plain(w: &mut World, _: &mut Rng) -> Option<Here> {
        let r = *w.odd_rooms(6).first()?;
        let at = w.spot_in(r);
        Some(Here::new(Odd::Lake, vec![r], at))
    }
    fn with(seed: u32, deep: u32, known: Option<Known>, lay: Lay) -> World {
        let mut w = World::arriving(seed, Delver::ALL[0], blank(0, 0, 1, 1, vec![]));
        w.odds = Odds { known, draw: Draw { what: Some(Odd::Lake), deep }, stands_in: Some(lay), ..Default::default() };
        w.enter(1);
        w
    }

    /// The figures of the plan, by players who find whatever they draw.
    #[test]
    fn few_come_twice_and_nobody_waits_long() {
        let (mut ten, mut thirty, mut by) = (0, 0, [0u32; 13]);
        const WHO: u32 = 2000;
        for p in 0..WHO {
            let (mut k, mut since) = (Known::default(), 0);
            for run in 0..60 {
                if run == 10 { ten += k.met.len(); }
                if run == 30 { thirty += k.met.len(); }
                let was = k.clone();
                let o = Odds::begun_of(p * 977 + run * 7919 + 1, Some(k), &Odd::ALL);
                k = o.known.unwrap();
                let Some(w) = o.draw.what else { since += 1; assert!(since <= DRY && k.dry == since); continue };
                since = 0;
                assert!(!was.last.contains(&w), "{w:?} again after {:?}", was.last);
                let f = w.laid().row().floors;
                assert!((f.0..=f.1).contains(&o.draw.deep));
                k.found(w);
                if run >= 30 { by[w as usize] += 1; }
            }
        }
        let (ten, thirty) = (ten as f32 / WHO as f32, thirty as f32 / WHO as f32);
        println!("{ten} different ones in ten runs, {thirty} in thirty");
        assert!((4. ..6.).contains(&ten) && (10. ..12.).contains(&thirty), "{ten} {thirty}");
        let each: Vec<f32> = Odd::ALL.iter().map(|o| by[*o as usize] as f32 / (WHO * 30) as f32).collect();
        println!("in the long run one in {:?}", each.iter().map(|e| (1. / e).round()).collect::<Vec<_>>());
        for (a, b) in Odd::ALL.iter().zip(&each).flat_map(|a| Odd::ALL.iter().zip(&each).map(move |b| (a, b))) { if a.0.row().weight > b.0.row().weight { assert!(a.1 > b.1, "{:?} {:?}", a, b); } }
    }

    #[test]
    fn the_draw_waits_until_there_is_something_to_draw() {
        for s in 0..400 { assert_eq!(draw(s, None, &[]), Draw::default()); }
        let often = |ready: &[Odd]| (0..8000).filter(|s| draw(s * 31 + 7, None, ready).what.is_some()).count() as f32 / 8000.;
        for n in [1, 2, 3] { let is = often(&Odd::ALL[..n]); assert!((is - n as f32 * EACH).abs() < 0.03, "{n}: {is}"); }
        assert!((often(&Odd::ALL) - MOST).abs() < 0.03);
        // One place alone comes again, and is not dearer for having been seen.
        let k = Known { met: vec![Odd::Lake], last: vec![Odd::Lake], dry: 9, bare: 0 };
        let n = (0..800).filter(|s| draw(*s, Some(&k), &[Odd::Lake]).what.is_some()).count();
        assert!((60..150).contains(&n), "{n}");
        // The same seed says the same thing.
        for s in 0..50 { assert_eq!(draw(s, Some(&k), &Odd::ALL), draw(s, Some(&k), &Odd::ALL)); }
    }

    #[test]
    fn what_is_known_goes_through_a_line_of_text() {
        let k = Known { met: vec![Odd::Queue, Odd::Lake], last: vec![Odd::Lake], dry: 2, bare: 0 };
        assert_eq!(Known::from_text(&k.to_text()), Some(k.clone()));
        assert_eq!(Known::from_text("queue+lake/lake/2/7"), Some(Known { bare: 7, ..k.clone() }));
        assert_eq!(Known::from_text("//0"), Some(Known::default()));
        assert_eq!(Known::from_text("lake+gone+lake/lake/1").unwrap().met, [Odd::Lake]);
        assert!(Known::from_text("lake").is_none() && !k.to_text().contains(' '));
        for (i, o) in Odd::ALL.into_iter().enumerate() {
            let r = o.row();
            assert!(o as usize == i && Odd::named(r.name) == Some(o) && r.weight > 0 && r.name.bytes().all(|b| b.is_ascii_lowercase()));
            assert!(1 <= r.floors.0 && r.floors.0 <= r.floors.1 && r.floors.1 <= crate::tuning::FLOORS);
            if r.ready { assert!(o.laid().row().lay.is_some() && o.laid().row().ready, "{o:?} cannot be laid"); }
        }
    }

    #[test]
    fn a_run_has_its_place_once_and_a_save_brings_it_back() {
        let mut laid = 0;
        for s in 0..12 {
            let mut w = with(s * 101 + 3, 1, Some(Known::default()), plain);
            for d in 1..=crate::tuning::FLOORS {
                if d > 1 { w.enter(d); }
                assert!(w.wonder.is_none(), "both");
                let Some(h) = w.odds.here.clone() else { continue };
                laid += 1;
                assert_eq!(w.odds.on, Some(d));
                let r = h.rooms[0];
                assert!(w.odd_in(r) && !w.hoard.iter().any(|c| w.floor.things[c.thing].room == r) && !w.secrets.scenes.iter().any(|t| t.room == r));
                // Found, and it stays found, though the save is of the first step.
                (w.player.x, w.player.y) = h.at;
                w.player.room = r as i32;
                w.odd_step();
                assert!(w.odds.found == [Odd::Lake] && w.odds.known.as_ref().unwrap().last == [Odd::Lake]);
                let b = World::resume(w.checkpoint()).expect("a save");
                assert_eq!((b.odds.draw, b.odds.on, &b.odds.known), (w.odds.draw, Some(d), &w.odds.known));
                assert!(b.wonder.is_none());
                let mut rec = Known::default();
                assert!(rec.watch(&w) && !rec.watch(&w) && rec.met == [Odd::Lake]);
            }
        }
        println!("room for one in {laid} of 12 runs");
        assert!(laid >= 9, "{laid}");
        // Where there is never room, there is nothing, and that is no harm.
        let mut w = with(5, 1, None, |_, _| None);
        for d in 2..=crate::tuning::FLOORS { w.enter(d); assert!(w.odds.on.is_none() && w.odds.here.is_none()); }
    }
}
