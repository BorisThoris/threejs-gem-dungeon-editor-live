//! A run that several play. The session moves the world: this hands it what the player does, shows the world between its steps, and
//! lets nothing here write to it but by way of the session. Nothing stands still for one of them, no menu and no blow; and no run of
//! one's own is touched: what was saved before is there afterwards.

use super::*;
use gem_core::mate::Mate as Fellow;
use gem_link::world::Together as Table;
use gem_link::packet::State;
use gem_link::session::{Me, Opens, Told};
use gem_link::{Line, Peer, SEATS, Session};
use gem_ui::{Is, Mate};

/// Seconds of steps that are made up for after a picture that took long. The session makes up for the rest.
const BEHIND: f32 = 0.1;
/// Everybody waits this long for somebody before the player is told, in milliseconds.
const TELLS: u64 = 400;
/// A line is kept so long after goodbye, for that to get out.
const LINGERS: f64 = 700.;

pub(super) struct LeftCourtyard {
    world: World, view: View, paused: bool, over: bool,
    day: Option<u32>, dives: u32, taken: i32,
    tape: Option<Recorder>, ears: Option<gem_talk::Ears>, voice: crate::yard_voice::YardVoice,
}

pub struct Together { pub session: Session<Table>, line: Box<dyn Line>, table: Option<Table>, now: f64, pub(super) owed: f32, /// How often the world has been another all of a sudden.
    mends: u32, /// The others know how much of a wound this player wants to feel.
    bites: bool, courtyard_owner: bool, crossed_at: [u32; SEATS], host_label: Option<String>, /// Who plays here when nobody does: one that waits for the others.
    bot: Option<Fellow> }
impl Together {
    /// The last sum of the whole dungeon, and after which step.
    pub fn sum(&self) -> Option<(u32, u64)> { self.table.as_ref()?.marks.last().copied() }
    /// For whoever holds two machines against each other. Without its world while that is shown.
    pub fn table(&mut self) -> Option<&mut Table> { self.table.as_mut() }
}

impl Game {
    /// Begins a party with nobody else in it yet, or knocks at somebody's. There is no world until it goes down.
    pub fn joins(&mut self, mut who: Me, line: Box<dyn Line>, host: Option<Peer>) {
        self.part();
        self.goes_to_title();
        who.delver = self.records.last_delver.unwrap_or_default();
        let mut session = match host { None => Session::host(who), Some(to) => Session::guest(who, to) };
        session.opens = Opens::Always;
        self.party = Some(Box::new(Together { session, line, table: None, now: 0., owed: 0., mends: 0, bites: false, courtyard_owner: false, crossed_at: [0; SEATS], host_label: None, bot: None }));
        self.ui.friends.note.clear();
    }
    pub fn opens_courtyard(&mut self, mut who: Me, line: Box<dyn Line>, policy: Opens) -> bool {
        // What the tools have changed is no run, and is not to be written down as one.
        if self.party.is_some() || self.tools.run || !self.world.as_ref().is_some_and(World::at_courtyard_socket) { return false; }
        self.leave();
        let Some(world) = self.world.take() else { return false; };
        who.delver = world.delver;
        let mut session = Session::host(who);
        session.opens = policy;
        self.party = Some(Box::new(Together { session, line, table: Some(Table::from_courtyard(world)), now: 0., owed: 0., mends: 0, bites: false, courtyard_owner: true, crossed_at: [0; SEATS], host_label: None, bot: None }));
        self.pending = Input::default();
        true
    }

    pub fn crosses(&mut self, mut who: Me, line: Box<dyn Line>, host: Peer, knock: bool, host_label: String) {
        // Whoever comes back is to find the run, and not what the tools have made of it.
        if self.tools.run { self.again(); }
        self.leave();
        self.crossing_home = self.world.take().map(|world| LeftCourtyard {
            world, view: self.view, paused: self.paused, over: self.over, day: self.day, dives: self.dives, taken: self.taken,
            tape: self.tape.take(), ears: self.ears.take(), voice: std::mem::take(&mut self.yard_voice),
        });
        who.delver = self.records.last_delver.unwrap_or_default();
        let mut session = if knock { Session::courtyard_guest(who, host) } else { Session::guest(who, host) };
        session.opens = Opens::Never;
        self.party = Some(Box::new(Together { session, line, table: None, now: 0., owed: 0., mends: 0, bites: false, courtyard_owner: false, crossed_at: [0; SEATS], host_label: Some(host_label), bot: None }));
        self.pending = Input::default();
    }

    pub fn hosts_courtyard(&self) -> bool { self.party.as_ref().is_some_and(|p| p.courtyard_owner) }

    pub fn closes_courtyard(&mut self) {
        if let Some(p) = self.party.as_mut().filter(|p| p.courtyard_owner) {
            p.session.opens = Opens::Never;
            p.session.cancel_courtyard_knocks(&mut *p.line);
        }
    }

    pub fn sends_visitors_home(&mut self) {
        if let Some(p) = self.party.as_mut().filter(|p| p.courtyard_owner) {
            for seat in 1..SEATS { p.session.send_off(seat, &mut *p.line); }
        }
    }

    pub fn visitor_left_lobby(&mut self, peer: Peer) {
        if let Some(p) = self.party.as_mut().filter(|p| p.courtyard_owner)
            && let Some(seat) = (1..SEATS).find(|&k| p.session.whereabouts(k) == Some(peer)) {
            p.session.send_off(seat, &mut *p.line);
        }
    }

    pub fn return_to_solo_courtyard(&mut self) -> bool {
        if !self.party.as_ref().is_some_and(|p| p.courtyard_owner && p.session.alone()) || !self.world.as_mut().is_some_and(World::close_courtyard_party) { return false; }
        let world = self.world.take();
        self.part();
        self.world = world;
        self.due = true;
        self.save();
        true
    }

    pub(super) fn write_courtyard(&mut self) {
        let Some(world) = self.world.as_ref().and_then(World::courtyard_owner_copy) else { return };
        let text = world.save_exact();
        if text.is_empty() || !self.store.put(&self.worlds.run(), &text) { return; }
        self.saved = text;
        self.below = false;
        self.home = world.home;
        self.store.put(&self.worlds.above(), &self.home.to_text());
    }

    /// A run of one's own is written down and waits.
    pub fn goes_to_title(&mut self) {
        if self.world.is_none() { return; }
        if !self.lab { self.leave(); }
        self.tape();
        (self.world, self.lab, self.paused, self.writes) = (None, false, false, None);
    }
    /// The host's word: down they go. Whoever comes later comes in beside them.
    pub fn go_down(&mut self, seed: Option<u32>) {
        let seed = seed.unwrap_or_else(any_seed);
        let Some(p) = &mut self.party else { return };
        if !p.session.reigns() || p.table.is_some() { return; }
        let me = p.session.who(p.session.seat()).map_or(Delver::default(), |w| w.1);
        let mut table = if self.hub { Table::in_courtyard(seed, me) } else { Table::new(seed, me) };
        // Whoever comes later is given the dungeon as it is, and that with it.
        if self.breaks { gem_link::Party::does(&mut table, 0, &Between::Breaks); }
        p.table = Some(table);
    }
    pub fn go_as(&mut self, delver: Delver) { if let Some(p) = &mut self.party { p.session.ready(delver, true); } self.records.last_delver = Some(delver); }
    /// Goodbye. The others go on.
    pub fn part(&mut self) {
        if self.hosts_courtyard() { self.write_courtyard(); }
        let Some(mut p) = self.party.take() else { return };
        if p.courtyard_owner { p.session.cancel_courtyard_knocks(&mut *p.line); }
        p.session.leave(&mut *p.line);
        self.parting = Some((p.line, p.now, p.now + LINGERS));
        if p.table.is_some() || self.world.is_some() { self.world = None; self.paused = false; }
        if let Some(h) = self.crossing_home.take() {
            (self.world, self.view, self.paused, self.held, self.owed, self.alpha) = (Some(h.world), h.view, h.paused, 0., 0., 1.);
            (self.over, self.day, self.dives, self.taken) = (h.over, h.day, h.dives, h.taken);
            (self.tape, self.ears, self.yard_voice) = (h.tape, h.ears, h.voice);
            self.pending = Input::default();
        }
        self.ui.friends.mates.clear();
        self.ui.friends.waits.clear();
    }
    /// The breath of a blow, of so many seconds, as if one had just landed: for trying what it does.
    pub fn holds(&mut self, seconds: f32) { self.held = seconds; }
    /// Lets go of the line of the last party at once: there can only be one.
    pub fn hangs_up(&mut self) { self.parting = None; }

    /// What a menu asks for, if it is the party's. True when nobody else is to see to it.
    pub(super) fn party_acts(&mut self, a: &Action) -> bool {
        let Some(p) = &mut self.party else { return false };
        // When a run is over any of them may say that there is another: the first who does is heard, by all at the same step.
        let again = match a { Action::Start { seed, .. } if self.over && p.table.is_some() => Some(Between::Anew(seed.unwrap_or_else(any_seed))), _ => None };
        if let Some(b) = again.or_else(|| between(a)) {
            if !p.session.does(b) { self.ui.say("Not now: the others do not hear you."); }
            else if matches!(a, Action::Unarmed | Action::SheathLoadout | Action::AssignLoadout(..)) {
                self.ui.ready = None;
                if matches!(a, Action::Unarmed) { self.paused = false; }
            }
            return true;
        }
        // Leaving the party is not the end of the run of one's own that waits.
        if matches!(a, Action::Start { .. } | Action::Resume | Action::Quit) { self.part(); }
        matches!(a, Action::Quit)
    }

    /// In the place of `step`.
    pub(super) fn step_party(&mut self, dt: f32, hands: &Hands) {
        let Some(mut p) = self.party.take() else { return };
        let playing = !self.in_channel() && self.playing();
        if let Some(w) = &self.world {
            if playing && self.bot.is_none() && w.player.act != Act::Dead { turn(&mut self.view, hands.look); }
            if playing && self.bot.is_none() && hands.input.use_ && w.bench_asks().is_some() { self.pending = Input::default(); self.paused = true; self.ui.open_forge(); }
            else { self.pending = pressed(w, &self.view, &self.pending, hands, playing, self.settings.assist); }
        }
        p.now += dt as f64 * 1000.;
        p.owed = (p.owed + dt * p.session.pace()).min(BEHIND.max(dt));
        let (mut moved, mut still, mut given, mut returned) = (false, true, false, false);
        while p.owed >= DT {
            p.owed -= DT;
            let was = self.world.as_ref().map(|w| (w.floor.which(), w.time, matches!(w.phase, Phase::Won | Phase::Lost)));
            let was_below = self.world.as_ref().is_some_and(|w| !w.is_above());
            if let Some(w) = &self.world {
                if self.bot.is_some() { self.pending = p.bot.get_or_insert_with(|| Fellow::new(true)).play(w); }
                let bites = self.settings.wounds;
                if w.player.wounds.bites == bites { p.bites = false; } else if !p.bites { p.bites = p.session.does(Between::Wounds(bites)); }
            }
            if let (Some(t), Some(w)) = (&mut p.table, self.world.take()) { t.back(w); }
            let start = self.trace.as_ref().map(|_| web_time::Instant::now());
            let went = p.session.turn(p.now as u64, &mut *p.line, &mut p.table, &self.pending);
            if let (Some(t), Some(start)) = (&mut self.trace, start) { t.party(start, went.steps, p.session.at()); }
            #[cfg(feature = "diagnostics")] { self.evidence.steps += went.steps; }
            self.world = p.table.as_mut().filter(|t| t.has_seat(p.session.seat())).and_then(|t| t.lend(p.session.seat()));
            // What was pressed is with the session now.
            if went.steps > 0 && let (Some(s), Some(w)) = (&mut self.shock, &self.world) { s.beat(w, false); }
            self.pending = still_down(&self.pending, &hands.press, playing && self.bot.is_none());
            given = true;
            p.mends += went.anew as u32;
            still = went.steps == 0;
            if let Some(w) = self.world.as_ref().filter(|_| !still) { self.far.extend(w.heard_through()); }
            moved |= !still;
            let Some(w) = &mut self.world else { continue };
            // Time goes back only with another run, or for whoever was mended; and that is the same run, which was not over.
            let anew = was.is_some_and(|(which, time, over)| w.time < time && (over || w.floor.which().seed != which.seed));
            p.mends += (anew && !went.anew) as u32;
            if anew { p.bot = None; }
            // It is another floor to whoever has drawn the last one, however alike they are.
            if went.anew || anew { for _ in 0..p.mends { w.floor.made_anew(); } }
            let there = w.floor.place;
            returned |= p.courtyard_owner && was_below && w.on_courtyard();
            let crossed = self.ui.channel.crossing && p.session.plays() && !w.left(p.session.seat());
            if crossed {
                self.ui.channel.crossing = false;
                self.ui.channel.waiting = false;
                self.close_channel();
                if let Some(name) = p.host_label.take() {
                    let note = if name.is_empty() { "The keeper remembers your last crossing.".into() } else { format!("Last visit · {name}'s courtyard") };
                    self.store.put("courtyard-memento", &note);
                    self.ui.channel.memento = note;
                }
                self.arrives();
            } else if (was.is_none() && !p.courtyard_owner && !self.ui.channel.crossing) || anew { self.arrives(); }
            else if was.is_some_and(|b| b.0.place != there && !(w.links().joins(b.0.place, there) && w.player.vz != 0.)) { self.view = View { yaw: w.player.face, pitch: 0. }; }
            else if self.bot.is_some() && !still { self.view = follow(self.view, w.player.face); }
        }
        // What is kept down is asked for again with the next picture, and may have been let go of by then.
        if given { self.pending = still_down(&self.pending, &Press::default(), false); }
        // While everybody waits nothing moves, not even between two steps.
        self.alpha = if still { self.alpha.max((p.owed / DT).clamp(0., 1.)) } else { (p.owed / DT).clamp(0., 1.) };
        let at = p.session.at();
        self.events.extend(p.session.events().into_iter().filter(|e| {
            let Some((step, k)) = e.crossing() else { return true; };
            let Some(last) = p.crossed_at.get_mut(k).filter(|last| **last < step) else { return false; };
            *last = step;
            at.saturating_sub(step) <= 42 && self.world.as_ref().is_some_and(|w| w.on_courtyard() && w.stands(k))
        }));
        #[cfg(feature = "diagnostics")] {
            self.evidence.tick = p.session.at() as u64;
            self.evidence.session = Some((p.session.seat(), p.session.at(), p.mends, p.sum()));
        }
        let out = self.party_tells(&mut p);
        self.party = Some(p);
        if returned { self.write_courtyard(); }
        if moved && let Some(w) = &self.world {
            if let Some(e) = &mut self.ears { e.step(w); }
            if self.records.learnt.watch(w) | self.records.odd.watch(w) { self.store.put("records", &self.records.to_text()); }
        }
        self.ends();
        if let Some(why) = out {
            self.part();
            self.ui.channel.crossing = false;
            self.ui.channel.waiting = false;
            self.ui.channel.note = why.into();
            self.ui.say(why);
            self.ui.friends.note = why.into();
        }
    }
    /// The first sight of their dungeon.
    fn arrives(&mut self) {
        let Some(w) = &self.world else { return };
        self.view = View { yaw: w.player.face, pitch: 0. };
        self.ears = Some(gem_talk::Ears::new(w.seed, self.records.runs, gem_talk::Said::read(&self.records.said)));
        (self.dives, self.taken) = (w.ways.dives, w.stats.taken);
        (self.paused, self.lab, self.over, self.held, self.tape, self.day) = (false, false, false, 0., None, None);
        self.tools.rest();
        self.records.runs += 1;
        self.records.counted = 0;
        self.store.put("records", &self.records.to_text());
    }
    /// What the session has to tell, as words; and why it is over, if it is.
    fn party_tells(&mut self, p: &mut Together) -> Option<&'static str> {
        let s = &mut p.session;
        let mut out = None;
        let told = s.told();
        let name = |k: usize| s.who(k).map_or("Somebody", |w| w.0).to_string();
        for t in told { match t {
            Told::WaitingForHost => self.ui.channel.waiting = true,
            Told::Came(k) if k != s.seat() => self.ui.say(&format!("{} is here.", name(k))),
            Told::Back(k) if k != s.seat() => self.ui.say(&format!("{} is back.", name(k))),
            Told::Away(k) if k != s.seat() => self.ui.say(&format!("{} is not heard any more, and stands still.", name(k))),
            Told::Went(_) => self.ui.say("One of you has left."),
            Told::Reigns(k) if k == s.seat() => self.ui.say("Whoever led has gone. You lead now."),
            Told::Reigns(k) => self.ui.say(&format!("Whoever led has gone. {} leads now.", name(k))),
            Told::Out(why) => out = Some(why.says()),
            // Two that have parted are mended by themselves. It is for whoever looks for the fault.
            Told::Parted { from, to, parts, .. } => self.asks.push(Ask::Print(format!("party: not the same between steps {from} and {to}: {parts:?}"))),
            _ => {}
        } }
        self.ui.friends.mates = (0..SEATS).filter_map(|k| s.who(k).map(|w| Mate { name: w.0.into(), delver: w.1, is: match w.2 { State::Plays => Is::Here, State::Coming if p.table.is_none() => Is::Here, State::Coming => Is::Coming, State::Away => Is::Away }, leads: k == s.host_seat(), me: k == s.seat(), seat: k })).collect();
        self.ui.friends.waits = s.waits().filter(|w| w.1 > TELLS).map(|w| (0..SEATS).filter(|k| w.0 >> k & 1 == 1 && *k != s.seat()).map(name).collect::<Vec<_>>().join(" and ")).unwrap_or_default();
        out
    }
    /// Every picture, party or not.
    pub(super) fn party_lingers(&mut self, dt: f32) {
        if let Some((line, now, until)) = &mut self.parting { *now += dt as f64 * 1000.; line.now(*now as u64); if now >= until { self.parting = None; } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_link::wire::{Bad, Net};

    /// One of two machines, with a screen of its own that shows so many pictures a second.
    struct Seat { g: Game, hz: f64, due: f64, off: bool, hits: u32, marks: Vec<(u32, u64)> }
    impl Seat {
        fn frame(&mut self, input: Input) {
            self.g.frame((1. / self.hz) as f32, &Hands { input, look: (0., 0.), press: Default::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
            self.hits += self.g.events.drain(..).filter(|e| matches!(e.kind, Ev::Hit | Ev::Kill | Ev::Hurt)).count() as u32;
            assert!(!self.g.asks.iter().any(|a| matches!(a, Ask::Print(_))), "they have parted: {:?}", self.g.asks);
            if let Some(m) = self.g.party.as_ref().and_then(|p| p.sum()) && self.marks.last() != Some(&m) { self.marks.push(m); }
        }
        fn at(&self) -> u32 { self.g.party.as_ref().unwrap().session.at() }
    }
    /// So many seconds, each picture at its own time.
    fn run(all: &mut [Seat; 2], now: &mut f64, seconds: f64, mut each: impl FnMut(usize, &mut Seat) -> Input) {
        let end = *now + seconds;
        loop {
            let k = (all[1].due < all[0].due) as usize;
            if all[k].due >= end { *now = end; return; }
            all[k].due += 1. / all[k].hz;
            if all[k].off { continue; }
            let i = each(k, &mut all[k]);
            all[k].frame(i);
        }
    }
    fn two(hz: [f64; 2], bots: bool) -> ([Seat; 2], f64) {
        let net = Net::new(3, Bad { delay: 35., uneven: 20., loses: 0.02, doubles: 0.02 });
        let who = |n: u64| Me { name: format!("Player {n}"), delver: Delver::default(), key: 50 + n, rules: 7, dice: 9 + n };
        let mut all = [0, 1].map(|k: u16| {
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            g.hub = false;
            g.joins(who(k as u64), Box::new(net.end(k)), (k == 1).then(|| Net::peer(0)));
            Seat { g, hz: hz[k as usize], due: k as f64 * 0.003, off: false, hits: 0, marks: vec![] }
        });
        let mut now = 0.;
        run(&mut all, &mut now, 3., |_, _| Input::default());
        all[0].g.go_down(Some(25));
        run(&mut all, &mut now, 3., |_, _| Input::default());
        assert!(all.iter().all(|s| s.g.world.as_ref().is_some_and(|w| w.seats() == 2)), "both are down");
        if bots { for s in &mut all { s.g.bot = Some(Bot::new(true)); } }
        (all, now)
    }

    /// Neither whoever comes in by the crystal nor whoever leaves by it has to do with what the tools have made of a run.
    #[test]
    fn what_the_tools_have_changed_stays_out_of_every_party() {
        struct Nobody;
        impl Line for Nobody { fn send(&mut self, _: Peer, _: &[u8]) {} fn hear(&mut self, _: &mut Vec<u8>) -> Option<Peer> { None } }
        let me = || Me { name: "Ann".into(), delver: Delver::default(), key: 5, rules: 7, dice: 9 };
        let changed = || {
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            g.hub = true;
            g.start(Delver::default(), Some(7));
            g.world.as_mut().unwrap().lab_stand(58.5, 53.5);
            let look = |g: &mut Game| g.frame(0., &Hands { input: Input::default(), look: (0., 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
            look(&mut g);
            assert!(g.world.as_ref().unwrap().at_courtyard_socket());
            assert!(g.tool(gem_ui::Tool::Panel));
            look(&mut g);
            assert!(g.tool(gem_ui::Tool::Hold));
            look(&mut g);
            assert!(g.lab && g.tools.run && g.world.as_ref().unwrap().at_courtyard_socket());
            g.world.as_mut().unwrap().player.max_lives = 77;
            g
        };
        let mut g = changed();
        assert!(!g.opens_courtyard(me(), Box::new(Nobody), Opens::Always) && g.party.is_none() && g.lab);
        let mut g = changed();
        g.crosses(me(), Box::new(Nobody), Peer::default(), false, String::new());
        g.part();
        assert!(!g.lab && !g.tools.run && g.world.as_ref().unwrap().player.max_lives < 77, "home again, to the run as it was");
    }

    /// Whatever can be pressed is in one step of the rules when it is tapped, however long the picture is that it was tapped in; and
    /// what can be kept down is in every step for as long. Alone, and in a party.
    #[test]
    fn whatever_is_pressed_lasts_as_long_at_any_rate() {
        use gem_core::tape::{Entry, Given};
        type Does = fn(&mut Input);
        struct Nobody;
        impl Line for Nobody { fn send(&mut self, _: Peer, _: &[u8]) {} fn hear(&mut self, _: &mut Vec<u8>) -> Option<Peer> { None } }
        let all: [(&str, Does); 20] = [("attack", |i| i.attack = true), ("offhand", |i| i.offhand = true), ("offhand draw", |i| (i.offhand, i.offhand_draw) = (true, true)), ("heavy", |i| i.heavy = true), ("power", |i| i.power = true), ("kick", |i| i.kick = true), ("use", |i| i.use_ = true), ("lamp", |i| i.lamp = true),
            ("bar", |i| i.bar = true), ("mark", |i| i.mark = true), ("drop key", |i| i.drop_key = true), ("bag", |i| i.bag = true), ("next", |i| i.next = true), ("prev", |i| i.prev = true), ("slot", |i| i.slot = 1),
            ("toss", |i| (i.slot, i.toss) = (1, true)), ("a word to the staff", |i| i.bench = 9), ("reload", |i| i.bench = 16), ("fire", |i| i.bench = 1), ("stow for fists", |i| i.loadout = 4)];
        // What is pressed, without where one looks and goes.
        let only = |i: Input| Given::from(&Input { mx: 0., my: 0., aim: None, pitch: 0., sprint: false, ..i });
        for hz in [15, 30, 60, 144, 240] { for party in [false, true] { for (k, (name, does)) in all.iter().enumerate() { for keeps in [false, true] {
            if keeps && k > 4 { continue; }
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            g.hub = false;
            let frame = |g: &mut Game, down: bool| {
                let mut input = Input::default();
                if down { does(&mut input); }
                let press = Press { blow: keeps && input.attack, combat: keeps && input.combat, offhand: keeps && input.offhand, heavy: keeps && input.heavy, power: keeps && input.power, ..Default::default() };
                g.frame(1. / hz as f32, &Hands { input, look: (0., 0.), press, device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
            };
            if party {
                g.joins(Me { name: "Ann".into(), delver: Delver::default(), key: 5, rules: 7, dice: 9 }, Box::new(Nobody), None);
                g.party.as_mut().unwrap().table = Some(Table::taped(25, Delver::default()));
            } else { g.record(true); g.start(Delver::Ratcatcher, Some(25)); }
            for _ in 0..hz { frame(&mut g, false); }
            for i in 0..hz { frame(&mut g, if keeps { i * 5 < hz * 2 } else { i == hz / 5 }); }
            let given: Vec<Given> = if party {
                let mut p = g.party.take().unwrap();
                let t = p.table.as_mut().unwrap();
                if let Some(w) = g.world.take() { t.back(w); }
                let tape = t.tape.take().unwrap();
                let mut again = gem_link::world::Again::new(&tape).unwrap();
                std::iter::from_fn(|| again.step()).map(|g| only(g[0])).collect()
            } else { g.tape().unwrap().entries.iter().flat_map(|e| match e { Entry::Steps { n, given, .. } => vec![only(given.input()); *n as usize], _ => vec![] }).collect() };
            let mut want = Input::default();
            does(&mut want);
            let (want, none) = (only(want), only(Input::default()));
            let n = given.iter().filter(|i| **i == want).count();
            assert_eq!(n, given.iter().filter(|i| **i != none).count(), "{name} and nothing else, {hz} a second, party {party}");
            assert!(given.len() >= 100, "{name}, {hz} a second, party {party}: {} steps", given.len());
            // The party's clock is not laid on the pictures: a step more or less.
            if keeps { assert!(n.abs_diff(24) <= party as usize, "{name} kept down, {hz} a second, party {party}: {n} steps"); }
            else { assert_eq!(n, 1, "{name} tapped, {hz} a second, party {party}"); }
        } } } }
    }

    #[test]
    fn however_many_pictures_each_screen_shows_it_is_one_dungeon_at_one_pace() {
        for hz in [[30., 240.], [240., 30.], [60., 144.], [144., 30.], [240., 60.]] {
            let (mut all, mut now) = two(hz, true);
            let from = all.each_ref().map(|s| s.at());
            run(&mut all, &mut now, 45., |_, _| Input::default());
            let [a, b] = &all;
            assert!(a.hits > 0 && b.hits > 0, "{hz:?}: no blow has landed, so nothing is proved");
            // One is told every ten seconds.
            let n = a.marks.iter().filter(|m| b.marks.contains(m)).count();
            assert!(n >= 4 && a.marks.iter().all(|m| b.marks.iter().all(|o| o.0 != m.0 || o.1 == m.1)), "{hz:?}: {n} sums alike");
            for (s, from) in all.iter().zip(from) { let went = s.at() - from; assert!((2640..=2760).contains(&went), "{hz:?}: {went} steps in 45 seconds"); }
        }
    }

    /// The breath a blow takes is for one who plays alone. In a party it would come off one machine's steps and not the other's.
    #[test]
    fn a_blow_holds_neither_machine_back_nor_does_it_wait_for_the_line_to_come_back() {
        let plays = |holds: bool| {
            let (mut all, mut now) = two([30., 144.], true);
            let given = |all: &mut [Seat; 2], now: &mut f64, s: f64| run(all, now, s, |k, s| { if holds && k == 0 { s.g.held = 0.09; } Input::default() });
            given(&mut all, &mut now, 10.);
            // One is away for a moment, and the other has to wait.
            all[1].off = true;
            given(&mut all, &mut now, 1.);
            all[1].off = false;
            given(&mut all, &mut now, 10.);
            assert!(!holds || all[0].g.held == 0.09, "it is neither spent nor added to");
            let [a, b] = all;
            let all = |s: Seat| (s.at(), s.marks, gem_core::tape::sums(s.g.world.as_ref().unwrap()));
            (all(a), all(b))
        };
        let (with, without) = (plays(true), plays(false));
        assert!(with.0.1.len() >= 2 && with.0.0 > 1100);
        assert_eq!(with, without);
    }

    /// It is set down for everybody to see. The flat window is only for where there is no room for it.
    #[test]
    fn in_company_the_bag_button_opens_the_same_satchel() {
        let (mut all, mut now) = two([60., 60.], false);
        let press = |s: &mut Seat, press: Press| s.g.frame(1. / 60., &Hands { input: Input::default(), look: (0., 0.), press, device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
        let worn = |s: &Seat| s.g.world.as_ref().unwrap().seat(0).wears_satchel();
        for way in 0..8 {
            all[0].g.view.yaw = way as f32 * std::f32::consts::FRAC_PI_4;
            run(&mut all, &mut now, 0.5, |_, _| Input::default());
            // The second tap comes before the first has had its step.
            for _ in 0..2 {
                press(&mut all[0], Press { inventory: true, ..Press::default() });
                assert!(!all[0].g.paused, "no window comes before the answer, looking way {way}");
            }
            run(&mut all, &mut now, 1.5, |_, _| Input::default());
            if all[0].g.ui.packing() { break; }
            assert!(all[0].g.paused && worn(&all[0]), "looking way {way}: it was set down and not opened");
            all[0].g.act(Action::Pause(false));
        }
        assert!(all[0].g.ui.packing() && !all[0].g.paused, "there was room for it nowhere");
        assert!(all.iter().all(|s| !worn(s)) && !all[1].g.ui.packing(), "it stands there for both, and is open before the one");
        press(&mut all[0], Press { back: true, ..Press::default() });
        run(&mut all, &mut now, 1.5, |_, _| Input::default());
        assert!(!all[0].g.ui.packing() && !all[0].g.paused && all.iter().all(worn));
    }

    #[test]
    fn what_goes_with_the_focus_is_what_has_not_been_sent() {
        // At 240 a second a step is due only with every fourth picture.
        for sent in [true, false] {
            let (mut all, mut now) = two([240., 60.], false);
            // Right after a step: what is pressed now waits for the next.
            for _ in 0..8 { let owed = all[0].g.party.as_ref().unwrap().owed; if owed < DT * 0.3 { break; } all[0].frame(Input::default()); }
            all[0].frame(Input { attack: true, ..Input::default() });
            assert!(all[0].g.pending.attack, "it waits for its step");
            if sent { for _ in 0..4 { if all[0].g.pending.attack { all[0].frame(Input::default()); } } assert!(!all[0].g.pending.attack); }
            all[0].g.lost_focus();
            let mut struck = [0; 2];
            run(&mut all, &mut now, 1.5, |k, s| { if s.g.world.as_ref().is_some_and(|w| w.seat(0).act == Act::Attack) { struck[k] += 1; } Input::default() });
            assert!(if sent { struck[0] > 0 && struck[1] > 0 } else { struck == [0; 2] }, "sent {sent}: seen {struck:?}");
        }
    }
}
