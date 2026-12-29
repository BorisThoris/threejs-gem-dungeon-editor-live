//! What two stuffs do where they meet, worked out from what each of them is, beside what `MEETINGS` says by hand. No law here
//! names a stuff. `elements` prints how they compare, `elements pairs` every pair, and `elements json` the table of the stuffs.
use gem_matter::bank::{AIR, MEETINGS, Meet, SEARING, degrees, meet, name};
use gem_matter::{Stuff, breaks::Breaks};

/// What the bank does not say of a stuff yet. All else a law asks is in its row.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Nature {
    /// 1 is sour, as bile is. Less than nothing is what sourness is spent on: chalk and burnt lime.
    sour: f32,
    /// How readily it gives itself up to what is sour, 0 to 1. Gold does not.
    yields: f32,
    /// What it mixes with: 1 with water, 0 with oil, -1 with metals. None: it does not run, and mixes with nothing.
    kin: Option<f32>,
    /// What it weighs beside others that run, where the bank has them all alike. None: as the bank says.
    dense: Option<f32>,
    /// What it does to a living body, from -1, which sickens, to 1, which mends.
    life: f32,
    /// How hard it draws water to itself, 0 to 1.
    thirst: f32,
    /// It was alive: 1 is dead or drawn from something dead, and rots.
    rots: f32,
    /// What it lives on, if it grows.
    lives_on: Lives,
    /// What it is once it has been set by water, or has drunk its fill.
    sets: Option<Stuff>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lives { No, Water, Dead }
const PLAIN: Nature = Nature { sour: 0., yields: 0., kin: None, dense: None, life: 0., thirst: 0., rots: 0., lives_on: Lives::No, sets: None };

fn nature(s: Stuff) -> Nature {
    use Stuff::*;
    match s {
        Water => Nature { kin: Some(1.), ..PLAIN },
        Blood => Nature { kin: Some(1.), rots: 1., ..PLAIN },
        Bile => Nature { kin: Some(1.), sour: 1., ..PLAIN },
        Venom => Nature { kin: Some(1.), life: -1., ..PLAIN },
        Balm => Nature { kin: Some(1.), life: 1., ..PLAIN },
        Oil => Nature { kin: Some(0.), dense: Some(0.33), ..PLAIN },
        Tallow => Nature { kin: Some(0.), dense: Some(0.35), rots: 1., ..PLAIN },
        Sap => Nature { kin: Some(0.), ..PLAIN },
        Quicksilver => Nature { kin: Some(-1.), ..PLAIN },
        Slag => Nature { sets: Some(Stone), ..PLAIN },
        Flesh | Bone | Wood => Nature { rots: 1., ..PLAIN },
        Creeper => Nature { yields: 1., lives_on: Lives::Water, ..PLAIN },
        Fungus => Nature { yields: 1., lives_on: Lives::Dead, ..PLAIN },
        Iron | Wilful => Nature { yields: 1., ..PLAIN },
        Limestone | Lime => Nature { sour: -0.5, yields: 1., ..PLAIN },
        Quicklime => Nature { sour: -1., yields: 1., thirst: 1., sets: Some(Lime), ..PLAIN },
        _ => PLAIN,
    }
}

/// A stuff as the laws see it: what the bank has of it, and its nature.
#[derive(Clone, Copy, Debug)]
struct Is { of: Stuff, hot: bool, molten: bool, fuel: f32, gas: bool, melts: bool, frozen: bool, wets: f32, runs: bool, heaps: bool, metal: bool, soft: bool, brittle: bool, keeps_heat: bool, weighs: f32, n: Nature }
fn is(s: Stuff) -> Is {
    let (r, g) = (s.row(), s.goes());
    let hot = r.warmth.comes >= degrees(SEARING);
    let lies = r.flow.map_or(0., |f| f.fuel).max(r.grows.map_or(0., |f| f.fuel));
    let air = r.airs.map_or(0., |a| a.fuel);
    Is { of: s, hot, molten: hot && g.runs > 0., fuel: if lies > 0. { lies } else if air > 0. { air } else { r.tinder }, gas: lies == 0. && air > 0., melts: r.warmth.melts.is_some(), frozen: r.warmth.melts.is_some_and(|m| m.0 <= AIR),
        wets: g.quenches, runs: g.runs > 0., heaps: g.rests.is_some(), metal: g.metal, soft: s == Stuff::Flesh, brittle: matches!(s.breaks(), Breaks::Blocks | Breaks::Shatters), keeps_heat: r.warmth.takes > 0.,
        weighs: nature(s).dense.unwrap_or(s.weighs()), n: nature(s) }
}

/// What the first of the two does with the second by the law of that number, and None if it does nothing by it. The lower number comes first.
fn law(n: usize, a: &Is, b: &Is) -> Option<(Meet, &'static str)> {
    let watery = |i: &Is| i.n.kin == Some(1.) && i.wets >= 0.5;
    // Heat first.
    if n == 0 && a.molten && (watery(b) || b.frozen) && let Some(s) = a.n.sets { return Some((Meet::Set(s), "molten, and robbed of its heat by what is wet")); }
    if n == 1 && b.hot && !a.hot && a.fuel > 0. { return Some((if a.gas { Meet::Flash } else { Meet::Light }, "it burns, and that is hot enough")); }
    if n == 2 && b.hot && !a.hot && a.melts { return Some((Meet::Melt, "it melts, and that is hot enough")); }
    if n == 3 && b.hot && !b.molten && watery(a) { return Some((Meet::Quench, "it takes the heat out of a fire")); }
    if n == 4 && b.hot && !b.molten && a.heaps { return Some((Meet::Smother, "a heap that does not burn keeps the air off")); }
    // What each is made of.
    if n == 5 && a.n.thirst > 0. && watery(b) && let Some(s) = a.n.sets { return Some((Meet::Slake(s), "it draws the water into itself, and grows hot")); }
    if n == 6 && a.n.sour > 0. && b.n.yields > 0. { return Some((Meet::Eat, "it is sour, and that gives way to what is sour")); }
    if n == 7 && a.n.kin == Some(-1.) && b.metal && b.n.yields == 0. && !b.runs { return Some((Meet::Eat, "a metal that runs takes a soft one into itself")); }
    if n == 8 && a.n.life > 0. && b.n.life < 0. { return Some((Meet::Cure, "one mends as much as the other harms")); }
    if n == 9 && a.n.life != 0. && b.soft { return Some((if a.n.life > 0. { Meet::Mend } else { Meet::Sicken }, "it gets into what lives")); }
    if n == 10 && (a.n.lives_on == Lives::Water && watery(b) && b.n.sour == 0. && b.n.rots == 0. || a.n.lives_on == Lives::Dead && b.n.rots > 0.) { return Some((Meet::Feed, "that is what it lives on")); }
    // Two that run: alike they mix, and unlike the lighter lies on top.
    if n == 11 && let (Some(p), Some(q)) = (a.n.kin, b.n.kin) {
        if p != q { return (a.weighs < b.weighs).then_some((Meet::Float, "they do not mix, and it is the lighter")); }
        let spoils = |i: &Is| i.n.sour.abs() + (-i.n.life).max(0.) + i.n.rots * 0.5;
        if p == 1. && spoils(a) > spoils(b) { return Some((Meet::Foul, "they mix, and it is the worse of the two")); }
    }
    // A hot thing in a bath.
    if n == 12 && a.keeps_heat && !a.runs && !a.heaps && !a.melts {
        if watery(b) && (a.metal && a.n.yields > 0. || a.brittle) { return Some((Meet::Temper, "it holds heat, and what is wet takes it at once")); }
        if b.n.kin == Some(0.) && b.wets > 0. && a.metal && a.n.yields > 0. { return Some((Meet::Toughen, "it holds heat, and that takes it slowly")); }
    }
    None
}
const LAWS: usize = 13;
fn worked(a: &Is, b: &Is) -> Option<(Meet, bool, &'static str)> {
    (0..LAWS).find_map(|n| law(n, a, b).map(|(m, w)| (m, true, w)).or_else(|| law(n, b, a).map(|(m, w)| (m, false, w))))
}

/// How many rows of the table the laws give back as they stand.
pub fn agree() -> usize { MEETINGS.iter().filter(|(a, b, m)| worked(&is(*a), &is(*b)).is_some_and(|(n, first, _)| (n, first) == (*m, true))).count() }
/// What the laws say of any two stuffs that the table has nothing of, from the side of the one it is about.
pub fn new() -> Vec<(Stuff, Stuff, Meet)> {
    let all: Vec<Is> = Stuff::ALL.iter().map(|s| is(*s)).collect();
    all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().map(move |b| (a, b))).filter(|(a, b)| meet(a.of, b.of).is_none())
        .filter_map(|(a, b)| worked(a, b).map(|(m, first, _)| if first { (a.of, b.of, m) } else { (b.of, a.of, m) })).collect()
}

fn main() {
    let how = std::env::args().nth(1).unwrap_or_default();
    let all: Vec<Is> = Stuff::ALL.iter().map(|s| is(*s)).collect();
    if how == "json" {
        let row = |i: &Is| format!("{{\"id\":\"{:?}\",\"name\":\"{}\",\"rgb\":{:?},\"hot\":{},\"molten\":{},\"fuel\":{},\"gas\":{},\"melts\":{},\"frozen\":{},\"wets\":{},\"runs\":{},\"heaps\":{},\"metal\":{},\"soft\":{},\"brittle\":{},\"keeps\":{},\"weighs\":{},\"sour\":{},\"yields\":{},\"kin\":{},\"life\":{},\"thirst\":{},\"rots\":{},\"on\":\"{:?}\",\"sets\":\"{}\"}}",
            i.of, name(i.of), i.of.rgb().unwrap_or([128, 120, 110]), i.hot, i.molten, i.fuel, i.gas, i.melts, i.frozen, i.wets, i.runs, i.heaps, i.metal, i.soft, i.brittle, i.keeps_heat, i.weighs,
            i.n.sour, i.n.yields, i.n.kin.map_or("null".into(), |k| k.to_string()), i.n.life, i.n.thirst, i.n.rots, i.n.lives_on, i.n.sets.map_or("", name));
        println!("[{}]", all.iter().map(row).collect::<Vec<_>>().join(",\n"));
        return;
    }
    let (mut same, mut other, mut silent, mut new) = (0, vec![], vec![], vec![]);
    for (i, a) in all.iter().enumerate() { for b in &all[i..] {
        let (by_hand, by_law) = (meet(a.of, b.of), worked(a, b));
        if how == "pairs" { println!("{:?}\t{:?}\t{:?}\t{:?}", a.of, b.of, by_hand, by_law.map(|(m, f, _)| (m, f))); }
        match (by_hand, by_law) {
            (Some(h), Some((m, f, _))) if h == (m, f) => same += 1,
            (Some(h), Some((m, f, w))) => other.push(format!("{} and {}: by hand {h:?}, by law {:?}, {w}", name(a.of), name(b.of), (m, f))),
            (Some(h), None) => silent.push(format!("{} and {}: by hand {h:?}", name(a.of), name(b.of))),
            (None, Some((m, f, w))) => { let (p, q) = if f { (a.of, b.of) } else { (b.of, a.of) }; new.push(format!("{} [{m:?}: {w}]", m.says(p, q))); }
            _ => {}
        }
    } }
    if how == "pairs" { return; }
    println!("{same} of {} rows come out the same", MEETINGS.len());
    for l in &other { println!("DIFFERENT  {l}"); }
    for l in &silent { println!("MISSED     {l}"); }
    println!("{} more that nobody wrote", new.len());
    for l in &new { println!("NEW        {l}"); }
}
