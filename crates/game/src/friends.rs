//! From a shop's lobby to a party in the game: who has been asked in goes to the lobby first, and from there to whoever leads. The
//! page in the menus asks for it, `platform` finds the friends, and `game` plays.

use crate::game::{Ask, Game};
use crate::platform::{Desk, Join, Told, Why};
use gem_link::session::Me;
use gem_link::tuning::DOOR;
use gem_link::udp::Udp;
use gem_link::{SEATS, dice, relay, rules};
use gem_ui::Party;

/// Under which the account of whoever leads stands on a lobby. The lobby's owner writes it, and need not be the same.
const LEADS: &str = "leads";
/// What a player is known by again who has fallen out.
const KEY: &str = "friend";
/// Whose address was typed last. It is most often the same again.
const TYPED: &str = "friend-at";
const NO_LINE: &str = "There is no way to Steam's relays from here just now.";

#[derive(Default)]
pub struct Friends { /// `--local`: parties on this machine alone, without a shop. For trying things out.
    local: bool, /// `--host`: a game is opened for the house as soon as the program stands.
    host: bool, /// There is a lobby, or one has been asked for.
    within: bool, led: Option<u64>, /// Somebody at an address is being called.
    calls: bool, begun: bool }

fn says(why: &Why) -> String {
    match why {
        Why::Full => "There are four of them already.", Why::Shut => "They are not letting anybody in.", Why::Gone => "Their party is over.", Why::NoLine => "Steam cannot be reached.",
        Why::Version => "Your game and theirs are not the same version. Bring both up to date.", Why::Nobody => "Steam is not running, and without it nobody can be found.", Why::Other(t) => return format!("Steam says: {t}"),
    }.into()
}

impl Friends {
    pub fn new(args: &[String]) -> Friends { Friends { local: args.iter().any(|a| a == "--local"), host: args.iter().any(|a| a == "--host"), ..Friends::default() } }
    /// Once a frame, after the desk's, with what was told there.
    pub fn frame(&mut self, told: &[Told], desk: &mut Desk, g: &mut Game) {
        g.ui.friends.asks = desk.place.can_invite();
        // There always is one: where no shop is, two machines at home still find each other.
        g.ui.friends.can = true;
        if !std::mem::replace(&mut self.begun, true) { g.ui.friends.typed = g.store().get(TYPED).trim().chars().filter(|c| c.is_ascii_digit() || ".:".contains(*c)).take(gem_ui::ADDRESS).collect(); }
        if std::mem::take(&mut self.host) { self.at_home(g); g.ui.show_friends(); }
        if self.calls && g.ui.friends.mates.len() > 1 { self.calls = false; g.ui.friends.note.clear(); }
        for a in g.asks.clone() { if let Ask::Party(p) = a { match p {
            Party::Open => if g.party.is_none() && !self.within { self.opens(desk, g); },
            Party::Host => if g.party.is_none() { self.at_home(g); },
            Party::Go => { let to = g.ui.friends.typed.clone(); self.goes_to(&to, g); }
            Party::Invite => desk.place.invite(),
            Party::As(d) => g.go_as(d),
            Party::Begin => g.go_down(None),
            Party::Leave => { g.part(); self.leaves(desk); }
        } } }
        for t in told { match t {
            Told::Opened(_) => self.joins(desk, g, None),
            Told::Entered { host, .. } => {
                let to = desk.place.noted(LEADS).and_then(|n| n.parse().ok()).unwrap_or(host.0);
                self.joins(desk, g, Some(to));
            }
            Told::NotOpened(why) | Told::NotEntered(why) => { self.within = false; g.ui.friends.note = says(why); }
            Told::Asked(to, _) => {
                desk.asked = None;
                g.part();
                self.leaves(desk);
                g.goes_to_title();
                g.ui.show_friends();
                match to {
                    Join::Lobby(l) => { (self.within, g.ui.friends.note) = (true, "On the way to them.".into()); desk.place.enter(*l); }
                    Join::Address(a) => self.goes_to(a, g),
                }
            }
            _ => {}
        } }
        g.ui.friends.on = self.within || g.party.is_some();
        // Sent away, or the way was lost: the lobby is no use without the party.
        if self.within && self.led.is_some() && g.party.is_none() { self.leaves(desk); }
        // Whoever comes later has to find whoever leads by then.
        if let Some(now) = g.party.as_ref().and_then(|p| { let s = &p.session; if s.reigns() { Some(desk.place.me().0) } else { s.whereabouts(s.host_seat()).and_then(|p| u64::try_from(p.at).ok()) } }) && self.within && self.led != Some(now) {
            self.led = Some(now);
            desk.place.note(LEADS, &now.to_string());
        }
    }
    fn opens(&mut self, desk: &mut Desk, g: &mut Game) {
        g.ui.friends.note.clear();
        if desk.place.can_invite() { self.within = true; return desk.place.open(SEATS as u8); }
        if self.local { self.at_home(g); }
    }
    /// Opens a door in this machine, for the house and nobody else. Only ever because the player has asked for it.
    fn at_home(&mut self, g: &mut Game) {
        match if self.local { Udp::at("127.0.0.1:0") } else { Udp::at_home() } {
            Ok(line) => {
                let at = line.typed();
                g.joins(me("Host", key(g)), Box::new(line), None);
                g.ui.friends.note = match &at { Some(at) => format!("Your friend types {at}"), None => format!("Your friend types the address of this PC, which its network settings say, and :{DOOR}") };
                if let Some(at) = at { g.asks.push(Ask::Print(format!("party: at {at}"))); }
            }
            Err(e) => g.ui.friends.note = format!("This PC opens no door: {e}"),
        }
    }
    fn goes_to(&mut self, at: &str, g: &mut Game) {
        let Some(to) = Udp::find(at) else { g.ui.friends.note = "That is no address in this house. It looks like 192.168.1.7".into(); return };
        match Udp::to(to) {
            Ok(line) => {
                g.store().put(TYPED, at.trim());
                g.joins(me("Guest", key(g)), Box::new(line), Some(to));
                (self.calls, g.ui.friends.note) = (true, format!("Calling {}. If nobody answers, the other PC may be asking whether the game is allowed in the network.", at.trim()));
            }
            Err(e) => g.ui.friends.note = format!("This PC opens no door: {e}"),
        }
    }
    /// In the lobby: now the line to whoever is in it.
    fn joins(&mut self, desk: &mut Desk, g: &mut Game, to: Option<u64>) {
        g.part();
        g.hangs_up();
        self.led = None;
        let Some(line) = desk.place.line(desk.guests.clone()) else { self.leaves(desk); g.ui.friends.note = NO_LINE.into(); return };
        let name = desk.place.name(desk.place.me());
        g.joins(me(if name.is_empty() { "Somebody" } else { &name }, key(g)), line, to.map(relay::peer));
        g.ui.show_friends();
    }
    fn leaves(&mut self, desk: &mut Desk) { if self.within { desk.place.leave(); } (self.within, self.led) = (false, None); }
}
/// By this a player who has fallen out is known again.
fn key(g: &Game) -> u64 { g.store().get(KEY).trim().parse().ok().unwrap_or_else(|| { let n = dice(); g.store().put(KEY, &n.to_string()); n }) }
fn me(name: &str, key: u64) -> Me { Me { name: name.into(), delver: Default::default(), key, rules: rules(), dice: dice() } }
