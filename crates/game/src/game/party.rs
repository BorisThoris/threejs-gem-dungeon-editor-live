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

pub struct Together { pub session: Session<Table>, line: Box<dyn Line>, table: Option<Table>, now: f64, owed: f32, /// How often the world has been another all of a sudden.
    mends: u32, /// The others know how much of a wound this player wants to feel.
    bites: bool, /// Who plays here when nobody does: one that waits for the others.
    bot: Option<Fellow> }
impl Together {
    /// The last sum of the whole dungeon, and after which step.
    pub fn sum(&self) -> Option<(u32, u64)> { self.table.as_ref()?.marks.last().copied() }
}

impl Game {
    /// Begins a party with nobody else in it yet, or knocks at somebody's. There is no world until it goes down.
    pub fn joins(&mut self, mut who: Me, line: Box<dyn Line>, host: Option<Peer>) {
        self.part();
        self.goes_to_title();
        who.delver = self.records.last_delver.unwrap_or_default();
        let mut session = match host { None => Session::host(who), Some(to) => Session::guest(who, to) };
        session.opens = Opens::Always;
        self.party = Some(Box::new(Together { session, line, table: None, now: 0., owed: 0., mends: 0, bites: false, bot: None }));
        self.ui.friends.note.clear();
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
        p.table = Some(Table::new(seed, me));
    }
    pub fn go_as(&mut self, delver: Delver) { if let Some(p) = &mut self.party { p.session.ready(delver, true); } self.records.last_delver = Some(delver); }
    /// Goodbye. The others go on.
    pub fn part(&mut self) {
        let Some(mut p) = self.party.take() else { return };
        p.session.leave(&mut *p.line);
        self.parting = Some((p.line, p.now, p.now + LINGERS));
        if p.table.is_some() || self.world.is_some() { self.world = None; self.paused = false; }
        self.ui.friends.mates.clear();
        self.ui.friends.waits.clear();
    }
    /// Lets go of the line of the last party at once: there can only be one.
    pub fn hangs_up(&mut self) { self.parting = None; }

    /// What a menu asks for, if it is the party's. True when nobody else is to see to it.
    pub(super) fn party_acts(&mut self, a: &Action) -> bool {
        let Some(p) = &mut self.party else { return false };
        // When a run is over any of them may say that there is another: the first who does is heard, by all at the same step.
        let again = match a { Action::Start { seed, .. } if self.over && p.table.is_some() => Some(Between::Anew(seed.unwrap_or_else(any_seed))), _ => None };
        if let Some(b) = again.or_else(|| between(a)) { if !p.session.does(b) { self.ui.say("Not now: the others do not hear you."); } return true; }
        // Leaving the party is not the end of the run of one's own that waits.
        if matches!(a, Action::Start { .. } | Action::Resume | Action::Quit) { self.part(); }
        matches!(a, Action::Quit)
    }

    /// In the place of `step`.
    pub(super) fn step_party(&mut self, dt: f32, hands: &Hands) {
        let Some(mut p) = self.party.take() else { return };
        let playing = self.playing();
        if let Some(w) = &self.world {
            if playing && self.bot.is_none() && w.player.act != Act::Dead { turn(&mut self.view, hands.look); }
            if playing && self.bot.is_none() && hands.input.use_ && w.bench_asks().is_some() { self.pending = Input::default(); self.paused = true; self.ui.open_forge(); }
            else { self.pending = pressed(w, &self.view, &self.pending, hands, playing); }
        }
        p.now += dt as f64 * 1000.;
        p.owed = (p.owed + dt * p.session.pace()).min(BEHIND.max(dt));
        let (mut moved, mut still) = (false, true);
        while p.owed >= DT {
            p.owed -= DT;
            let was = self.world.as_ref().map(|w| (w.floor.which(), w.time, matches!(w.phase, Phase::Won | Phase::Lost)));
            if let Some(w) = &self.world {
                if self.bot.is_some() { self.pending = p.bot.get_or_insert_with(|| Fellow::new(true)).play(w); }
                let bites = self.settings.wounds;
                if w.player.wounds.bites == bites { p.bites = false; } else if !p.bites { p.bites = p.session.does(Between::Wounds(bites)); }
            }
            if let (Some(t), Some(w)) = (&mut p.table, self.world.take()) { t.back(w); }
            let went = p.session.turn(p.now as u64, &mut *p.line, &mut p.table, &self.pending);
            self.world = p.table.as_mut().and_then(|t| t.lend(p.session.seat()));
            // What was pressed is with the session now.
            let i = &self.pending;
            self.pending = Input { mx: i.mx, my: i.my, aim: i.aim, pitch: i.pitch, sprint: i.sprint, power: hands.input.power && playing && self.bot.is_none(), ..Input::default() };
            p.mends += went.anew as u32;
            still = went.steps == 0;
            moved |= !still;
            let Some(w) = &mut self.world else { continue };
            // Time goes back only with another run, or for whoever was mended; and that is the same run, which was not over.
            let anew = was.is_some_and(|(which, time, over)| w.time < time && (over || w.floor.which().seed != which.seed));
            p.mends += (anew && !went.anew) as u32;
            if anew { p.bot = None; }
            // It is another floor to whoever has drawn the last one, however alike they are.
            if went.anew || anew { for _ in 0..p.mends { w.floor.made_anew(); } }
            let there = w.floor.place;
            if was.is_none() || anew { self.arrives(); }
            else if was.is_some_and(|w| w.0.place != there) { self.view = View { yaw: w.player.face, pitch: 0. }; }
            else if self.bot.is_some() && !still { self.view = follow(self.view, w.player.face); }
        }
        // While everybody waits nothing moves, not even between two steps.
        self.alpha = if still { self.alpha.max((p.owed / DT).clamp(0., 1.)) } else { (p.owed / DT).clamp(0., 1.) };
        self.events.extend(p.session.events());
        let out = self.party_tells(&mut p);
        self.party = Some(p);
        if moved && let Some(w) = &self.world {
            if let Some(e) = &mut self.ears { e.step(w); self.events.extend(voiced(e)); }
            if self.records.learnt.watch(w) | self.records.odd.watch(w) { self.store.put("records", &self.records.to_text()); }
        }
        self.ends();
        if let Some(why) = out { self.part(); self.ui.say(why); self.ui.friends.note = why.into(); }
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
        self.ui.friends.mates = (0..SEATS).filter_map(|k| s.who(k).map(|w| Mate { name: w.0.into(), delver: w.1, is: match w.2 { State::Plays => Is::Here, State::Coming if p.table.is_none() => Is::Here, State::Coming => Is::Coming, State::Away => Is::Away }, leads: k == s.host_seat(), me: k == s.seat() })).collect();
        self.ui.friends.waits = s.waits().filter(|w| w.1 > TELLS).map(|w| (0..SEATS).filter(|k| w.0 >> k & 1 == 1 && *k != s.seat()).map(name).collect::<Vec<_>>().join(" and ")).unwrap_or_default();
        out
    }
    /// Every picture, party or not.
    pub(super) fn party_lingers(&mut self, dt: f32) {
        if let Some((line, now, until)) = &mut self.parting { *now += dt as f64 * 1000.; line.now(*now as u64); if now >= until { self.parting = None; } }
    }
}
