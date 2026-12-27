//! From a shop's lobby to a party in the game: who has been asked in goes to the lobby first, and from there to whoever leads. The
//! page in the menus asks for it, `platform` finds the friends, and `game` plays.

use crate::game::{Ask, Game};
use crate::platform::{Desk, Join, LobbyId, Told, Why};
use gem_link::session::{Me, Opens};
use gem_link::tuning::DOOR;
use gem_link::udp::Udp;
use gem_link::{SEATS, dice, relay, rules};
use gem_ui::Party;

/// Under which the account of whoever leads stands on a lobby. The lobby's owner writes it, and need not be the same.
const LEADS: &str = "leads";
const COURTYARD: &str = "courtyard";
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
    calls: bool, begun: bool, opening: bool, socket: bool, published: Option<(bool, u32)>, next_signs: f32, target: Option<LobbyId>, from_sign: bool, invites_only: bool }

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
            Party::Leave => {
                if !g.return_to_solo_courtyard() { g.part(); }
                self.socket = false;
                self.leaves(desk);
            }
            Party::Socket => self.socket(desk, g),
            Party::Cross(id) => self.cross(LobbyId(id), true, desk, g),
            Party::TellWhenBack(owner) => {
                let watch = &mut g.ui.channel.watch;
                if let Some(i) = watch.iter().position(|&id| id == owner) { watch.remove(i); }
                else if watch.len() < 12 { watch.push(owner); }
            }
            Party::CourtyardAccess => if g.ui.channel.can_choose_access { self.invites_only = !self.invites_only; },
            Party::SendVisitorsHome => if g.hosts_courtyard() && g.ui.channel.can_dismiss {
                self.shut_socket(g);
                g.sends_visitors_home();
            },
            Party::ShutChannel => {
                if g.ui.channel.crossing || self.opening {
                    if g.ui.channel.crossing { g.part(); }
                    self.leaves(desk);
                    g.ui.channel.crossing = false;
                }
                g.ui.shut_channel();
            }
        } } }
        for t in told { match t {
            Told::Opened(_) if std::mem::take(&mut self.opening) => self.opens_courtyard(desk, g),
            Told::Opened(_) if self.within && self.target.is_none() => self.joins(desk, g, None),
            Told::Entered { lobby, host } if self.within && self.target == Some(*lobby) => {
                self.target = None;
                let to = desk.place.noted(LEADS).and_then(|n| n.parse().ok()).unwrap_or(host.0);
                if desk.place.noted(COURTYARD).as_deref() == Some("1") {
                    if !Self::can_cross(g) { self.failed(desk, g, "Return to your courtyard to cross."); continue; }
                    g.hangs_up();
                    let Some(line) = desk.place.line(desk.guests.clone()) else { self.failed(desk, g, NO_LINE); continue; };
                    let who = me(desk.place.name(desk.place.me()).as_str(), key(g));
                    self.led = Some(to);
                    g.crosses(who, line, relay::peer(to));
                } else if self.from_sign {
                    self.failed(desk, g, "They started a party at the title screen.");
                } else {
                    g.ui.channel.crossing = false;
                    g.ui.shut_channel();
                    self.joins(desk, g, Some(to));
                }
            }
            Told::NotOpened(why) if self.within && self.target.is_none() => self.failed(desk, g, &says(why)),
            Told::NotEntered(why) if self.target.is_some() => {
                if !self.from_sign && matches!(why, Why::Gone) && !Self::can_cross(g) {
                    g.goes_to_title();
                    g.ui.shut_channel();
                    g.ui.show_friends();
                }
                self.failed(desk, g, &says(why));
            }
            Told::Asked(to, _) => {
                desk.asked = None;
                match to {
                    Join::Lobby(l) => self.cross(*l, false, desk, g),
                    Join::Address(a) => {
                        g.part();
                        self.leaves(desk);
                        g.goes_to_title();
                        g.ui.show_friends();
                        self.goes_to(a, g);
                    }
                }
            }
            Told::Went(who) => g.visitor_left_lobby(relay::peer(who.0)),
            Told::Host(who) if *who == desk.place.me() && !g.hosts_courtyard() && desk.place.noted(COURTYARD).as_deref() == Some("1") => desk.place.joinable(false),
            _ => {}
        } }
        g.ui.friends.on = self.within || g.party.is_some();
        self.channel(desk, g);
        // Sent away, or the way was lost: the lobby is no use without the party.
        if self.within && self.led.is_some() && g.party.is_none() { self.leaves(desk); }
        // Whoever comes later has to find whoever leads by then.
        if let Some(now) = g.party.as_ref().and_then(|p| { let s = &p.session; if s.reigns() { Some(desk.place.me().0) } else { s.whereabouts(s.host_seat()).and_then(|p| u64::try_from(p.at).ok()) } }) && self.within && self.led != Some(now) {
            self.led = Some(now);
            desk.place.note(LEADS, &now.to_string());
        }
    }
    fn channel(&mut self, desk: &mut Desk, g: &mut Game) {
        let steam = desk.place.can_invite();
        let host = g.hosts_courtyard();
        let safe = g.world.as_ref().is_some_and(|w| w.is_above() && w.phase == gem_core::Phase::Play);
        let above = g.world.as_ref().is_some_and(|w| w.on_courtyard());
        let room = g.world.as_ref().is_some_and(|w| w.courtyard_arrival().is_some());
        // A new host lends the same world on the first shared tick.
        let state = (self.socket && host).then(|| (above, if room { (SEATS as u32).saturating_sub(desk.place.members().len() as u32) } else { 0 }));
        if self.published != state {
            desk.place.publish_courtyard(state.filter(|_| !self.invites_only));
            desk.place.joinable(state.is_some_and(|(above, _)| above));
            self.published = state;
        }
        let mut notice = None;
        let c = &mut g.ui.channel;
        c.open = self.socket && host;
        c.opening = self.opening;
        c.can_host = steam && c.near && (host || g.party.is_none() && !self.within);
        c.can_visit = steam && g.party.is_none() && !self.opening && (safe || g.world.is_none());
        c.invite_only = self.invites_only;
        c.can_choose_access = c.can_host && !host && !self.opening;
        c.can_dismiss = c.can_host && host && g.party.as_ref().is_some_and(|p| !p.session.alone());
        if (c.shown || !c.watch.is_empty()) && !c.crossing && g.time >= self.next_signs {
            self.next_signs = g.time + 0.6;
            let mut signs = desk.place.courtyard_signs();
            signs.sort_by_key(|r| (r.owner, r.lobby));
            signs.dedup_by_key(|r| r.owner);
            for sign in &signs {
                if sign.above && sign.places > 0 && let Some(i) = c.watch.iter().position(|&id| id == sign.owner) {
                    c.watch.remove(i);
                    c.note = format!("{}'s courtyard is ready.", sign.name);
                    notice = Some(c.note.clone());
                }
            }
            c.runes.retain_mut(|rune| {
                let Some(i) = signs.iter().position(|r| r.owner == rune.owner) else { return false; };
                *rune = signs.remove(i);
                true
            });
            c.runes.extend(signs.into_iter().take(6_usize.saturating_sub(c.runes.len())));
        }
        if let Some(notice) = notice { g.ui.say(&notice); }
        if host && !self.socket && g.return_to_solo_courtyard() { self.leaves(desk); }
    }

    fn socket(&mut self, desk: &mut Desk, g: &mut Game) {
        if self.opening || !g.ui.channel.can_host { return; }
        g.ui.channel.note.clear();
        if g.hosts_courtyard() {
            if self.socket { self.shut_socket(g); }
            else {
                self.socket = true;
                if let Some(p) = &mut g.party { p.session.opens = Opens::Courtyard; }
            }
            return;
        }
        self.opening = true;
        self.within = true;
        desk.place.open_courtyard(SEATS as u8, self.invites_only);
    }

    fn shut_socket(&mut self, g: &mut Game) {
        self.socket = false;
        if let Some(p) = &mut g.party { p.session.opens = Opens::Never; }
    }

    fn opens_courtyard(&mut self, desk: &mut Desk, g: &mut Game) {
        g.hangs_up();
        let Some(line) = desk.place.line(desk.guests.clone()) else { return self.failed(desk, g, NO_LINE); };
        let who = me(&desk.place.name(desk.place.me()), key(g));
        if !g.opens_courtyard(who, line) { return self.failed(desk, g, "Return to the courtyard socket to open your door."); }
        self.socket = true;
        desk.place.note(COURTYARD, "1");
        desk.place.note(LEADS, &desk.place.me().0.to_string());
    }

    fn can_cross(g: &Game) -> bool {
        !g.lab && g.waiting.is_none() && g.world.as_ref().is_none_or(|w| w.on_courtyard())
    }

    fn cross(&mut self, lobby: LobbyId, from_sign: bool, desk: &mut Desk, g: &mut Game) {
        if self.opening || g.party.is_some() || g.ui.channel.crossing {
            g.ui.say("Leave your current company before crossing.");
            return;
        }
        if from_sign && !Self::can_cross(g) {
            g.ui.say("Return to your courtyard to cross.");
            return;
        }
        self.within = true;
        self.target = Some(lobby);
        self.from_sign = from_sign;
        g.ui.channel.crossing = true;
        g.ui.channel.note.clear();
        g.ui.show_channel();
        desk.place.enter(lobby);
    }

    fn failed(&mut self, desk: &mut Desk, g: &mut Game, why: &str) {
        self.leaves(desk);
        self.opening = false;
        g.ui.channel.crossing = false;
        g.ui.channel.note = why.into();
        g.ui.friends.note = why.into();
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
    fn leaves(&mut self, desk: &mut Desk) {
        if self.published.take().is_some() { desk.place.publish_courtyard(None); }
        if self.within { desk.place.leave(); }
        (self.within, self.led, self.socket, self.opening, self.target) = (false, None, false, false, None);
    }
}
/// By this a player who has fallen out is known again.
fn key(g: &Game) -> u64 { g.store().get(KEY).trim().parse().ok().unwrap_or_else(|| { let n = dice(); g.store().put(KEY, &n.to_string()); n }) }
fn me(name: &str, key: u64) -> Me { Me { name: name.into(), delver: Default::default(), key, rules: rules(), dice: dice() } }
