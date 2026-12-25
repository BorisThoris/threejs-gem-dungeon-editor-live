//! The line between accounts, with a stand-in for the shop's sockets: calls that ring for a while, break, and cross each other.
//! What Steam's own do is not tested here: they want its program running with somebody signed in.

mod common;
use common::*;
use gem_link::relay::{self, Relay, Sockets, Stands};
use gem_link::tuning::MOST;
use gem_link::{Line, Session, Told};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// A call between two, each with what is on its way to them.
struct Wire { ends: [u64; 2], open: Option<u64>, gone: bool, taken: bool, to: [VecDeque<Vec<u8>>; 2] }
#[derive(Default)]
struct Shop { now: u64, calls: Vec<Wire>, /// Who is not to be reached.
    dark: Vec<u64>, turned_away: usize }
#[derive(Clone)]
struct Phone { shop: Rc<RefCell<Shop>>, me: u64 }
/// How long it rings.
const RINGS: u64 = 700;
impl Sockets for Phone {
    type Call = (usize, usize);
    fn call(&mut self, who: u64) -> Option<(usize, usize)> {
        let mut s = self.shop.borrow_mut();
        let gone = s.dark.contains(&who) || s.dark.contains(&self.me);
        s.calls.push(Wire { ends: [self.me, who], open: None, gone, taken: false, to: Default::default() });
        Some((s.calls.len() - 1, 0))
    }
    fn called(&mut self, may: &dyn Fn(u64) -> bool) -> Option<(u64, (usize, usize))> {
        let mut s = self.shop.borrow_mut();
        let (now, mut away) = (s.now, 0);
        let mut found = None;
        for (k, c) in s.calls.iter_mut().enumerate().filter(|(_, c)| c.ends[1] == self.me && !c.taken && !c.gone) {
            if !may(c.ends[0]) { (c.gone, away) = (true, away + 1); continue; }
            c.taken = true;
            c.open = Some(now + RINGS);
            found = Some((c.ends[0], (k, 1)));
            break;
        }
        s.turned_away += away;
        found
    }
    fn stands(&self, c: &(usize, usize)) -> Stands { let s = self.shop.borrow(); let w = &s.calls[c.0]; if w.gone { Stands::Gone } else if w.open.is_some_and(|o| o <= s.now) { Stands::Open } else { Stands::Rings } }
    fn send(&mut self, c: &(usize, usize), b: &[u8]) { let mut s = self.shop.borrow_mut(); let w = &mut s.calls[c.0]; if !w.gone { w.to[1 - c.1].push_back(b.to_vec()); } }
    fn hear(&mut self, c: &mut (usize, usize), most: usize, into: &mut dyn FnMut(&[u8])) { let mut s = self.shop.borrow_mut(); for _ in 0..most { let Some(b) = s.calls[c.0].to[c.1].pop_front() else { break }; into(&b); } }
}
impl Shop {
    /// The network drops every call of theirs.
    fn breaks(&mut self, who: u64) { for c in &mut self.calls { if c.ends.contains(&who) { c.gone = true; } } }
}

const HOST: u64 = 76_561_190_000_000_001;
type Lobby = Rc<RefCell<Vec<u64>>>;
fn line(shop: &Rc<RefCell<Shop>>, lobby: &Lobby, me: u64) -> Relay<Phone> { let l = lobby.clone(); Relay::new(Phone { shop: shop.clone(), me }, move |w| w != me && l.borrow().contains(&w)) }
fn party(guests: u64) -> (Rc<RefCell<Shop>>, Lobby, Vec<Machine<Toy, Relay<Phone>>>) {
    let (shop, lobby) = (Rc::new(RefCell::new(Shop::default())), Lobby::default());
    lobby.borrow_mut().extend((0..=guests).map(|k| HOST + k));
    let mut all = vec![Machine::new(0, Session::host(me(0)), Some(Toy::new(50_000)), line(&shop, &lobby, HOST))];
    all[0].s.opens = gem_link::session::Opens::Always;
    for k in 1..=guests { all.push(Machine::new(k as u16, Session::guest(me(k as u16), relay::peer(HOST)), None, line(&shop, &lobby, HOST + k))); }
    (shop, lobby, all)
}
fn run(shop: &Rc<RefCell<Shop>>, all: &mut [Machine<Toy, Relay<Phone>>], seconds: u64) {
    for _ in 0..seconds * 1000 {
        shop.borrow_mut().now += 1;
        let now = shop.borrow().now as f64;
        for m in all.iter_mut() { m.runs(now, &mut fidgets); }
    }
}

#[test]
fn friends_reach_each_other_by_account_and_find_back_when_the_call_breaks() {
    let (shop, _, mut all) = party(2);
    run(&shop, &mut all, 6);
    for m in &all { assert!(m.s.plays(), "{} {:?}", m.n, m.told); }
    shop.borrow_mut().breaks(HOST + 1);
    run(&shop, &mut all, 8);
    for m in &all {
        assert!(m.s.plays() && !m.told.iter().any(|t| matches!(t, Told::Parted { .. } | Told::Went(_))), "{} {:?}", m.n, m.told);
        assert!(m.line.calls() <= 4, "one each way at most: {}", m.line.calls());
    }
    // Without the host they have to call each other, which nobody had done before.
    let mut gone = all.remove(0);
    gone.s.leave(&mut gone.line);
    shop.borrow_mut().dark.push(HOST);
    run(&shop, &mut all, 8);
    assert!(all.iter().all(|m| m.s.plays() && m.s.host_seat() == 1), "{:?}", all.iter().map(|m| m.told.clone()).collect::<Vec<_>>());
}

#[test]
fn who_is_not_in_the_lobby_is_neither_heard_nor_called() {
    let (shop, lobby, mut all) = party(1);
    let stranger = HOST + 9;
    let open = Rc::new(RefCell::new(vec![HOST, stranger]));
    all.push(Machine::new(5, Session::guest(me(5), relay::peer(HOST)), None, line(&shop, &open, stranger)));
    run(&shop, &mut all, 6);
    assert!(all[1].s.plays() && !all[2].s.plays() && all[0].s.who(2).is_none());
    assert!(shop.borrow().turned_away > 0);
    let calls = shop.borrow().calls.len();
    let mut host = all.remove(0);
    for to in [relay::peer(stranger), relay::peer(0), gem_link::Peer { at: u128::MAX, door: 0 }, gem_link::Peer { at: HOST as u128 + 1, door: 9 }] { host.line.send(to, b"hello"); }
    assert_eq!(shop.borrow().calls.len(), calls, "the word of a packet is not enough to call somebody");
    // And whoever leaves the lobby is not listened to from then on.
    lobby.borrow_mut().retain(|w| *w == HOST);
    let now = shop.borrow().now;
    host.line.now(now);
    assert_eq!(host.line.calls(), 0);
}

#[test]
fn nobody_is_called_without_end_and_nothing_long_gets_through() {
    let (shop, lobby) = (Rc::new(RefCell::new(Shop::default())), Lobby::default());
    lobby.borrow_mut().extend([HOST, HOST + 1]);
    shop.borrow_mut().dark.push(HOST);
    let mut l = line(&shop, &lobby, HOST + 1);
    for ms in 0..15_000 { shop.borrow_mut().now = ms; l.now(ms); l.send(relay::peer(HOST), b"hello"); }
    let calls = shop.borrow().calls.len();
    assert!((8..=11).contains(&calls), "one in a second and a half: {calls}");
    shop.borrow_mut().dark.clear();
    let mut host = line(&shop, &lobby, HOST);
    for ms in 15_000..19_000 { shop.borrow_mut().now = ms; l.now(ms); host.now(ms); l.send(relay::peer(HOST), &[1; 9]); }
    // Somebody whose program is not ours can send what they like.
    let last = shop.borrow().calls.len() - 1;
    shop.borrow_mut().calls[last].to[1].push_back(vec![0; MOST + 1]);
    let (mut b, mut n) = (vec![], 0);
    while host.hear(&mut b).is_some() { assert_eq!(b, [1; 9]); n += 1; }
    assert!(n > 100, "{n}");
}
