//! Nobody there: what the game talks to when no shop's program runs. And for tests a `Town`, where several people in one program find each
//! other's lobbies, so that everything that is built on `Platform` can be tried without an account.

use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Default)]
struct Lobby { places: usize, open: bool, /// In the order they came. The first is the host.
    members: Vec<Who>, notes: BTreeMap<String, String> }
/// What is kept of a person, as an account would.
#[derive(Default)]
struct Person { name: String, told: Vec<Told>, deeds: Vec<Deed>, counts: Vec<(Count, i32)>, doing: Doing, kept: BTreeMap<String, String> }
#[derive(Default)]
struct All { others: Vec<(u64, std::path::PathBuf)>, boards: BTreeMap<String, Vec<(Who, i32, u64)>>, tapes: BTreeMap<u64, String>, people: BTreeMap<u64, Person>, lobbies: BTreeMap<u64, Lobby>, next: u64, #[cfg(not(target_arch = "wasm32"))] net: gem_link::wire::Net }

/// Everybody who can find each other.
#[derive(Clone, Default)]
pub struct Town(Rc<RefCell<All>>);
impl Town {
    pub fn person(&self, name: &str) -> Alone {
        let mut all = self.0.borrow_mut();
        all.next += 1;
        let me = Who(all.next);
        all.people.insert(me.0, Person { name: name.into(), ..Person::default() });
        Alone { town: self.clone(), me, lobby: None, company: true }
    }
    /// The same person at another machine.
    pub fn elsewhere(&self, who: Who) -> Alone { Alone { town: self.clone(), me: who, lobby: None, company: true } }
    pub fn done(&self, who: Who) -> Vec<Deed> { self.0.borrow().people.get(&who.0).map(|p| p.deeds.clone()).unwrap_or_default() }
    pub fn count(&self, who: Who, what: Count) -> i32 { self.0.borrow().people.get(&who.0).and_then(|p| p.counts.iter().find(|c| c.0 == what)).map_or(0, |c| c.1) }
    pub fn doing(&self, who: Who) -> Doing { self.0.borrow().people.get(&who.0).map(|p| p.doing.clone()).unwrap_or_default() }
    /// As if everybody had subscribed to these.
    pub fn lay_out(&self, others: Vec<(u64, std::path::PathBuf)>) { self.0.borrow_mut().others = others; }
    /// What goes from one to another there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn net(&self) -> gem_link::wire::Net { self.0.borrow().net.clone() }
    /// As if they had taken up an invitation, or been handed a line on the keyboard.
    pub fn tell(&self, who: Who, what: Told) { self.0.borrow_mut().tell(who, what); }
}
impl All {
    fn tell(&mut self, who: Who, what: Told) { if let Some(p) = self.people.get_mut(&who.0) { p.told.push(what); } }
    fn tell_all(&mut self, whom: &[Who], what: &Told) { for m in whom { self.tell(*m, what.clone()); } }
}

pub struct Alone { town: Town, me: Who, lobby: Option<LobbyId>, /// Whether there is anybody else in the world.
    company: bool }
impl Alone {
    pub fn nobody(asked: Option<Join>) -> Alone {
        let mut a = Town::default().person("");
        a.company = false;
        if let Some(j) = asked { a.town.tell(a.me, Told::Asked(j, None)); }
        a
    }
}

impl Platform for Alone {
    fn turn(&mut self) -> Vec<Told> { self.town.0.borrow_mut().people.get_mut(&self.me.0).map(|p| std::mem::take(&mut p.told)).unwrap_or_default() }
    fn me(&self) -> Who { self.me }
    fn name(&self, who: Who) -> String { self.town.0.borrow().people.get(&who.0).map(|p| fit(&p.name)).unwrap_or_default() }

    fn open(&mut self, places: u8) {
        self.leave();
        let mut all = self.town.0.borrow_mut();
        if !self.company { return all.tell(self.me, Told::NotOpened(Why::Nobody)); }
        all.next += 1;
        let id = LobbyId(all.next);
        all.lobbies.insert(id.0, Lobby { places: places.max(1) as usize, open: true, members: vec![self.me], notes: BTreeMap::new() });
        all.tell(self.me, Told::Opened(id));
        self.lobby = Some(id);
    }
    fn enter(&mut self, lobby: LobbyId) {
        if self.lobby == Some(lobby) { return; }
        self.leave();
        let mut all = self.town.0.borrow_mut();
        let no = match all.lobbies.get(&lobby.0) {
            None => Some(Why::Gone),
            Some(l) if l.members.len() >= l.places => Some(Why::Full),
            Some(l) if !l.open => Some(Why::Shut),
            Some(_) => None,
        };
        if let Some(why) = no { return all.tell(self.me, Told::NotEntered(why)); }
        let there = all.lobbies[&lobby.0].members.clone();
        all.tell_all(&there, &Told::Came(self.me));
        all.tell(self.me, Told::Entered { lobby, host: there[0] });
        if let Some(l) = all.lobbies.get_mut(&lobby.0) { l.members.push(self.me); }
        self.lobby = Some(lobby);
    }
    fn leave(&mut self) {
        let Some(id) = self.lobby.take() else { return };
        let mut all = self.town.0.borrow_mut();
        let Some(l) = all.lobbies.get_mut(&id.0) else { return };
        let was = l.members[0];
        l.members.retain(|m| *m != self.me);
        let left = l.members.clone();
        if left.is_empty() { all.lobbies.remove(&id.0); return; }
        all.tell_all(&left, &Told::Went(self.me));
        if left[0] != was { all.tell_all(&left, &Told::Host(left[0])); }
    }
    fn members(&self) -> Vec<Who> { self.lobby.and_then(|id| self.town.0.borrow().lobbies.get(&id.0).map(|l| l.members.clone())).unwrap_or_default() }
    fn joinable(&mut self, yes: bool) {
        let Some(id) = self.lobby else { return };
        if let Some(l) = self.town.0.borrow_mut().lobbies.get_mut(&id.0).filter(|l| l.members[0] == self.me) { l.open = yes; }
    }
    fn note(&mut self, key: &str, value: &str) {
        let Some(id) = self.lobby else { return };
        if let Some(l) = self.town.0.borrow_mut().lobbies.get_mut(&id.0).filter(|l| l.members[0] == self.me) { l.notes.insert(key.into(), value.into()); }
    }
    fn noted(&self, key: &str) -> Option<String> { self.town.0.borrow().lobbies.get(&self.lobby?.0)?.notes.get(key).cloned() }
    fn can_invite(&self) -> bool { self.company }
    fn invite(&mut self) {}
    fn courtyard_signs(&self) -> Vec<gem_ui::Rune> {
        let town = self.town.0.borrow();
        town.lobbies.iter().filter_map(|(&lobby, l)| {
            if Some(LobbyId(lobby)) == self.lobby { return None; }
            let mut fields = l.notes.get("courtyard-sign")?.split_whitespace();
            let above = fields.next()? == "1";
            let places = fields.next()?.parse().ok()?;
            let owner = l.members.first()?.0;
            let name = fit(&town.people.get(&owner)?.name);
            let knock = l.notes.get("courtyard").is_some_and(|s| s == "knock");
            Some(gem_ui::Rune { lobby, owner, name, places, above, knock })
        }).collect()
    }
    fn publish_courtyard(&mut self, state: Option<(bool, u32)>, access: gem_ui::CourtyardAccess) {
        let Some(id) = self.lobby else { return };
        let mut town = self.town.0.borrow_mut();
        let Some(l) = town.lobbies.get_mut(&id.0).filter(|l| l.members[0] == self.me) else { return };
        if let Some((above, places)) = state.filter(|_| access != gem_ui::CourtyardAccess::Invite) { l.notes.insert("courtyard-sign".into(), format!("{} {places}", above as u8)); }
        else { l.notes.remove("courtyard-sign"); }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn line(&self, guests: Guests) -> Option<Box<dyn gem_link::Line>> { let end = u16::try_from(self.me.0).ok()?; self.company.then(|| Box::new(Street { wire: self.town.net().end(end), guests }) as Box<dyn gem_link::Line>) }

    fn doing(&mut self, what: &Doing) { if let Some(p) = self.town.0.borrow_mut().people.get_mut(&self.me.0) { p.doing = what.clone(); } }
    fn deeds(&mut self, all: &[Deed]) { if let Some(p) = self.town.0.borrow_mut().people.get_mut(&self.me.0) { for d in all { if !p.deeds.contains(d) { p.deeds.push(*d); } } } }
    fn counts(&mut self, all: &[(Count, i32)]) {
        let mut town = self.town.0.borrow_mut();
        let Some(p) = town.people.get_mut(&self.me.0) else { return };
        for (c, n) in all { match p.counts.iter_mut().find(|o| o.0 == *c) { Some(o) => o.1 = c.best(o.1, *n), None => p.counts.push((*c, *n)) } }
    }
    fn keeps(&self) -> bool { self.company }
    fn kept(&self, name: &str) -> Option<String> { self.town.0.borrow().people.get(&self.me.0)?.kept.get(name).cloned() }
    fn keep(&mut self, name: &str, text: &str) -> bool { self.company && self.town.0.borrow_mut().people.get_mut(&self.me.0).map(|p| p.kept.insert(name.into(), text.into())).is_some() }
    fn now(&self) -> u64 { web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
    fn others(&self) -> Vec<(u64, std::path::PathBuf)> { self.town.0.borrow().others.clone() }
    fn boards(&self) -> bool { self.company }
    fn score(&mut self, board: &str, score: i32, tape: &str) {
        let mut all = self.town.0.borrow_mut();
        all.next += 1;
        let id = all.next;
        let b = all.boards.entry(board.into()).or_default();
        if b.iter().any(|e| e.0 == self.me && e.1 >= score) { return; }
        b.retain(|e| e.0 != self.me);
        b.push((self.me, score, id));
        b.sort_by_key(|e| (-e.1, e.2));
        all.tapes.insert(id, tape.into());
    }
    fn scores(&mut self, board: &str) {
        let mut all = self.town.0.borrow_mut();
        let rows = all.boards.get(board).map(|b| b.iter().take(10).enumerate().map(|(i, e)| Score { who: e.0, place: i as u32 + 1, score: e.1, tape: Some(TapeId(e.2)) }).collect()).unwrap_or_default();
        all.tell(self.me, Told::Scores(Some(rows)));
    }
    fn tape(&mut self, id: TapeId) { let mut all = self.town.0.borrow_mut(); let t = all.tapes.get(&id.0).cloned(); all.tell(self.me, Told::Tape(id, t)); }
    fn pad(&self) -> Option<PadKind> { None }
    fn write(&mut self, _: &str, _: &str, _: u32) -> bool { false }
}
/// In a town the wire between two is always there. As with a shop's, only whoever is in the lobby gets through.
#[cfg(not(target_arch = "wasm32"))]
struct Street { wire: gem_link::wire::Wire, guests: Guests }
#[cfg(not(target_arch = "wasm32"))]
impl gem_link::Line for Street {
    fn now(&mut self, ms: u64) { self.wire.now(ms); }
    fn send(&mut self, to: gem_link::Peer, b: &[u8]) { if let Ok(n) = u16::try_from(to.at) { self.wire.send(gem_link::wire::Net::peer(n), b); } }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<gem_link::Peer> {
        loop { let who = self.wire.hear(into)?.door as u64; if self.guests.lock().is_ok_and(|g| g.contains(&Who(who))) { return Some(gem_link::relay::peer(who)); } }
    }
}
impl Drop for Alone { fn drop(&mut self) { self.leave(); } }
