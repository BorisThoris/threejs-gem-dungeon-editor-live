//! What each stuff does nothing with, said out loud. The bank has a way to leave out nearly everything (`dry`, `wet`, no row in
//! `MEETINGS`), and what is left out does nothing without a word. Here it has a word: a new stuff does not compile until it has a
//! line, and the line has to name every one of these it has no answer to.

use gem_matter::bank::{MEETINGS, carries, leads, meet, rests, runs, sears, soaks};
use gem_matter::breaks::Breaks;
use gem_matter::{Meet, Stuff};

const ASKED: [&str; 13] = ["fire", "heat", "cold", "water", "charge", "load", "blow", "edge", "eating", "growth", "pouring", "breath", "light"];

/// Whether the bank has any answer of its own to that.
fn answers(s: Stuff, to: &str) -> bool {
    let (r, d) = (s.row(), s.soaks());
    let met = |what: fn(&Meet) -> bool| MEETINGS.iter().any(|m| (m.0 == s || m.1 == s) && what(&m.2));
    match to {
        "fire" => r.tinder > 0. || sears(s) || meet(s, Stuff::Ember).is_some(),
        "heat" => { let w = r.warmth; w.takes > 0. || w.comes > 100. || w.melts.is_some() || w.bakes.is_some() }
        "cold" => { let w = r.warmth; w.freezes.is_some() || w.melts.is_some() || d.frozen > 1. || d.split > 1. }
        "water" => d.holds > 0. || meet(s, Stuff::Water).is_some() || s == Stuff::Water,
        "charge" => carries(s) || leads(s),
        "load" => s.breaks() != Breaks::Gives || s.rises(),
        "blow" => r.edge > 1. || r.ball > 1. || r.cracks > 0 || soaks(s) > 0.,
        "edge" => s.hone().is_some(),
        "eating" => met(|m| matches!(m, Meet::Eat | Meet::Sicken | Meet::Mend | Meet::Cure)),
        "growth" => met(|m| *m == Meet::Feed) || d.lives,
        "pouring" => runs(s) > 0. || rests(s).is_some(),
        "breath" => r.airs.is_some(),
        "light" => r.glow > 0 || r.gleams > 0. || r.grows.is_some_and(|g| g.light > 0) || s.gathers() != 0. || sears(s),
        _ => unreachable!("{to}"),
    }
}

/// What it does nothing with, and that this is meant.
fn nothing(s: Stuff) -> &'static str {
    match s {
        Stuff::Bone => "heat charge eating pouring breath light",
        Stuff::Iron => "fire growth pouring breath light",
        Stuff::Flesh => "heat charge load edge pouring breath light",
        Stuff::Cloth => "heat charge load edge eating growth pouring breath light",
        Stuff::Wood => "heat charge eating pouring breath light",
        Stuff::Stone => "fire charge eating growth pouring breath light",
        Stuff::Gold => "fire cold water edge growth pouring breath",
        Stuff::Gem => "fire water charge eating growth pouring breath",
        Stuff::Ember => "cold charge load blow edge eating growth pouring breath",
        Stuff::Ether => "fire heat cold water charge blow edge eating growth pouring breath",
        Stuff::Ash => "fire heat cold charge load blow edge eating growth pouring light",
        Stuff::Water => "load blow edge eating light",
        Stuff::Blood => "fire heat cold load blow edge eating breath light",
        Stuff::Oil => "heat cold charge load blow edge eating growth breath light",
        Stuff::Tallow => "heat cold charge load blow edge eating breath light",
        Stuff::Slag => "cold load blow edge eating growth breath",
        Stuff::Bile => "fire heat cold load blow edge growth breath",
        Stuff::Ice => "water charge edge eating growth pouring breath",
        Stuff::Creeper => "heat charge load edge pouring breath light",
        Stuff::Fungus => "heat charge load edge pouring",
        Stuff::Clinker => "fire heat charge edge eating growth pouring breath light",
        Stuff::Leaf => "heat charge load blow edge eating pouring breath light",
        Stuff::Venom => "heat cold load blow edge growth",
        Stuff::Balm => "fire heat cold water load blow edge growth breath",
        Stuff::Damp => "heat cold water charge load blow edge eating growth pouring light",
        Stuff::Wilful => "fire water edge eating growth pouring breath light",
        Stuff::Lode => "fire water charge edge eating growth pouring breath",
        Stuff::Void => "fire heat cold water charge load blow edge eating growth pouring breath light",
        Stuff::Glimmer => "heat cold water charge load blow edge eating growth pouring breath",
        Stuff::Petal => "heat charge load blow edge eating pouring breath light",
        Stuff::Fireglass => "fire water charge eating growth pouring breath",
        Stuff::Lightstone => "fire charge eating growth pouring breath",
        Stuff::Bark => "heat charge edge eating pouring breath light",
        Stuff::Sap => "heat cold water charge load blow edge eating growth breath light",
        Stuff::Sand => "cold charge load edge eating growth breath light",
        Stuff::Gravel => "cold charge load edge eating growth breath light",
        Stuff::Earth => "heat cold charge load edge eating growth breath light",
        Stuff::Clay => "charge load edge eating growth breath light",
        Stuff::Brick => "fire charge eating growth pouring breath light",
        Stuff::Lime => "fire charge edge eating growth pouring breath light",
        Stuff::Quicklime => "cold charge load edge eating growth breath light",
        Stuff::Quicksilver => "fire heat cold load blow edge growth breath light",
        Stuff::Flint => "fire charge edge eating growth pouring breath light",
        Stuff::Limestone => "fire charge edge growth breath light",
        Stuff::Sandstone => "fire charge edge eating growth pouring breath light",
        Stuff::Slate => "fire charge edge eating growth pouring breath light",
        Stuff::Coal => "heat charge edge eating growth breath light",
        Stuff::Granite => "fire charge edge eating growth pouring breath light",
    }
}

/// The lines that are not as the bank has it, as they ought to be.
fn unsaid(said: impl Fn(Stuff) -> &'static str) -> Vec<String> {
    let is = |s: Stuff| ASKED.into_iter().filter(|to| !answers(s, to)).collect::<Vec<_>>().join(" ");
    Stuff::ALL.into_iter().filter(|s| is(*s) != said(*s)).map(|s| format!("Stuff::{s:?} => {:?},", is(s))).collect()
}

#[test]
fn whatever_a_stuff_does_nothing_with_is_said() {
    let wrong = unsaid(nothing);
    assert!(wrong.is_empty(), "the bank has no answer to these. Give it one, or say here that it does nothing with them:\n{}", wrong.join("\n"));
}
#[test]
fn a_stuff_that_nobody_has_decided_about_is_found() {
    // One that somebody forgot, and one of which more is said than is so.
    let wrong = unsaid(|s| match s { Stuff::Sap => "", Stuff::Iron => "fire edge growth pouring breath light", s => nothing(s) });
    assert_eq!(wrong.len(), 2, "{wrong:?}");
    assert!(wrong[0].starts_with("Stuff::Iron => \"fire growth") && wrong[1].starts_with("Stuff::Sap => \"heat cold"), "{wrong:?}");
}
