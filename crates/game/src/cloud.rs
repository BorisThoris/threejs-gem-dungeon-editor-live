//! Records, the run and the place above on two machines. What is kept with the account says which version of it this is; each machine
//! remembers which it last saw. So it can be told, with no clock, who has gone on from whom: whoever is behind takes the other's. If both
//! have gone on, records are put together, and of two runs the player says which.
//!
//! Settings stay where they are: a Deck and a desk want different ones.

use crate::platform::Platform;
use crate::store::Store;
use gem_core::home::Home;
use gem_core::{Records, World, merge};
use gem_talk::Said;

/// Whether Steam is asked to keep anything of it. Not until two machines have tried it with a real account: a run lost is worse than one
/// that stays where it is. The tests keep it with a stand-in, whatever this says.
pub const ON: bool = false;
/// What goes with the account, by its name in the `Store`.
pub const KEYS: [&str; 3] = ["records", "above", "run"];
const HEAD: &str = "cloud1";

/// Two runs, neither of which came out of the other.
#[derive(Clone, PartialEq, Debug)]
pub struct Two { /// Of this machine. Empty: it is over here.
    pub here: String, pub there: String }

/// Which version a text is. Whoever has the same text has the same version, wherever it was written.
fn version(text: &str) -> String { format!("{:016x}", text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23))) }
fn wrapped(text: &str) -> String { format!("{HEAD} {}\n{text}", version(text)) }
/// None when it was cut short, which is no use to anybody.
fn unwrapped(text: &str) -> Option<&str> { let (head, body) = text.split_once('\n')?; (head == format!("{HEAD} {}", version(body))).then_some(body) }

/// Whether this build can go on with it. What it cannot read it must not write over.
fn sound(key: &str, text: &str) -> bool { text.is_empty() || match key { "run" => World::resume(text).is_some(), "records" => text.starts_with("rec1 "), _ => text.starts_with("above1") } }

/// The versions that what is here came out of: the last one that is surely with the account, and the one that was being sent since.
struct Seen(Vec<String>);
impl Seen {
    fn of(store: &Store, key: &str) -> Seen { Seen(store.get(&format!("cloud-{key}")).lines().next().unwrap_or("").split_whitespace().map(String::from).collect()) }
    /// With them, for records, what those were: only so can it be told what each has added.
    fn keep(&self, store: &Store, key: &str, was: &str) { store.put(&format!("cloud-{key}"), &format!("{}\n{was}", self.0.join(" "))); }
}
fn was(store: &Store, key: &str) -> String { store.get(&format!("cloud-{key}")).split_once('\n').map(|s| s.1.to_string()).unwrap_or_default() }

/// Brings one of them together on both sides. `take`: whether what is here may be put in the place of what is here now, which it may not
/// while it is being played. Some when the player has to choose; until they do, both sides stay as they are.
fn settle(store: &Store, place: &mut dyn Platform, key: &str, take: bool) -> Option<Two> {
    let here = store.get(key);
    let send = |place: &mut dyn Platform, text: &str, before: Option<String>| { send_over(store, place, key, text, before); };
    let all = place.kept(key);
    // Of a later game, which does it otherwise: it is left alone.
    if all.as_ref().is_some_and(|a| !a.starts_with(&format!("{HEAD} "))) { return None; }
    let Some(there) = all.as_deref().and_then(unwrapped).map(String::from) else { if !here.is_empty() { send(place, &here, None); } return None };
    if !sound(key, &there) { return None; }
    let seen = Seen::of(store, key);
    if here == there { if seen.0 != [version(&there)] { Seen(vec![version(&there)]).keep(store, key, &there); } return None; }
    if seen.0.contains(&version(&there)) { send(place, &here, Some(version(&there))); return None; }
    let news = if seen.0.is_empty() { !here.is_empty() } else { !seen.0.contains(&version(&here)) };
    if !news {
        // A full disk may have refused it. Then what is here is as old as it was.
        if take { store.put(key, &there); if store.get(key) == there { Seen(vec![version(&there)]).keep(store, key, &there); } }
        return None;
    }
    if key == "run" { return Some(Two { here, there }); }
    if !take { return None; }
    let both = if key == "records" {
        let (ours, theirs) = (Records::from_text(&here), Records::from_text(&there));
        let said = Said::read(&ours.said).with(Said::read(&theirs.said)).text();
        Records { said, ..merge::records(&Records::from_text(&was(store, key)), &ours, &theirs) }.to_text()
    } else { merge::home(&Home::from_text(&here), &Home::from_text(&there)).to_text() };
    store.put(key, &both);
    send(place, &both, Some(version(&there)));
    None
}

/// Before anything is read from the `store`, as the program starts.
pub fn begin(store: &Store, place: &mut dyn Platform) -> Option<Two> { all(store, place, true) }
/// When play pauses or ends. What another machine has added meanwhile waits for the next start.
pub fn send(store: &Store, place: &mut dyn Platform) -> Option<Two> { all(store, place, false) }
fn all(store: &Store, place: &mut dyn Platform, take: bool) -> Option<Two> {
    if !place.keeps() { return None; }
    KEYS.into_iter().filter_map(|k| settle(store, place, k, take)).last()
}
/// The player has said which: the other is gone, on both sides. Ours may have gone on since they were asked.
pub fn choose(store: &Store, place: &mut dyn Platform, two: &Two, here: bool) {
    if !here { store.put("run", &two.there); }
    let _ = send_over(store, place, "run", &store.get("run"), Some(version(&two.there)));
}
/// First it is noted what is about to be sent, so that a machine that stops in between knows its own hand again.
fn send_over(store: &Store, place: &mut dyn Platform, key: &str, text: &str, before: Option<String>) -> bool {
    Seen(before.into_iter().chain([version(text)]).collect()).keep(store, key, text);
    let there = place.keep(key, &wrapped(text));
    if there { Seen(vec![version(text)]).keep(store, key, text); }
    there
}
