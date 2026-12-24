//! What the old shift wrote on a wall, when the room it is in has something to say for itself. What lies there, what stands
//! there and who sleeps there is looked up in the table of meetings, and a line is made of a row that would come true in that
//! very room. Nothing here knows a room by its name, and what is said is so because the bank says it. Where nothing in a room
//! can do anything to anything, the old lines stand.

use crate::craft::capital;
use crate::data::WRITINGS;
use crate::ether::figure;
use crate::map::*;
use crate::state::*;
use crate::tuning::scrawl::*;
use gem_matter::bank::{MEETINGS, carries, slick};
use gem_matter::{Figure, Meet, Stuff, plan};

/// Who or what a stuff belongs to, in one room: it lies loose or runs, it is what a thing is made of, or it is on somebody.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Is { loose: bool, stands: bool, worn: bool }
type Room = [Is; Stuff::ALL.len()];
const NOTHING: Room = [Is { loose: false, stands: false, worn: false }; Stuff::ALL.len()];

/// The stuffs a figure has enough of to matter, with or without what it wears.
fn mostly(f: Figure, clad: bool) -> impl Iterator<Item = Stuff> {
    let p = plan(f);
    let mut n = [0usize; Stuff::ALL.len()];
    for s in p.slots.iter().filter(|s| clad || !s.worn) { n[s.stuff as usize] += 1; }
    let least = (p.slots.len() as f32 * MATTERS) as usize;
    Stuff::ALL.into_iter().filter(move |s| n[*s as usize] > least)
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
fn underfoot(s: Stuff, pick: usize) -> Option<String> {
    let mut all = vec![];
    if carries(s) { all.push(format!("Do not stand in the {} when the blue shot goes off. Stand him in it.", name(s))); }
    if slick(s) { all.push(format!("Walk on the {}. The one who runs on it is the one who is caught.", name(s))); }
    (!all.is_empty()).then(|| all.swap_remove(pick % all.len()))
}
/// Everything that could be said of a room, those that need nobody's help first.
fn all(room: &Room, pick: usize) -> Vec<String> {
    let is = |s: Stuff| room[s as usize];
    let there = |s: Stuff| is(s) != Is::default();
    let hot = there(Stuff::Ember) || there(Stuff::Slag);
    let mut out = vec![];
    for (a, b, how) in MEETINGS {
        // One of the two has to be able to get to the other, and what is only brittle after heat needs heat.
        if !there(a) || !there(b) || !(is(a).loose || is(b).loose) || how == Meet::Temper && !hot { continue; }
        out.push(line(a, b, how, is(b).worn && !is(b).loose && !is(b).stands, pick));
    }
    if !out.is_empty() { return out; }
    // Whoever reads it has a lamp.
    for (a, b, how) in MEETINGS { if how == Meet::Light && b == Stuff::Ember && is(a).loose { out.push(line(a, b, how, false, pick)); } }
    out.extend(Stuff::ALL.into_iter().filter(|s| is(*s).loose).filter_map(|s| underfoot(s, pick)));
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
    /// What the wall in a room says, as the room is now. `n` is the number of the writing.
    pub fn scrawl(&self, room: usize, n: usize) -> String {
        let said = all(&self.stuffs_of(room), n / 3);
        if said.is_empty() { WRITINGS[n % WRITINGS.len()].into() } else { said[n % said.len()].clone() }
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
            assert!(all(&r, pick).iter().any(|s| *s == line(a, b, how, false, pick)), "{a:?} {b:?}");
        } } }
        assert!(all(&NOTHING, 0).is_empty());
        // What only stands about says nothing: neither can get to the other.
        assert!(all(&room(&[(Stuff::Iron, WORN), (Stuff::Stone, WORN)]), 0).is_empty());
    }
    #[test]
    fn what_eats_iron_is_told_of_whoever_sleeps_in_it() {
        let with = all(&room(&[(Stuff::Bile, LOOSE), (Stuff::Iron, WORN)]), 0);
        assert!(with.len() == 1 && with[0].contains("bile") && with[0].contains("iron") || with[0].contains("Bile"), "{with:?}");
        let alone = all(&room(&[(Stuff::Bile, LOOSE)]), 0);
        assert!(!alone.iter().any(|l| l.contains("iron")), "{alone:?}");
        // A lamp is all that oil needs.
        assert!(all(&room(&[(Stuff::Oil, LOOSE)]), 0)[0].contains("lamp oil"));
    }
}
