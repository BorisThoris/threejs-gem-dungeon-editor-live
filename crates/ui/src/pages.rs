//! What the handbook says: a page for every stuff and one for every creature, a sentence for each thing that has been found
//! out and none for what has not. What a stuff does is read off its row and the table of meetings, what a creature is off
//! its blueprint, its anatomy and what it eats, so a page can never say what is not so, and whoever is new has one already.

use crate::handbook::{fact, name, says};
use crate::lessons::{Lesson, wound};
use crate::satchel::heading;
use gem_core::appetite::{APPETITES, Does, Food};
use gem_core::codex::{Done, Makeup, Place, Trait, concerns, makeup};
use gem_core::ether::{figure, parts};
use gem_core::land::Spot;
use gem_core::gods::God;
use gem_core::learn::Learnt;
use gem_core::made::Made;
use gem_core::map::{Biome, MobKind};
use gem_core::nature::Bent;
use gem_core::wounds::Ail;
use gem_matter::{Can, Stuff, Zone, anatomy, bank::{MEETINGS, Pair}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic { Stuff(Stuff), Beast(MobKind), /// Something a blow can leave on the player.
    Ail(Ail), /// A law of the world, by its name.
    God(God) }
#[derive(Default, Debug)]
pub struct Page { pub says: Vec<String>, /// There is something about it that nobody has seen yet.
    pub more: bool }

pub fn beast(k: MobKind) -> String { format!("{k:?}").to_lowercase() }
impl Topic {
    pub fn name(self) -> String { match self { Topic::Stuff(s) => heading(name(s)), Topic::Beast(k) => heading(&beast(k)), Topic::Ail(a) => a.name().into(), Topic::God(g) => g.info().name.into() } }
    pub fn known(self, l: &Learnt) -> bool { match self { Topic::Stuff(s) => l.stuffs.contains(&s), Topic::Beast(k) => l.did(k, Done::Seen), Topic::Ail(a) => l.told(&Lesson::Hurt(a).id()), Topic::God(g) => l.gods.contains(&g) } }
    /// Its name in the records, once it has been looked at.
    pub fn id(self) -> String { match self { Topic::Stuff(s) => format!("page_{}", s.row().name.replace(' ', "_")), Topic::Beast(k) => format!("page_{}", beast(k)), Topic::Ail(a) => format!("page_{}", Lesson::Hurt(a).id()), Topic::God(g) => format!("page_{}", g.info().key) } }
    pub fn page(self, l: &Learnt) -> Page { let mut p = match self { Topic::Stuff(s) => stuff(s, l), Topic::Beast(k) => creature(k, l), Topic::Ail(a) => Page { says: vec![wound(a).into()], more: false }, Topic::God(g) => { let g = g.info(); Page { says: [g.called, g.law, g.shows].map(String::from).to_vec(), more: false } } }; p.says.retain(|s| !s.is_empty()); p }
}
/// "a, b and c".
pub fn list(all: &[String]) -> String { match all.split_last() { Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")), Some((last, _)) => last.clone(), None => String::new() } }
fn stuffs(all: &[Stuff]) -> String { list(&all.iter().map(|s| name(*s).to_string()).collect::<Vec<_>>()) }

fn place(p: Place) -> String {
    match p {
        Place::Made(m) => format!("{} {}", if matches!(m, Made::Overgrown) { "somewhere" } else if m.name().starts_with(['a', 'e', 'i', 'o', 'u']) { "in an" } else { "in a" }, m.name()),
        Place::Bent(b) => match b { Bent::Wet => "where the ground is wet", Bent::Hot => "where the ground is hot", Bent::Ore => "where there is ore", Bent::Ether => "where ether comes up" }.into(),
        Place::Biome(b) => match b { Biome::Timber => "in timbered rooms", Biome::Stone => "in bare stone", Biome::Moss => "under moss", Biome::Cistern => "in the drowned rooms", Biome::Ember => "among embers", Biome::Bone => "among bones" }.into(),
        Place::Above(s) => match s { Spot::Yard => "in the yard", Spot::Gate => "at the gate", Spot::Meadow => "in the meadow", Spot::Wood => "in the wood", Spot::Foothills => "in the foothills", Spot::Lake => "by the lake", Spot::Village => "in the old village", Spot::Marsh => "on the shore", Spot::Cave => "in the cave", Spot::Store => "in the lean-to", Spot::GardenGate => "at the garden gate" }.into(),
    }
}
/// How many places are named before it is only everywhere.
const PLACES: usize = 4;
/// The share of a creature up to which something is a few grains on it, and not what it is made of.
const FEW: f32 = 0.02;

fn stuff(s: Stuff, l: &Learnt) -> Page {
    // The places that say the most about it come first.
    let at: Vec<String> = Place::all().filter(|p| l.found.contains(&(s, *p))).map(place).collect();
    let found = if at.is_empty() { String::new() } else if at.len() > PLACES { format!("Found {}, and elsewhere.", at[..PLACES].join(", ")) } else { format!("Found {}.", list(&at)) };
    let has = |k: MobKind| { let m = made(k, l); (m.of.iter().any(|o| o.0 == s && o.1 > FEW) || m.wears.contains(&s) || m.holds.contains(&s), l.did(k, Done::Struck) && anatomy(figure(k)).bleeds == Some(s)) };
    let who = |of: &dyn Fn((bool, bool)) -> bool| list(&l.beasts.iter().filter(|b| b.1 == Done::Seen && of(has(b.0))).map(|b| format!("the {}", beast(b.0))).collect::<Vec<_>>());
    let (on, runs) = (who(&|h| h.0), who(&|h| h.1));
    let whose = [if on.is_empty() || on == runs { String::new() } else { format!("Seen on {on}.") }, if runs.is_empty() { runs } else { format!("It runs in {runs}.") }];

    let mut does: Vec<String> = says(s).into_iter().filter(|t| l.knows(s, t.0)).map(|t| t.1).collect();
    let mut more = Trait::ALL.into_iter().any(|t| t.shows(s) && !l.knows(s, t));
    let mut others: Vec<(&str, String)> = vec![];
    let mut its: Vec<(Vec<String>, String)> = vec![];
    for (a, b, _) in MEETINGS.iter().filter(|m| concerns(s, m)) { let i = Pair(*a, *b); if !l.met.contains(&(*a, *b)) { more = true; } else if s == *a { its.push((fact(i).split(name(*b)).map(String::from).collect(), name(*b).into())); } else if s == *b { others.push((name(*a), fact(i)[name(*a).len()..].into())); } else { does.push(heading(&format!("{} leaves it on {}.", name(*a), name(*b)))); } }
    // What it does with several alike is one sentence, if that names them once.
    while let Some((how, _)) = its.first().cloned() {
        let to: Vec<String> = its.iter().filter(|i| i.0 == how).map(|i| i.1.clone()).collect();
        its.retain(|i| i.0 != how);
        if how.len() == 2 { does.push(how.join(&list(&to))); } else { does.extend(to.iter().map(|b| how.join(b))); }
    }
    // What is true of several is said of one, and then who else.
    while let Some((who, what)) = others.first().cloned() {
        let too: Vec<String> = others.iter().skip(1).filter(|o| o.1 == what).map(|o| o.0.into()).collect();
        others.retain(|o| o.1 != what);
        does.push(format!("{}{what}", heading(who)));
        if !too.is_empty() { does.push(format!("So {} {}.", if too.len() > 1 { "do" } else { "does" }, list(&too))); }
    }
    // What was tried with it for nothing.
    let mut still: Vec<String> = l.still.iter().filter_map(|(a, b)| if *a == s { Some(*b) } else if *b == s { Some(*a) } else { None }).map(|o| name(o).into()).collect();
    if still.len() > PLACES { still.truncate(PLACES); still.push("others".into()); }
    if !still.is_empty() { does.push(format!("Leaves {} alone.", list(&still))); }
    let wants = |how: Does| list(&APPETITES.iter().filter(|a| a.does == how && of(a.food) == Some(s) && l.ate.contains(&(a.who, a.food))).map(|a| format!("the {}", beast(a.who))).fold(vec![], |mut v, w| { if !v.contains(&w) { v.push(w); } v }));
    let eaten = [(Does::Eats, "is after it"), (Does::Carries, "carries it off")].map(|(how, what)| { let w = wants(how); if w.is_empty() { w } else { heading_the(&format!("{w} {}.", if w.contains(" and ") { what.replace("is ", "are ").replace("carries", "carry") } else { what.into() })) } });
    Page { says: vec![together(&[found, together(&whose)]), does.join(" "), together(&eaten)], more }
}
fn together(all: &[String]) -> String { all.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ") }
fn heading_the(s: &str) -> String { format!("T{}", &s[1..]) }
fn of(f: Food) -> Option<Stuff> { match f { Food::Lying(s) | Food::Pooled(s) | Food::Growing(s) => Some(s), Food::Beast(_) => None } }

/// Off its blueprint, which never changes: worked out the first time anybody asks.
fn made(k: MobKind, l: &Learnt) -> &'static Makeup {
    use std::sync::OnceLock;
    const N: usize = gem_core::tries::MOBS.len();
    static ALL: [[OnceLock<Makeup>; 2]; N] = [const { [const { OnceLock::new() }; 2] }; N];
    let clad = l.did(k, Done::Clad);
    ALL[gem_core::tries::listed(k)][clad as usize].get_or_init(|| makeup(k, clad))
}
/// What it does with something, and what is the matter with it when that is gone.
pub fn does(c: Can) -> (&'static str, &'static str) {
    match c {
        Can::See => ("sees", "is blind"), Can::Walk => ("walks", "has to crawl"), Can::Grip => ("holds", "can hold nothing"),
        Can::Strike => ("strikes", "has nothing to strike with"), Can::Fly => ("flies", "comes down"), Can::Claw => ("claws", "can only ram you"), Can::Talk => ("talks", "says no more"),
    }
}
fn limbs(of: &[Zone], can: Can) -> &'static str {
    match of { [Zone::Head] => "head", [Zone::LegL, Zone::LegR] => "legs", [Zone::ArmR] => "right arm", [Zone::ArmL] => "left arm", [Zone::Held] => "weapon", [Zone::ArmL, Zone::ArmR] => if can == Can::Fly { "wings" } else { "arms" }, [Zone::Torso] => "body", [Zone::Heart] => "heart", _ => "limbs" }
}

fn creature(k: MobKind, l: &Learnt) -> Page {
    let (m, a) = (made(k, l), anatomy(figure(k)));
    let of: Vec<Stuff> = m.of.iter().filter(|o| o.1 > FEW).map(|o| o.0).collect();
    let mut looks = vec![format!("Made of {}.", stuffs(&of))];
    if l.did(k, Done::Clad) { looks.push(format!("Some still wear {}.", stuffs(&m.wears))); } else if !m.wears.is_empty() { looks.push(format!("It wears {}.", stuffs(&m.wears))); }
    if !m.holds.is_empty() { looks.push(format!("What it holds is {}.", stuffs(&m.holds))); }
    let mut inside = vec![];
    if l.did(k, Done::Struck) && parts(k) { inside.push(match a.bleeds { _ if a.drinks => "It is made of whatever it crossed last, and that runs in it.".into(), Some(s) => format!("What runs in it is {}.", name(s)), None => "Nothing runs in it.".into() }); }
    if l.did(k, Done::Struck) && a.hard { inside.push("It is as hard inside as out.".into()); }
    if l.did(k, Done::Cut) {
        if let Some(s) = a.mends { inside.push(format!("It mends itself with loose {}.", name(s))); }
        if let Some(s) = a.bleeds.filter(|_| a.runs_on > 0.) { inside.push(format!("It slows as the {} runs out of it.", name(s))); }
    }
    if l.did(k, Done::Killed) {
        let (s, n) = m.of[0];
        inside.push(match (n * 10.).round() as i32 { 10 => format!("Nearly all of it is {}.", name(s)), n => format!("{n} parts in 10 are {}.", name(s)) });
        if m.worth >= 0.5 { inside.push(format!("There is {} ether in it.", m.worth.round())); }
    }
    let lost = |c: Can| l.lost.contains(&(k, c));
    let can: Vec<String> = a.organs.iter().filter(|o| lost(o.can)).map(|o| format!("Without its {} it {}.", limbs(o.of, o.can), does(o.can).1)).collect();
    let mut eats = vec![];
    for (how, what) in [(Does::Eats, "It eats"), (Does::Hunts, "It hunts"), (Does::Carries, "It carries off")] {
        let mut on: Vec<String> = vec![];
        for r in APPETITES.iter().filter(|r| r.who == k && r.does == how && l.ate.contains(&(k, r.food))) { let n = match r.food { Food::Beast(b) => format!("the {}", beast(b)), f => of_food(f) }; if !on.contains(&n) { on.push(n); } }
        if !on.is_empty() { eats.push(format!("{what} {}.", list(&on))); }
    }
    for r in APPETITES.iter().filter(|r| r.food == Food::Beast(k) && l.ate.contains(&(r.who, r.food))) { eats.push(format!("The {} hunts it.", beast(r.who))); }
    let more = parts(k) && (!l.did(k, Done::Struck) || !l.did(k, Done::Killed) || a.organs.iter().any(|o| !lost(o.can))) || APPETITES.iter().any(|r| (r.who == k || r.food == Food::Beast(k)) && !l.ate.contains(&(r.who, r.food)));
    Page { says: vec![looks.join(" "), inside.join(" "), can.join(" "), eats.join(" ")], more }
}
fn of_food(f: Food) -> String { of(f).map_or(String::new(), |s| name(s).into()) }

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::tries::MOBS;
    fn text(t: Topic, l: &Learnt) -> String { t.page(l).says.join(" ") }

    /// One thing after another, in the order of the bank: each brings its own words, and no others.
    #[test]
    fn a_page_says_what_was_found_out_and_owns_up_to_the_rest() {
        for s in Stuff::ALL {
            let t = Topic::Stuff(s);
            let mut l = Learnt { stuffs: vec![s], ..Default::default() };
            let all: Vec<(Trait, String)> = says(s);
            assert!(text(t, &l).is_empty() && t.page(&l).more, "{s:?} gives itself away: {}", text(t, &l));
            for k in Trait::ALL {
                assert_eq!(k.of(s), all.iter().any(|a| a.0 == k), "{s:?} {k:?}: a row and its words are at odds");
                for (_, w) in all.iter().filter(|a| a.0 == k) { assert!(!text(t, &l).contains(w.as_str()), "{s:?}: {w}"); }
                if k.of(s) { l.did.push((s, k)); }
                for (_, w) in all.iter().filter(|a| a.0 == k) { assert!(text(t, &l).contains(w.as_str()), "{s:?}: {w}"); }
            }
            for (a, b, _) in MEETINGS.iter().filter(|m| concerns(s, m)) {
                let i = Pair(*a, *b);
                let fact = |i| if s == *a || s == *b { fact(i) } else { format!("leaves it on {}.", name(*b)) };
                // Or it is one of several in one sentence, or one of those it is true of as well.
                let whole = fact(i);
                let how: Vec<&str> = whole.split(name(*b)).collect();
                let among = |w: &str| s == *a && how.len() == 2 && w.strip_prefix(how[0]).and_then(|w| w.strip_suffix(how[1].trim_end_matches('.')))
                    .is_some_and(|all| all.split(", ").flat_map(|w| w.split(" and ")).any(|w| w == name(*b)));
                let said = |l: &Learnt| text(t, l).contains(&fact(i)) || text(t, l).trim_end_matches('.').split(". ").any(among) || text(t, l).split(". ").any(|w| w.starts_with("So do") && w.contains(name(*a)));
                assert!(t.page(&l).more && !said(&l), "{s:?} gives it away");
                l.met.push((*a, *b));
                assert!(said(&l), "{s:?}: {}", text(t, &l));
            }
            println!("{s:?}: {}", text(t, &l));
            assert!(!t.page(&l).more && !text(t, &l).is_empty(), "{s:?}: {}", text(t, &l));
        }
    }

    /// What was tried for nothing stands on both pages.
    #[test]
    fn two_that_leave_each_other_alone_say_so() {
        let l = Learnt { stuffs: Stuff::ALL.to_vec(), still: vec![(Stuff::Bone, Stuff::Bile), (Stuff::Stone, Stuff::Bile)], ..Default::default() };
        assert!(text(Topic::Stuff(Stuff::Bile), &l).ends_with("Leaves bone and stone alone.") && text(Topic::Stuff(Stuff::Bone), &l).ends_with("Leaves bile alone."));
    }

    #[test]
    fn a_creature_fills_in_as_it_is_met() {
        for k in MOBS.into_iter().filter(|k| gem_core::codex::has_page(*k)) {
            let t = Topic::Beast(k);
            let mut l = Learnt::default();
            assert!(!t.known(&l));
            l.beasts.push((k, Done::Seen));
            let first = text(t, &l);
            assert!(t.known(&l) && first.starts_with("Made of ") && !first.contains("Without") && !first.contains("ether in it"), "{k:?}: {first}");
            let all = Learnt::everything();
            let (page, last) = (t.page(&all), text(t, &all));
            println!("{k:?}: {last}");
            assert!(!page.more && last.len() >= first.len(), "{k:?}: {last}");
            assert_eq!(last.matches("Without").count(), anatomy(figure(k)).organs.len());
            for r in APPETITES.iter().filter(|r| r.who == k) { assert!(last.contains(&match r.food { Food::Beast(b) => beast(b), f => of_food(f) }), "{r:?}: {last}"); }
        }
        // Not the same words for all of them.
        let all = Learnt::everything();
        let who: Vec<_> = MOBS.into_iter().filter(|k| gem_core::codex::has_page(*k)).collect();
        for (i, a) in who.iter().enumerate() { for b in &who[..i] { assert_ne!(text(Topic::Beast(*a), &all), text(Topic::Beast(*b), &all), "{a:?} {b:?}"); } }
    }

    #[test]
    fn every_page_has_a_name_that_a_save_can_hold() {
        let all: Vec<String> = Stuff::ALL.map(Topic::Stuff).into_iter().chain(MOBS.map(Topic::Beast)).chain(Ail::ALL.map(Topic::Ail)).map(Topic::id).collect();
        for (i, a) in all.iter().enumerate() { assert!(a.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{a}"); assert!(!all[..i].contains(a), "{a} twice"); }
    }
}
