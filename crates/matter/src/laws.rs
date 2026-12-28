//! Why two stuffs do anything at all where they meet. A law asks the rows of both (the bank, `goes`, `breaks`, `damp`, `kin`) and never
//! which stuffs they are, so whatever has a row has its meetings. They give every row of `MEETINGS`, and the pairs in `LATE` besides.
//! The rules of the game read `MEETINGS`; `tests/laws.rs` holds the two together.
//!
//! The questions a rule asks of one stuff alone, whether it burns, cracks, floats or eats metal, are here as well, each in one place.

use crate::Stuff;
use crate::bank::{Meet, meet};
use crate::breaks::Breaks;
use Stuff::*;

/// In the order they are asked: the first that has an answer has the word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Law { Set, Kindle, Melt, Douse, Smother, Slake, Sour, Dissolve, Cure, Ail, Feed, Float, Foul, Shock, Toughen }
impl Law {
    pub const ALL: [Law; 15] = { use Law::*; [Set, Kindle, Melt, Douse, Smother, Slake, Sour, Dissolve, Cure, Ail, Feed, Float, Foul, Shock, Toughen] };
    /// The reason, as a sentence that is true of any two it speaks for.
    pub const fn says(self) -> &'static str {
        match self {
            Law::Set => "What is molten goes hard where something wet, or something that melts, robs it of its heat.",
            Law::Kindle => "What burns takes fire from whatever is as hot as one, and all at once if it is a gas.",
            Law::Melt => "What melts does so beside anything hotter than that.",
            Law::Douse => "What is as wet as water puts out an open fire.",
            Law::Smother => "What lies in heaps and does not burn keeps the air from an open fire.",
            Law::Slake => "What was burnt dry takes up water, grows hot by it and goes hard.",
            Law::Sour => "What is sour eats what takes the sourness out of it, metal that rusts, and what is soft and grows.",
            Law::Dissolve => "A metal that runs takes into itself one that melts easily.",
            Law::Cure => "What heals and what poisons undo each other.",
            Law::Ail => "What can be ill sickens of poison and mends of balm.",
            Law::Feed => "What grows takes hold where it finds what it lives on: clean water, or the dead.",
            Law::Float => "Of two that run and do not mix, the lighter lies on the heavier.",
            Law::Foul => "Of two that mix, the worse goes through the better and spoils it.",
            Law::Shock => "What is hot and cannot give cracks or goes brittle in what cools it at once.",
            Law::Toughen => "Hot metal that cools slowly, in fat, comes out tough.",
        }
    }
}

/// How hot an open fire is, and what slag is when it comes, in degrees.
const FIRE: f32 = Ember.written().warmth.comes;
const MOLTEN: f32 = Slag.written().warmth.comes;
/// From here on it is as wet as water to a fire, and from there on it cools what is hot all at once: `Goes::quenches`.
const WET: f32 = 0.5;
const SUDDEN: f32 = 1.;
/// How much what rots spoils water, where poison or the sourest there is does by 1.
const STALE: f32 = 0.5;

const fn hot(s: Stuff) -> bool { s.goes().sears }
const fn runs(s: Stuff) -> bool { s.goes().runs > 0. }
const fn molten(s: Stuff) -> bool { hot(s) && runs(s) }
/// Open fire: hot, and nothing one could cool.
const fn alight(s: Stuff) -> bool { hot(s) && !runs(s) }
const fn airs(s: Stuff) -> bool { match &s.written().airs { Some(a) => a.fuel > 0., None => false } }
const fn burns(s: Stuff) -> bool { s.written().tinder > 0. || airs(s) }
/// It burns, and is never anything but air.
const fn gas(s: Stuff) -> bool { airs(s) && s.written().flow.is_none() && s.written().grows.is_none() }
const fn melts(s: Stuff) -> Option<f32> { match s.written().warmth.melts { Some((at, _)) => Some(at), None => s.kin().melts } }
/// What runs cold is one of three, and only within one of them does anything go through anything.
enum Runs { Mixes, Fat, Metal }
const fn kind(s: Stuff) -> Option<Runs> { if !runs(s) || hot(s) { None } else if s.goes().metal { Some(Runs::Metal) } else if s.kin().mixes { Some(Runs::Mixes) } else { Some(Runs::Fat) } }
const fn mixes(s: Stuff) -> bool { matches!(kind(s), Some(Runs::Mixes)) }
const fn fat(s: Stuff) -> bool { matches!(kind(s), Some(Runs::Fat)) }
const fn wet(s: Stuff) -> bool { mixes(s) && s.goes().quenches >= WET }
const fn weighs(s: Stuff) -> f32 { match s.kin().density { Some(d) => d, None => s.weighs() } }
/// How bad it is to have in the water, 0 for what is clean.
const fn spoils(s: Stuff) -> f32 { let k = s.kin(); k.sour.abs() + if k.life < 0. { -k.life } else { 0. } + if k.rots { STALE } else { 0. } }
/// It holds heat, and is still whole and hard when it is as hot as a fire.
const fn glows(s: Stuff) -> bool { s.written().warmth.takes > 0. && !runs(s) && s.goes().rests.is_none() && match melts(s) { Some(at) => at > FIRE, None => true } }

/// What `a` does with `b` by that law alone.
const fn does(law: Law, a: Stuff, b: Stuff) -> Option<Meet> {
    let (p, q) = (a.kin(), b.kin());
    match law {
        Law::Set => if molten(a) && (wet(b) || b.written().warmth.melts.is_some()) && let Some(into) = p.sets { return Some(Meet::Set(into)); },
        Law::Kindle => if hot(b) && !hot(a) && burns(a) { return Some(if gas(a) { Meet::Flash } else { Meet::Light }); },
        // Only the bank says what it is then.
        Law::Melt => if hot(b) && !hot(a) && let Some((at, _)) = a.written().warmth.melts && at < b.written().warmth.comes { return Some(Meet::Melt); },
        Law::Douse => if alight(b) && wet(a) { return Some(Meet::Quench); },
        Law::Smother => if alight(b) && a.goes().rests.is_some() { return Some(Meet::Smother); },
        Law::Slake => if !hot(a) && wet(b) && let Some(into) = p.sets { return Some(Meet::Slake(into)); },
        Law::Sour => if p.sour > 0. && (q.sour < 0. || q.yields) { return Some(Meet::Eat); },
        Law::Dissolve => if matches!(kind(a), Some(Runs::Metal)) && b.goes().metal && !runs(b) && let Some(at) = melts(b) && at < MOLTEN { return Some(Meet::Eat); },
        Law::Cure => if p.life > 0. && q.life < 0. { return Some(Meet::Cure); },
        Law::Ail => if p.life != 0. && q.heals { return Some(if p.life > 0. { Meet::Mend } else { Meet::Sicken }); },
        // What it drinks says which of the two it lives on.
        Law::Feed => if a.written().grows.is_some() && let Some(food) = a.soaks().feeds && if food.kin().rots { q.rots } else { wet(b) && spoils(b) == 0. } { return Some(Meet::Feed); },
        Law::Float => if let (Some(i), Some(j)) = (kind(a), kind(b)) && i as u8 != j as u8 && weighs(a) < weighs(b) { return Some(Meet::Float); },
        Law::Foul => if mixes(a) && mixes(b) && spoils(a) > spoils(b) { return Some(Meet::Foul); },
        Law::Shock => if glows(a) && (a.goes().metal || matches!(a.breaks(), Breaks::Blocks | Breaks::Shatters)) && mixes(b) && b.goes().quenches >= SUDDEN { return Some(Meet::Temper); },
        Law::Toughen => if glows(a) && a.goes().metal && fat(b) && b.goes().quenches > 0. { return Some(Meet::Toughen); },
    }
    None
}
const fn spoken(a: Stuff, b: Stuff) -> Option<(Law, Meet, bool)> {
    let mut i = 0;
    while i < Law::ALL.len() {
        let law = Law::ALL[i];
        if let Some(m) = does(law, a, b) { return Some((law, m, true)); }
        if let Some(m) = does(law, b, a) { return Some((law, m, false)); }
        i += 1;
    }
    None
}
/// What the laws have two stuffs do where they touch, and whether `a` is the one that does it: as `bank::meet` answers.
pub const fn law(a: Stuff, b: Stuff) -> Option<(Meet, bool)> { match spoken(a, b) { Some((_, m, first)) => Some((m, first)), None => None } }
/// Which law that is.
pub const fn why(a: Stuff, b: Stuff) -> Option<Law> { match spoken(a, b) { Some((law, ..)) => Some(law), None => None } }
/// What of it is so in the game: the law, but for the pairs in `LATE`.
pub const fn now(a: Stuff, b: Stuff) -> Option<(Meet, bool)> {
    let mut i = 0;
    while i < LATE.len() {
        let (p, q) = (LATE[i].0 as u8, LATE[i].1 as u8);
        if p == a as u8 && q == b as u8 || p == b as u8 && q == a as u8 { return None; }
        i += 1;
    }
    law(a, b)
}

// What one stuff does with fire, water or iron. A rule that knows both stuffs asks `meet`; one that knows only the one asks here. The
// answer is that of `meet`, with whatever the lab is trying in it. The laws say more than that, `LATE`, so they are not asked.

/// Whether an open fire lights it. What goes off all at once is not meant.
pub fn lights(s: Stuff) -> bool { meet(s, Ember) == Some((Meet::Light, true)) }
/// Whether fire goes out in it.
pub fn douses(s: Stuff) -> bool { meet(s, Ember) == Some((Meet::Quench, true)) }
/// Whether fire goes out under it.
pub fn smothers(s: Stuff) -> bool { meet(s, Ember) == Some((Meet::Smother, true)) }
/// Whether it cannot bear to be cooled all at once, as water does it: it cracks, or goes brittle.
pub fn cracks_in(s: Stuff) -> bool { meet(s, Water) == Some((Meet::Temper, true)) }
/// Whether it goes all through water, and is gone in enough of it. Of water itself it says no.
pub fn mixes_with_water(s: Stuff) -> bool { meet(s, Water) == Some((Meet::Foul, true)) }
/// Whether it lies on top of water.
pub fn floats_on(s: Stuff) -> bool { meet(s, Water) == Some((Meet::Float, true)) }
/// Whether it grows where there is clean water.
pub fn lives_on_water(s: Stuff) -> bool { meet(s, Water) == Some((Meet::Feed, true)) }
/// Whether it eats metal that rusts.
pub fn eats_metal(s: Stuff) -> bool { meet(s, Iron) == Some((Meet::Eat, true)) }

/// What the laws say and the bank does not, the one that does it first. Each would change what happens in a run, so none of it is so
/// until somebody has seen it played.
pub const LATE: &[(Stuff, Stuff)] = &[
    // What a fire lights, and slag.
    (Bone, Ember), (Bone, Slag), (Flesh, Ember), (Flesh, Slag), (Cloth, Ember), (Cloth, Slag), (Wood, Ember), (Wood, Slag),
    (Leaf, Ember), (Glimmer, Ember), (Bark, Ember), (Petal, Ember), (Oil, Slag), (Tallow, Slag), (Creeper, Slag), (Fungus, Slag),
    (Leaf, Slag), (Venom, Slag), (Damp, Slag), (Glimmer, Slag), (Bark, Slag), (Sap, Slag), (Coal, Slag), (Petal, Slag),
    // What puts a fire out, and what sets slag and slakes lime.
    (Blood, Ember), (Bile, Ember), (Limestone, Ember), (Slag, Bile), (Quicklime, Bile),
    // What bile eats.
    (Bile, Wilful), (Bile, Lime),
    // What lies on what, and what fouls it.
    (Tallow, Blood), (Bile, Blood), (Blood, Balm), (Oil, Bile), (Oil, Venom), (Oil, Balm), (Tallow, Bile), (Tallow, Venom),
    (Tallow, Balm), (Bile, Balm), (Bile, Quicksilver), (Venom, Quicksilver), (Balm, Quicksilver), (Sap, Quicksilver),
    // Hot things in a bath.
    (Gold, Water), (Gold, Oil), (Gold, Tallow), (Gem, Water), (Wilful, Water), (Lode, Water), (Brick, Water), (Lime, Water),
    (Flint, Water), (Sandstone, Water), (Slate, Water), (Granite, Water), (Fireglass, Water), (Wilful, Oil), (Wilful, Tallow),
];
