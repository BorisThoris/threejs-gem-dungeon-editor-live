//! Two who play together: from the lobby to the dungeon and out again, in a town without Steam. The rules between them are `gem_link`'s
//! to test; here it is what the menus, the lobby and the program make of them.

use gem_core::{Input, bot::Bot, tuning::DT};
use gem_dungeon::friends::Friends;
use gem_dungeon::game::{Ask, Game, Hands};
use gem_dungeon::platform::{alone::{Alone, Town}, *};
use gem_dungeon::store::Store;
use gem_ui::{Action, Device, Is, Party, Press};

struct Seat { g: Game, desk: Desk, f: Friends }
impl Seat {
    fn new(place: Alone, args: &[&str]) -> Seat {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.hub = false;
        Seat { g, desk: Desk::new(Box::new(place), "1"), f: Friends::new(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()) }
    }
    /// One picture, in the order of the shell's. What is asked for is as if it came from a menu.
    fn frame(&mut self, asks: Option<Action>) {
        self.g.frame(DT, &Hands { input: Input::default(), look: (0., 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
        if let Some(a) = asks { self.g.act(a); }
        let told = self.desk.frame(DT, &mut self.g);
        self.f.frame(&told, &mut self.desk, &mut self.g);
    }
    fn here(&self) -> usize { self.g.ui.friends.mates.iter().filter(|m| m.is == Is::Here).count() }
}
fn both(a: &mut Seat, b: &mut Seat, most: u32, done: impl Fn(&Seat, &Seat) -> bool) {
    for _ in 0..most { a.frame(None); b.frame(None); if done(a, b) { return; } }
    panic!("not after {most} pictures: {:?} and {:?}", a.g.ui.friends, b.g.ui.friends);
}
/// Ann has opened a party, and Bo has taken up what she sent him.
fn met() -> (Town, Seat, Seat) {
    let town = Town::default();
    let (ann, bo) = (town.person("Ann"), town.person("Bo"));
    let to = bo.me();
    let (mut a, mut b) = (Seat::new(ann, &[]), Seat::new(bo, &[]));
    // Bo has a run of his own.
    b.g.start(gem_core::Delver::ALL[0], Some(7));
    for _ in 0..30 { b.frame(None); }
    a.frame(Some(Action::Party(Party::Open)));
    a.frame(None);
    assert!(a.g.party.is_some() && a.g.ui.friends.asks, "{:?}", a.g.ui.friends);
    // The town numbers whoever and whatever comes, in the order they come.
    town.tell(to, Told::Asked(Join::Lobby(LobbyId(to.0 + 1)), Some(a.desk.place.me())));
    both(&mut a, &mut b, 300, |a, b| a.here() == 2 && b.here() == 2);
    (town, a, b)
}

#[test]
fn a_friend_who_is_asked_in_goes_down_too_and_leaving_ends_it_for_one_only() {
    let (_town, mut a, mut b) = met();
    assert!(a.g.world.is_none() && b.g.world.is_none(), "nobody is down before the host says so");
    assert_eq!(b.g.ui.friends.mates.iter().map(|m| (&m.name[..], m.leads, m.me)).collect::<Vec<_>>(), [("Ann", true, false), ("Bo", false, true)]);
    a.frame(Some(Action::Party(Party::Begin)));
    both(&mut a, &mut b, 1200, |a, b| a.g.world.is_some() && b.g.world.is_some());
    assert_eq!(a.g.world.as_ref().map(|w| w.seed), b.g.world.as_ref().map(|w| w.seed));
    // It is one dungeon, with both of them in it, and each sees it from where they stand.
    let sits = |s: &Seat| s.g.world.as_ref().map(|w| (w.seats(), w.seated(), w.seat(0).lives > 0 && w.seat(1).lives > 0));
    assert_eq!((sits(&a), sits(&b)), (Some((2, 0, true)), Some((2, 1, true))));
    // A menu stops nobody, not even whoever opens it.
    a.g.act(Action::Pause(true));
    let was = a.g.world.as_ref().map_or(0., |w| w.time);
    (a.g.bot, b.g.bot) = (Some(Bot::new(true)), Some(Bot::new(true)));
    let mut marks = [vec![], vec![]];
    for _ in 0..600 {
        for (s, m) in [&mut a, &mut b].into_iter().zip(&mut marks) {
            s.frame(None);
            assert!(!s.g.asks.iter().any(|a| matches!(a, Ask::Print(_))), "they have parted: {:?}", s.g.asks);
            if let Some(k) = s.g.party.as_ref().and_then(|p| p.session.mark()) && m.last() != Some(&k) { m.push(k); }
        }
    }
    let alike = marks[0].iter().filter(|m| marks[1].contains(m)).count();
    assert!(alike >= 7, "{marks:?}");
    assert!(a.g.world.as_ref().is_some_and(|w| w.time > was + 8.), "it went on behind the menu");
    assert_eq!((a.here(), b.here()), (2, 2));
    let sits = |s: &Seat| s.g.world.as_ref().map(|w| (w.seats(), w.seated(), w.stands(0) && w.stands(1)));
    assert_eq!((sits(&a), sits(&b)), (Some((2, 0, true)), Some((2, 1, true))), "one dungeon, and each looks out of their own eyes");
    b.frame(Some(Action::Quit));
    assert!(b.g.party.is_none() && b.g.world.is_none() && b.desk.place.members().is_empty());
    for _ in 0..120 { a.frame(None); b.frame(None); }
    assert_eq!((a.here(), a.g.world.is_some()), (1, true), "the other goes on");
}

#[test]
fn a_run_of_ones_own_is_there_after_playing_with_others() {
    let (_town, mut a, mut b) = met();
    a.frame(Some(Action::Party(Party::Begin)));
    both(&mut a, &mut b, 1200, |_, b| b.g.world.is_some());
    assert_ne!(b.g.world.as_ref().map(|w| w.seed), Some(7));
    for _ in 0..300 { a.frame(None); b.frame(None); }
    b.frame(Some(Action::Quit));
    b.g.act(Action::Resume);
    assert_eq!(b.g.world.as_ref().map(|w| w.seed), Some(7));
}

#[test]
fn who_sends_somebody_away_or_cannot_be_reached_says_why() {
    let town = Town::default();
    let bo = town.person("Bo");
    let to = bo.me();
    let mut b = Seat::new(bo, &[]);
    // In the middle of a run the page has to come up too, or nobody would read it.
    b.g.start(gem_core::Delver::ALL[0], Some(7));
    b.frame(None);
    town.tell(to, Told::Asked(Join::Lobby(LobbyId(99)), None));
    for _ in 0..3 { b.frame(None); }
    assert!(b.g.world.is_none() && b.g.ui.friends_open());
    assert!(b.g.party.is_none() && b.g.ui.friends.note.contains("over"), "{:?}", b.g.ui.friends);
    // An address is only ever one in the same house: what arrives from outside cannot make the program call anywhere else.
    for far in ["203.0.113.5:7000", "example.com:80", "", "127.0.0.1.1"] {
        town.tell(to, Told::Asked(Join::Address(far.into()), None));
        for _ in 0..3 { b.frame(None); }
        assert!(b.g.party.is_none() && !b.g.ui.friends.note.is_empty(), "{far}");
    }
}

/// The way there is without Steam, on one machine: over a real socket that never leaves it.
#[test]
fn two_programs_on_one_machine_need_no_shop() {
    let mut a = Seat::new(Alone::nobody(None), &["--local"]);
    a.frame(None);
    assert!(a.g.ui.friends.can && !a.g.ui.friends.asks);
    a.frame(Some(Action::Party(Party::Open)));
    let at = a.g.ui.friends.note.rsplit(' ').next().map(String::from).unwrap_or_default();
    let mut b = Seat::new(Alone::nobody(join_in(&["--join".into(), at])), &[]);
    both(&mut a, &mut b, 600, |a, b| a.here() == 2 && b.here() == 2);
    a.frame(Some(Action::Party(Party::Begin)));
    both(&mut a, &mut b, 3000, |a, b| a.g.world.is_some() && b.g.world.is_some());
}

/// Two who have lost want to go again at once, not to find each other anew. Both say so in the same moment, and get one run.
#[test]
fn when_it_is_over_both_go_down_again_together() {
    let (_town, mut a, mut b) = met();
    a.frame(Some(Action::Party(Party::Begin)));
    both(&mut a, &mut b, 1200, |a, b| a.g.world.is_some() && b.g.world.is_some());
    let runs = b.g.records.runs;
    for seed in [None, Some(7), Some(7)] {
        // The same on both sides, at the same step: a session that is told so would do it no other way.
        for _ in 0..40 { a.frame(None); b.frame(None); }
        both(&mut a, &mut b, 200, |a, b| a.g.party.as_ref().map(|p| p.session.at()) == b.g.party.as_ref().map(|p| p.session.at()));
        for s in [&mut a, &mut b] { s.g.world.as_mut().unwrap().phase = gem_core::Phase::Lost; }
        for _ in 0..3 { a.frame(None); b.frame(None); }
        let before = a.g.world.as_ref().unwrap().floor.which();
        for s in [&mut a, &mut b] { s.frame(Some(Action::Start { delver: gem_core::Delver::ALL[0], seed })); }
        both(&mut a, &mut b, 200, |a, b| [a, b].iter().all(|s| s.g.world.as_ref().is_some_and(|w| w.phase == gem_core::Phase::Play)));
        for _ in 0..200 { a.frame(None); b.frame(None); for s in [&a, &b] { assert!(!s.g.asks.iter().any(|a| matches!(a, Ask::Print(_))), "they have parted: {:?}", s.g.asks); } }
        let is = |s: &Seat| s.g.world.as_ref().map(|w| (w.seed, w.seats(), w.seat(0).lives > 0 && w.seat(1).lives > 0));
        assert_eq!(is(&a), is(&b));
        assert!(is(&a).is_some_and(|w| w.1 == 2 && w.2 && seed.is_none_or(|s| s == w.0)));
        assert_ne!(a.g.world.as_ref().unwrap().floor.which(), before, "whoever has drawn the last one draws this one anew");
        assert_eq!((a.here(), b.here()), (2, 2));
    }
    assert_eq!(b.g.records.runs, runs + 3, "each is a run, and none is counted twice");
}

/// What two PCs at home do, but for the cable between them: one opens a game, and the address it says is typed at the other.
#[test]
fn a_typed_address_leads_to_the_other() {
    let (mut a, mut b) = (Seat::new(Alone::nobody(None), &["--local"]), Seat::new(Alone::nobody(None), &[]));
    a.frame(Some(Action::Party(Party::Host)));
    a.frame(None);
    assert!(a.g.party.is_some());
    b.frame(None);
    b.g.ui.friends.typed = "8.8.8.8".into();
    b.frame(Some(Action::Party(Party::Go)));
    b.frame(None);
    assert!(b.g.party.is_none() && b.g.ui.friends.note.contains("no address in this house"));
    let at = a.g.ui.friends.note.rsplit(' ').next().map(String::from).unwrap_or_default();
    b.g.ui.friends.typed = at.clone();
    b.frame(Some(Action::Party(Party::Go)));
    assert!(b.g.ui.friends.on && b.g.ui.friends.note.starts_with("Calling"), "it can be given up while it rings");
    both(&mut a, &mut b, 600, |a, b| a.here() == 2 && b.here() == 2);
    assert!(b.g.ui.friends.note.is_empty(), "nobody is being called any more");
    a.frame(Some(Action::Party(Party::Begin)));
    both(&mut a, &mut b, 3000, |a, b| a.g.world.is_some() && b.g.world.is_some());
}

/// Without a shop the page has two ways, and nothing is opened or called until one of them is chosen.
#[test]
fn whoever_is_alone_opens_no_door_by_looking() {
    let mut a = Seat::new(Alone::nobody(None), &[]);
    a.frame(Some(Action::Party(Party::Open)));
    for _ in 0..3 { a.frame(None); }
    assert!(a.g.ui.friends.can && !a.g.ui.friends.asks && a.g.party.is_none());
}

/// What `--autoplay` with `--host` and with `--join` does, without the windows: they find each other, go down, and say the same sums.
#[test]
fn two_programs_that_play_by_themselves_say_the_same_sums() {
    use gem_dungeon::trial::Trial;
    let mut a = Seat::new(Alone::nobody(None), &["--local", "--host"]);
    a.frame(None);
    let at = a.g.ui.friends.note.rsplit(' ').next().map(String::from).unwrap_or_default();
    let mut b = Seat::new(Alone::nobody(Some(Join::Address(at))), &[]);
    (a.g.bot, b.g.bot) = (Some(Bot::new(true)), Some(Bot::new(true)));
    let mut all = [(Trial::new(12), vec![]), (Trial::new(12), vec![])];
    for _ in 0..3000 {
        for (s, (t, said)) in [&mut a, &mut b].into_iter().zip(&mut all) { s.frame(None); said.extend(t.frame(DT, 0., &mut s.g).into_iter().filter(|l| l.contains("sum"))); }
    }
    let n = all[0].1.len().min(all[1].1.len());
    assert!(n >= 3, "{:?} {:?}", a.g.ui.friends, b.g.ui.friends);
    assert_eq!(all[0].1[..n], all[1].1[..n]);
    assert_eq!(a.g.world.as_ref().map(|w| w.seed), Some(12));
}
