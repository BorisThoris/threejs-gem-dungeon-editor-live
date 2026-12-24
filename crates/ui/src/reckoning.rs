//! How a run ended, in words: what `gem_core::fate` has written down, as sentences.

use crate::handbook::name;
use gem_core::World;
use gem_core::fate::{Help, Loss};
use gem_matter::Stuff;
use gem_matter::bank::{MEETINGS, runs};

/// What runs is stood in, and what is hard is stood on.
fn under(s: Stuff) -> String { format!("{} {}", if runs(s) > 0. { "in" } else { "on" }, name(s)) }
/// By what, and what about it mattered.
pub fn cause(w: &World) -> String {
    if w.ended_by.is_empty() { return "The dark did the rest.".into(); }
    let Some(l) = w.fate.losses.last() else { return format!("Ended by {}.", w.ended_by) };
    let mut s = format!("Ended by {}{}.", w.ended_by, if l.behind { ", from behind" } else { "" });
    if l.iron { s += " It wore iron."; }
    if let Some(on) = l.stood { s += &format!(" You stood {}.", under(on)); }
    if l.past { s += " Plates do not stop that."; }
    s
}
/// What there was to be done about it.
pub fn advice(h: Help) -> String {
    match h {
        Help::Drink => "You still had a Potion of Healing on your belt.".into(),
        Help::Wear => "A dead man's plates lay near. They would have stopped that blow.".into(),
        Help::Charge(s) => format!("It stood {}, and you had the ether for a shot into it.", under(s)),
        Help::Burn(s) => format!("It stood {}, with fire close by to light it.", under(s)),
        Help::Bar => "It came through a door that you had the planks to bar.".into(),
        Help::Still => "Set would have stopped it for a moment. You had the ether.".into(),
        Help::Douse => "Set would have stilled what burnt under you. You had the ether.".into(),
    }
}
/// The lives before the last one, in a line. Empty when there were none.
pub fn before(w: &World) -> String {
    let all = &w.fate.losses;
    let last = if w.phase == gem_core::Phase::Lost { 1 } else { 0 };
    // The same thing on the same floor is said once.
    let mut told: Vec<(&Loss, usize)> = vec![];
    for l in &all[..all.len().saturating_sub(last)] {
        match told.last_mut() { Some((was, n)) if (&was.by, was.depth, was.cycle) == (&l.by, l.depth, l.cycle) => *n += 1, _ => told.push((l, 1)) }
    }
    let cost = |(l, n): &(&Loss, usize)| format!("{}{} ({})", l.by, match n { 1 => String::new(), 2 => ", twice".into(), n => format!(", {n} times") }, if l.depth == 0 { "above".into() } else { format!("floor {}", l.depth) });
    let told: Vec<String> = told[told.len().saturating_sub(3)..].iter().map(cost).collect();
    if told.is_empty() { String::new() } else { format!("Lives went to {}.", told.join("; ")) }
}
/// How many pairs have been tried. How many there are is not said.
pub fn tried(w: &World) -> String { crate::menus::plural(w.fate.tries() as i32, "pair", "pairs") }
/// Said when the player has brought two stuffs together that they had not before.
pub fn new_to_you(row: usize) -> String {
    let (a, b, _) = MEETINGS[row.min(MEETINGS.len() - 1)];
    let of = |s: Stuff| name(s);
    format!("First try: {} and {}. {} ether", of(a), of(b), gem_core::tuning::fate::PAYS)
}
