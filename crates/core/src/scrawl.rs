//! What the old shift wrote on a wall, when the room it is in has something to say for itself. What lies there, what stands
//! there and who sleeps there is looked up in the table of meetings, and a line is made of a row that would come true in that
//! very room. Nothing here knows a room by its name, and what is said is so because the bank says it. Where nothing in a room
//! can do anything to anything, or all of it has been read somewhere before, the old lines stand: first those of that floor, in their
//! order. Nothing is read a second time before everything has been read once (`Home::read`), but on the same wall.

use gem_matter::same::Alike;
use crate::craft::capital;
use crate::data::{WRITINGS, WRITTEN};
use crate::ether::figure;
use crate::learn::{stuff, word};
use crate::map::*;
use crate::state::*;
use crate::tuning::scrawl::*;
use gem_matter::bank::{MEETINGS, PLACED, Pair, carries, slick};
use gem_matter::{Figure, Meet, Stuff, plan};

/// Who or what a stuff belongs to, in one room: it lies loose or runs, it is what a thing is made of, or it is on somebody.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Is { loose: bool, stands: bool, worn: bool }
type Room = [Is; Stuff::ALL.len()];
const NOTHING: Room = [Is { loose: false, stands: false, worn: false }; Stuff::ALL.len()];

/// The stuffs a figure has enough of to matter, with or without what it wears.
fn mostly(f: Figure, clad: bool) -> impl Iterator<Item = Stuff> {
    // A wall in view asks every time its room changes. Count each immutable plan once.
    use std::sync::OnceLock;
    type Materials = [[bool; Stuff::ALL.len()]; 2];
    static CACHE: [OnceLock<Materials>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let count = || {
        let p = plan(f);
        let mut n = [[0usize; Stuff::ALL.len()]; 2];
        for s in &p.slots {
            n[1][s.stuff as usize] += 1;
            if !s.worn { n[0][s.stuff as usize] += 1; }
        }
        let least = (p.slots.len() as f32 * MATTERS) as usize;
        n.map(|row| row.map(|n| n > least))
    };
    let has = if f == Figure::Draft { count()[clad as usize] } else { CACHE[f as usize].get_or_init(count)[clad as usize] };
    Stuff::ALL.into_iter().filter(move |s| has[*s as usize])
}
/// Open fire goes by `Ember` in the table.
fn name(s: Stuff) -> &'static str { if s == Stuff::Ember { "fire" } else { s.row().name } }

/// A row of the table, as somebody would have scratched it. `who`: the second of the two is on somebody who sleeps there.
fn line(a: Stuff, b: Stuff, how: Meet, who: bool, pick: usize) -> String {
    let (a, b) = (name(a), name(b));
    let ca = capital(a);
    let of = |all: &[String]| all[pick % all.len()].clone();
    if who {
        return match how {
            Meet::Eat => of(&[format!("He sleeps in his {b}. {ca} would have it off him before he woke."), format!("Do not waste a blade on the {b} he wears. There is {a} in here.")]),
            Meet::Light => format!("He lies down in {a} of a night. One spark, I said. One."),
            Meet::Quench => format!("Whatever burns in here goes out in {a}. That was his bed."),
            Meet::Temper => format!("Hot {a}, cold {b}, one knock. He was never the same."),
            Meet::Set(into) => format!("{ca} on him sets as {}. He will hold still for that.", name(into)),
            Meet::Toughen => format!("His {a} was cooled in {b}. You will not chip it, so go round it."),
            Meet::Melt => format!("{ca} by him will not last. He is warm."),
            Meet::Feed => format!("{ca} was on his {b} by the morning. He has not said anything about it."),
            Meet::Float => format!("Pour {a} on him and it stays on top. Then think about your lamp."),
            Meet::Foul => format!("{ca} in him goes all through him. He is no better for it."),
            Meet::Smother => format!("Whatever burns on him, {a} will put a stop to it."),
            Meet::Slake(_) => format!("He lies in {a}. Tip some {b} over him, and stand well back."),
            Meet::Sicken => format!("A little {a} on the blade first. Then keep away, and count."),
            Meet::Mend => format!("Do not spill {a} near him. It mends him as well as you."),
            Meet::Cure => format!("The {b} was working on him until he fell in the {a}."),
            Meet::Flash => format!("{ca} beside him, a spark from the door. Nobody woke."),
            Meet::Wake => format!("His {b} warms the {a}, and it remembers."),
            Meet::Draw => format!("Hold {a} near him and his {b} comes to you. So does he."),
        };
    }
    match how {
        Meet::Quench => of(&[format!("If the {b} gets away from you, there is {a}. Do not stand there."), format!("{ca} on {b}. We lost the hut and kept the shift.")]),
        Meet::Light => of(&[format!("Keep your {b} off the {a}. I will not write it a third time."), format!("Somebody set his lamp down by the {a}. There is no somebody now."), format!("{ca} in here. If you must be followed, be followed over it.")]),
        Meet::Set(into) => of(&[format!("{ca} goes hard in {b}. You can walk on it. Let another man go first."), format!("My boot is in there. {ca} met {b}, and it is all {} now.", name(into))]),
        Meet::Eat => of(&[format!("{ca} had the {b} off the door in an hour. Mind your own."), format!("Good {b} does not keep in this room. The {a} sees to it.")]),
        Meet::Temper => format!("Took {a} from the heat to the {b} and it rang wrong. One knock and it was bits."),
        Meet::Toughen => of(&[format!("Let the {a} go dark first, then into the {b} with it. Mine has not chipped since."), format!("He put it in the {b} while it glowed. Wait until it does not.")]),
        Meet::Melt => format!("{ca} will hold you until somebody brings {b}."),
        Meet::Feed => of(&[format!("Mop up the {b}. The {a} likes it."), format!("{ca} again. It comes where there is {b}.")]),
        Meet::Float => of(&[format!("{ca} lies on top of {b}. Do not think it is out because it is wet."), format!("We tipped {b} on burning {a}. Now all of it burns.")]),
        Meet::Sicken => of(&[format!("Look where you kneel. {ca} finds every cut."), format!("He went through the {a} to save ten steps. He did not save them.")]),
        Meet::Mend => of(&[format!("{ca} closes what a blade opened. Leave some for the next."), format!("Kneel in the {a} if you are cut. If you are not, step round it.")]),
        Meet::Cure => of(&[format!("Pour {a} on the {b} and both are gone."), format!("If it is the {b}, find the {a}. Do not sit down first.")]),
        Meet::Flash => format!("No {b} by the {a}. The last man to try it is on the ceiling."),
        Meet::Wake => format!("Bent it, threw it by the {b}, and the {a} straightened itself."),
        Meet::Draw => format!("My {b} went across the room to the {a}, and I had hold of it."),
        Meet::Slake(into) => of(&[format!("Keep the {b} away from the {a}. It wants no spark."), format!("They limed him with {a}, and it came through the roof on him. Now it is {}, and he is not there.", name(into))]),
        Meet::Smother => of(&[format!("No water left. {ca} on the {b} did as well."), format!("Keep some {a} by the {b}. It does not steam and it does not run away.")]),
        Meet::Foul => of(&[format!("Do not drink here. {ca} got in the {b}, and there is no getting it out."), format!("One drop of {a}, and all the {b} is as bad.")]),
    }
}
/// What a line is about: a row of the table, or one stuff twice for what it is to stand on it.
type Row = (Stuff, Stuff);
fn underfoot(s: Stuff, pick: usize) -> Option<String> {
    let mut all = vec![];
    if carries(s) { all.push(format!("Do not stand in the {} when the blue shot goes off. Stand him in it.", name(s))); }
    if slick(s) { all.push(format!("Walk on the {}. The one who runs on it is the one who is caught.", name(s))); }
    (!all.is_empty()).then(|| all.swap_remove(pick % all.len()))
}
/// Everything that could be said of a room, those that need nobody's help first.
fn all(room: &Room, pick: usize) -> Vec<(Row, String)> {
    let is = |s: Stuff| room[s as usize];
    let there = |s: Stuff| is(s) != Is::default();
    let hot = there(Stuff::Ember) || there(Stuff::Slag);
    let mut out = vec![];
    for (a, b, how) in MEETINGS {
        // One of the two has to be able to get to the other, and what is only brittle after heat needs heat.
        if !there(a) || !there(b) || !(is(a).loose || is(b).loose) || how == Meet::Temper && !hot { continue; }
        out.push(((a, b), line(a, b, how, is(b).worn && !is(b).loose && !is(b).stands, pick)));
    }
    if !out.is_empty() { return out; }
    // Whoever reads it has a lamp.
    for (a, b, how) in MEETINGS { if how == Meet::Light && b == Stuff::Ember && is(a).loose { out.push(((a, b), line(a, b, how, false, pick))); } }
    out.extend(Stuff::ALL.into_iter().filter(|s| is(*s).loose).filter_map(|s| Some(((s, s), underfoot(s, pick)?))));
    out
}

impl World {
    fn stuffs_of(&self, room: usize) -> Room {
        let mut r = NOTHING;
        let f = &self.floor;
        let within = |x: f32, y: f32| f.room_of(x, y) == room as i32;
        for p in [&self.pools, &self.growth] { for c in &p.cells { let (x, y) = p.spot(c.at); if within(x, y) { r[c.stuff as usize].loose = true; } } }
        for t in f.things.iter().filter(|t| !t.gone && t.room == room && within(t.x, t.y)) {
            if let Some(s) = crate::props::holds(t) { r[s as usize].loose = true; }
            if is_alight(t) || t.kind == ThingKind::Forge && t.on { r[Stuff::Ember as usize].loose = true; }
            if let Some((g, _)) = crate::props::stance(t) { for s in mostly(g, true) { r[s as usize].stands = true; } }
        }
        for m in self.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead && crate::ether::parts(m.kind) && within(m.x, m.y)) { for s in mostly(figure(m.kind), m.clad) { r[s as usize].worn = true; } }
        r
    }
    /// What is written on a wall, and what it is about. One that has been read says the same again; `state` and `v` of the thing are which.
    fn writing(&self, i: usize) -> (Says, String) {
        let t = &self.floor.things[i];
        self.line_for(t, &self.stuffs_of(t.room))
    }
    fn line_for(&self, t: &Thing, room: &Room) -> (Says, String) {
        let n = t.n.max(0) as usize;
        let mut said = all(room, n / 3);
        if !said.is_empty() { let by = n % said.len(); said.rotate_left(by); }
        let was = match t.state { OF_SHIFT => return (Says::Shift(t.v as usize), WRITINGS[t.v as usize % WRITINGS.len()].into()), _ => row_at((t.state, t.v)) };
        if let Some(r) = was { let l = said.into_iter().find(|s| s.0 == r).map(|s| s.1).or_else(|| of_row(r, n / 3)).unwrap_or_default(); return (Says::Room(r), l); }
        let read = &self.home.read;
        if let Some((r, l)) = said.iter().find(|s| !read.rows.contains(&s.0)) { return (Says::Room(*r), l.clone()); }
        let of = |f: usize| (WRITTEN[f]..WRITTEN.get(f + 1).copied().unwrap_or(WRITINGS.len())).find(|k| read.lines >> k & 1 == 0);
        let here = (self.depth.max(1) as usize - 1).smaller(WRITTEN.len() - 1);
        // Everything has been read: it begins again.
        let k = of(here).or_else(|| (0..WRITTEN.len()).find_map(of)).unwrap_or(WRITTEN[here]);
        (Says::Shift(k), WRITINGS[k].into())
    }
    /// What a wall says to whoever reads it now.
    pub fn scrawl(&self, i: usize) -> String { self.writing(i).1 }
    pub(crate) fn read_wall(&mut self, i: usize) {
        let (what, line) = self.writing(i);
        if self.floor.things[i].state == 0 {
            let read = &mut self.home.read;
            let now = match what {
                Says::Room(r) => { read.rows.push(r); row_no(r) }
                Says::Shift(k) => { if read.lines >> k & 1 == 1 { *read = Default::default(); } read.lines |= 1 << k; (OF_SHIFT, k as u8) }
            };
            let t = &mut self.floor.things[i];
            (t.state, t.v) = now;
        }
        self.say(format!("Scratched in the wall: \u{201c}{line}\u{201d}"));
    }
}

/// A visible clue. Asking what it says must not count as reading it. Reuse the words
/// while the same things are present in its room and the reader knows the same rows.
#[derive(Default)]
pub struct Clue {
    checked: Option<u32>, room: Option<Room>, read: Read, state: (u32, i32, u8, u8), line: String,
}
impl Clue {
    pub fn words(&mut self, w: &World, i: usize) -> &str {
        let t = &w.floor.things[i];
        let state = (w.depth, t.n, t.state, t.v);
        let same = self.state == state && self.read == w.home.read;
        if same && self.checked == Some(w.sim.beat) { return &self.line; }
        self.checked = Some(w.sim.beat);
        let room = if t.state == OF_SHIFT { NOTHING } else { w.stuffs_of(t.room) };
        if self.room != Some(room) || !same {
            self.line = w.line_for(t, &room).1;
            self.read.clone_from(&w.home.read);
            self.state = state;
            self.room = Some(room);
        }
        &self.line
    }
}

/// `state` of a writing that has been read: it is one of the old lines, and `v` is which; or, from `OF_ROOM` on, it spoke of its room, and
/// what is over is the first stuff of its row and `v` the second. Both have a byte, so the two do not fit into `v` as one number.
const OF_SHIFT: u8 = 2;
const OF_ROOM: u8 = 3;
/// It spoke of its room, in a save that knew the rows by their places in the table; and what a tape counts for such a one still.
const BY_PLACE: u8 = 1;
const _: () = assert!(Stuff::ALL.len() + OF_ROOM as usize <= 256);
enum Says { Room(Row), Shift(usize) }
/// A row as the thing it is written on keeps it, in `state` and `v`, and back. It goes by the stuffs, so it means the same two whatever
/// else comes into the table.
fn row_no(r: Row) -> (u8, u8) { (OF_ROOM + r.0 as u8, r.1 as u8) }
fn row_at(n: (u8, u8)) -> Option<Row> { Some((*Stuff::ALL.get(n.0.checked_sub(OF_ROOM)? as usize)?, *Stuff::ALL.get(n.1 as usize)?)) }
/// The walls of a floor out of a save from before that. `v` was the place of the row, and after all of those came the stuffs by themselves.
pub(crate) fn reads_places(f: &mut Floor) {
    for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Writing && t.state == BY_PLACE) {
        let n = t.v as usize;
        let was = Pair::placed(n).map(|p| (p.0, p.1)).or_else(|| Stuff::ALL.get(n.checked_sub(PLACED)?).map(|s| (*s, *s)));
        (t.state, t.v) = was.map_or((0, 0), row_no);
    }
}
/// What a tape counts of a thing's `state`: of a wall that it has been read, and not what it spoke of.
pub(crate) fn told(t: &Thing) -> u8 { if t.kind == ThingKind::Writing && t.state >= OF_ROOM { BY_PLACE } else { t.state } }
fn of_row(r: Row, pick: usize) -> Option<String> { MEETINGS.iter().find(|m| (m.0, m.1) == r).map(|m| line(m.0, m.1, m.2, false, pick)).or_else(|| underfoot(r.0, pick)) }

/// What has been read on walls: which of the old lines, a bit for each, and of which rows of the table.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Read { pub lines: u32, pub rows: Vec<Row> }
crate::pack::pack!(Read { lines, rows });
impl Read {
    pub(crate) fn to_text(&self) -> String { [format!("{:x}", self.lines)].into_iter().chain(self.rows.iter().map(|r| format!("{}-{}", word(r.0), word(r.1)))).collect::<Vec<_>>().join(",") }
    /// What makes no sense has not been read.
    pub(crate) fn from_text(s: &str) -> Read {
        let mut all = s.split(',');
        let lines = all.next().and_then(|n| u32::from_str_radix(n, 16).ok()).unwrap_or(0) & ((1 << WRITINGS.len()) - 1);
        let mut rows = vec![];
        for r in all.filter_map(|r| { let (a, b) = r.split_once('-')?; Some((stuff(a)?, stuff(b)?)) }) { if (r.0 == r.1 || Pair(r.0, r.1).how().is_some()) && !rows.contains(&r) { rows.push(r); } }
        Read { lines, rows }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(put: &[(Stuff, fn(&mut Is))]) -> Room { let mut r = NOTHING; for (s, f) in put { f(&mut r[*s as usize]); } r }
    const LOOSE: fn(&mut Is) = |i| i.loose = true;
    const WORN: fn(&mut Is) = |i| i.worn = true;

    /// Every row of the table can be written on a wall, names what it is about, and is short enough to read there.
    #[test]
    fn every_meeting_has_its_line_and_no_line_is_without_one() {
        for (a, b, how) in MEETINGS { for pick in 0..4 { for who in [false, true] {
            let l = line(a, b, how, who, pick).to_lowercase();
            assert!(l.contains(name(a)) || l.contains(name(b)), "{l}");
            assert!(l.len() < LONGEST && l.ends_with('.'), "{} long: {l}", l.len());
            let r = room(&[(a, LOOSE), (b, LOOSE), (Stuff::Ember, LOOSE)]);
            assert!(all(&r, pick).iter().any(|s| s.1 == line(a, b, how, false, pick)), "{a:?} {b:?}");
        } } }
        assert!(all(&NOTHING, 0).is_empty());
        // What only stands about says nothing: neither can get to the other.
        assert!(all(&room(&[(Stuff::Iron, WORN), (Stuff::Stone, WORN)]), 0).is_empty());
    }
    /// What a wall keeps is the two stuffs themselves: nothing about it goes by how long the table is or where a row stands in it.
    #[test]
    fn a_writing_names_the_same_two_after_a_meeting_is_added() {
        assert_eq!((row_no((Stuff::Oil, Stuff::Ember)), row_no((Stuff::Water, Stuff::Water))), ((16, 8), (14, 11)));
        let mut f = World::lab(5).floor;
        let i = f.add_thing(ThingKind::Writing, 6.98, 8.5, 0).id;
        // One read before that says the same as well, by a row and by one stuff alone.
        for (n, r) in Pair::all().take(PLACED).map(|p| (p.0, p.1)).chain(Stuff::ALL.map(|s| (s, s))).enumerate() {
            assert_eq!(row_at(row_no(r)), Some(r));
            (f.things[i].state, f.things[i].v) = (BY_PLACE, n as u8);
            reads_places(&mut f);
            let t = &f.things[i];
            assert_eq!((row_at((t.state, t.v)), told(t)), (Some(r), BY_PLACE), "{n}");
        }
        // Not read yet, or one of the old lines.
        assert_eq!(([0, BY_PLACE, OF_SHIFT].map(|s| row_at((s, 0))), row_at((OF_ROOM, u8::MAX))), ([None; 3], None));
    }
    #[test]
    fn what_eats_iron_is_told_of_whoever_sleeps_in_it() {
        let with = all(&room(&[(Stuff::Bile, LOOSE), (Stuff::Iron, WORN)]), 0);
        assert!(with.len() == 1 && with[0].1.to_lowercase().contains("bile"), "{with:?}");
        let alone = all(&room(&[(Stuff::Bile, LOOSE)]), 0);
        assert!(!alone.iter().any(|l| l.1.contains("iron")), "{alone:?}");
        // A lamp is all that oil needs.
        assert!(all(&room(&[(Stuff::Oil, LOOSE)]), 0)[0].1.contains("lamp oil"));
    }
}
