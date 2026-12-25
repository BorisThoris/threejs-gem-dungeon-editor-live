//! One player, two machines, and what is kept with the account between them.

use gem_core::{Deed, Delver, Records, World};
use gem_dungeon::cloud::{Two, begin, choose, send};
use gem_dungeon::platform::{Platform, Told, alone::{Alone, Town}};
use gem_dungeon::store::Store;

struct Machine { store: Store, place: Alone, at: std::path::PathBuf }
impl Drop for Machine { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.at); } }
fn machine(name: &str, place: Alone) -> Machine {
    let at = std::env::temp_dir().join(format!("gem-dungeon-cloud-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(&at).unwrap();
    Machine { store: Store::Folder(at.clone()), place, at }
}
fn two(name: &str) -> (Machine, Machine) {
    let town = Town::default();
    let a = town.person("Ann");
    let b = town.elsewhere(a.me());
    (machine(&format!("{name}-desk"), a), machine(&format!("{name}-deck"), b))
}
impl Machine {
    fn begin(&mut self) -> Option<Two> { begin(&self.store, &mut self.place) }
    fn send(&mut self) -> Option<Two> { send(&self.store, &mut self.place) }
    fn run(&self) -> String { self.store.get("run") }
    fn plays(&self, seed: u32) -> String { let t = World::new(seed, Delver::ALL[0]).checkpoint().to_string(); assert!(!t.is_empty()); self.store.put("run", &t); t }
    fn records(&self) -> Records { Records::from_text(&self.store.get("records")) }
    fn did(&self, f: impl Fn(&mut Records)) { let mut r = self.records(); f(&mut r); self.store.put("records", &r.to_text()); }
}

#[test]
fn a_run_goes_on_at_the_other_machine_and_back() {
    let (mut desk, mut deck) = two("on");
    let first = desk.plays(1);
    assert_eq!((desk.begin(), deck.begin(), deck.run()), (None, None, first.clone()));
    let second = deck.plays(2);
    assert_eq!((deck.send(), desk.run()), (None, first));
    assert_eq!((desk.begin(), desk.run()), (None, second), "it was only behind, and nobody need be asked");
    // Over here is over there.
    desk.store.put("run", "");
    assert_eq!((desk.send(), deck.begin(), deck.run()), (None, None, String::new()));
}

#[test]
fn of_two_runs_the_player_says_which() {
    for here in [true, false] {
        let (mut desk, mut deck) = two(&format!("two-{here}"));
        desk.plays(1);
        assert!(desk.begin().is_none() && deck.begin().is_none());
        let there = deck.plays(2);
        deck.send();
        let mine = desk.plays(3);
        let asked = desk.begin().expect("neither came out of the other");
        assert_eq!(asked, Two { here: mine.clone(), there: there.clone() });
        assert_eq!((desk.send(), desk.run(), deck.begin(), deck.run()), (Some(asked.clone()), mine.clone(), None, there.clone()), "until then nothing is lost on either side");
        // Ours goes on while they think about it.
        let later = desk.plays(4);
        choose(&desk.store, &mut desk.place, &asked, here);
        let want = if here { later } else { there };
        assert_eq!((desk.run(), desk.begin()), (want.clone(), None));
        assert_eq!((deck.begin(), deck.run()), (None, want));
    }
}

/// Two that have never met: a run on each is asked about, and a machine with none takes the other's.
#[test]
fn a_machine_that_is_new_throws_nothing_away() {
    let (mut desk, mut deck) = two("new");
    let (a, b) = (desk.plays(1), deck.plays(2));
    desk.begin();
    assert_eq!(deck.begin(), Some(Two { here: b.clone(), there: a }));
    assert_eq!(deck.run(), b);
}

#[test]
fn records_of_two_machines_are_put_together_and_nothing_counts_twice() {
    let (mut desk, mut deck) = two("records");
    desk.did(|r| { r.runs = 10; r.gems_ever = 100; r.deeds = vec![Deed::Escape]; });
    desk.begin();
    deck.begin();
    assert_eq!(deck.records().runs, 10);
    desk.did(|r| { r.runs += 2; r.gems_ever += 5; r.fastest = 400.; r.deeds.push(Deed::Haul); });
    deck.did(|r| { r.runs += 1; r.gems_ever += 7; r.fastest = 300.; r.best_haul = 12; r.deeds.push(Deed::Spiked); });
    deck.send();
    desk.begin();
    deck.begin();
    for r in [desk.records(), deck.records()] {
        assert_eq!((r.runs, r.gems_ever, r.fastest, r.best_haul), (13, 112, 300., 12));
        assert!([Deed::Escape, Deed::Haul, Deed::Spiked].iter().all(|d| r.deeds.contains(d)) && r.deeds.len() == 3);
    }
    for _ in 0..3 { desk.begin(); deck.begin(); }
    assert_eq!((desk.records().runs, deck.records().runs), (13, 13));
}

/// What cannot be understood is another game's, and is not written over. What was cut short is nobody's.
#[test]
fn what_is_kept_by_a_later_game_is_left_alone() {
    let (mut desk, _deck) = two("later");
    desk.plays(1);
    desk.begin();
    let good = desk.place.kept("run").unwrap();
    desk.place.keep("run", "cloud9 of a later game");
    let mine = desk.plays(2);
    assert_eq!((desk.begin(), desk.run(), desk.place.kept("run").as_deref()), (None, mine.clone(), Some("cloud9 of a later game")));
    desk.place.keep("run", &good[..good.len() / 2]);
    assert_eq!((desk.begin(), desk.run()), (None, mine.clone()));
    assert!(desk.place.kept("run").unwrap().ends_with(&mine));
}

/// Fails as often as it is told to, as a line does that is lost in the middle.
struct Lame { place: Alone, fails: u32, /// Whether it got there all the same.
    arrives: bool }
impl Platform for Lame {
    fn keep(&mut self, n: &str, t: &str) -> bool { if self.fails == 0 { return self.place.keep(n, t); } self.fails -= 1; if self.arrives { self.place.keep(n, t); } false }
    fn keeps(&self) -> bool { true }
    fn kept(&self, n: &str) -> Option<String> { self.place.kept(n) }
    fn turn(&mut self) -> Vec<Told> { vec![] }
    fn me(&self) -> gem_dungeon::platform::Who { self.place.me() }
    fn name(&self, _: gem_dungeon::platform::Who) -> String { String::new() }
    fn open(&mut self, _: u8) {}
    fn enter(&mut self, _: gem_dungeon::platform::LobbyId) {}
    fn leave(&mut self) {}
    fn members(&self) -> Vec<gem_dungeon::platform::Who> { vec![] }
    fn joinable(&mut self, _: bool) {}
    fn note(&mut self, _: &str, _: &str) {}
    fn noted(&self, _: &str) -> Option<String> { None }
    fn can_invite(&self) -> bool { false }
    fn invite(&mut self) {}
    fn doing(&mut self, _: &gem_dungeon::platform::Doing) {}
    fn deeds(&mut self, _: &[Deed]) {}
    fn counts(&mut self, _: &[(gem_dungeon::platform::Count, i32)]) {}
    fn write(&mut self, _: &str, _: &str, _: u32) -> bool { false }
    fn now(&self) -> u64 { 0 }
    fn boards(&self) -> bool { false }
    fn others(&self) -> Vec<(u64, std::path::PathBuf)> { vec![] }
    fn score(&mut self, _: &str, _: i32, _: &str) {}
    fn scores(&mut self, _: &str) {}
    fn tape(&mut self, _: gem_dungeon::platform::TapeId) {}
    fn pad(&self) -> Option<gem_ui::PadKind> { None }
}
/// A machine that stops while it sends knows its own hand again, and asks nobody.
#[test]
fn a_broken_line_makes_no_second_run() {
    for arrives in [false, true] {
        let town = Town::default();
        let me = town.person("Ann").me();
        let m = machine(&format!("lame-{arrives}"), town.elsewhere(me));
        let mut p = Lame { place: town.elsewhere(me), fails: 0, arrives };
        m.plays(1);
        begin(&m.store, &mut p);
        p.fails = 1;
        m.plays(2);
        assert_eq!(send(&m.store, &mut p), None);
        let last = m.plays(3);
        assert_eq!((send(&m.store, &mut p), m.run()), (None, last.clone()));
        assert!(p.kept("run").unwrap().ends_with(&last), "arrives {arrives}");
    }
}
/// With no room in it at all the cloud takes nothing, for ever: what is kept here stays as it is, and nobody is asked anything.
#[test]
fn a_cloud_without_room_costs_nobody_a_save() {
    let town = Town::default();
    let me = town.person("Ann").me();
    let m = machine("no-room", town.elsewhere(me));
    let mut p = Lame { place: town.elsewhere(me), fails: u32::MAX, arrives: false };
    for n in 1..4 {
        let last = m.plays(n);
        let records = m.store.get("records");
        for _ in 0..2 {
            assert_eq!((begin(&m.store, &mut p), send(&m.store, &mut p)), (None, None));
            assert_eq!((m.run(), m.store.get("records")), (last.clone(), records.clone()));
        }
    }
    assert_eq!(p.kept("run"), None);
}
