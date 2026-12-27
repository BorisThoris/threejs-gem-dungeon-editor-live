//! What a shop's own program does for the game: a party of friends, invitations, what one is doing just now, deeds and counts that are
//! kept with one's account, a keyboard on the screen. The game talks to `Platform` and never learns who answers: `alone` when there is
//! nobody, and in every test; `steam` behind the feature of that name.
//!
//! It is asked once a frame and never calls back. Who is in the lobby is said here; what the players of a session send each other is not.

pub mod alone;
#[cfg(all(feature = "steam", not(target_arch = "wasm32")))]
pub mod steam;

use crate::cloud::{self, Two};
use crate::daily;
use crate::game::Game;
use gem_ui::{PadKind, Proof, Row, run_line};
use gem_core::tuning::FLOORS;
use gem_core::{Deed, Phase, Records, World};

/// A person: the number of their account, or any number where there are no accounts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Who(pub u64);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LobbyId(pub u64);

/// Where somebody was asked to come. An address is handed on as it was written: only the line knows what it means.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Join { Lobby(LobbyId), Address(String) }

/// Where the tape of an entry is to be had.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TapeId(pub u64);
/// One line of a board.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Score { pub who: Who, pub place: u32, pub score: i32, pub tape: Option<TapeId> }

/// What has happened since the last frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Told {
    Opened(LobbyId),
    NotOpened(Why),
    Entered { lobby: LobbyId, host: Who },
    NotEntered(Why),
    Came(Who),
    Went(Who), /// The lobby belongs to somebody else now.
    Host(Who), /// An invitation taken up, "Join game" in the friends list, or how the program was started; and who asked, where that is known.
    Asked(Join, Option<Who>), /// What was written on the keyboard on the screen; None when it was called off.
    Typed(Option<String>), /// The shop's own window has come up over the game, or gone.
    Covered(bool), /// The best of the board that was asked for; None when there is no line to it.
    Scores(Option<Vec<Score>>), /// A tape that was asked for, or that it could not be had.
    Tape(TapeId, Option<String>),
}

/// Why there is no party. The words for it are the menu's; `Other` brings its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Why { /// All places are taken.
    Full, /// Its host lets nobody in just now.
    Shut, /// Theirs is another version of the game, and the two would not stay the same dungeon.
    Version, Gone, /// No way to them, or to Steam.
    NoLine, /// There is nobody who could be found: only an address helps.
    Nobody, Other(String) }

pub trait Platform {
    /// Once a frame.
    fn turn(&mut self) -> Vec<Told>;
    fn me(&self) -> Who;
    /// As they call themselves, fit to be shown. It may be empty at first and there a moment later.
    fn name(&self, who: Who) -> String;

    /// A lobby for so many, oneself among them, which friends may enter. Whoever is in one already leaves it.
    fn open(&mut self, places: u8);
    fn enter(&mut self, lobby: LobbyId);
    fn leave(&mut self);
    fn members(&self) -> Vec<Who>;
    /// The host's: whether anybody else may come in now.
    fn joinable(&mut self, yes: bool);
    /// Written on the lobby by its host, for all in it to read.
    fn note(&mut self, key: &str, value: &str);
    fn noted(&self, key: &str) -> Option<String>;
    /// Whether there is anybody to invite. Without that the menu shows an address.
    fn can_invite(&self) -> bool;
    fn invite(&mut self);

    fn market_do(&mut self, _action: gem_ui::market::MarketAction) {}
    fn market_view(&self) -> Option<&gem_ui::market::Market> { None }

    fn open_courtyard(&mut self, places: u8, _access: gem_ui::CourtyardAccess) { self.open(places); }
    fn find_courtyards(&mut self, _rules: &str) {}
    fn courtyard_signs(&self) -> Vec<gem_ui::Rune> { vec![] }
    fn publish_courtyard(&mut self, _state: Option<(bool, u32)>, _access: gem_ui::CourtyardAccess) {}

    /// The line to those `guests`, for what a session has to say. None where only an address helps.
    #[cfg(not(target_arch = "wasm32"))]
    fn line(&self, _guests: Guests) -> Option<Box<dyn gem_link::Line>> { None }

    /// What friends read beside one's name.
    fn doing(&mut self, what: &Doing);
    /// All that were ever done. Those that are there already cost nothing, so what was done while nobody was listening is made up for.
    fn deeds(&mut self, all: &[Deed]);
    fn counts(&mut self, all: &[(Count, i32)]);

    /// Whether anything can be kept with the account now.
    fn keeps(&self) -> bool;
    /// A text that goes with the account to every machine. None when there is none of that name.
    fn kept(&self, name: &str) -> Option<String>;
    /// False when it could not be.
    fn keep(&mut self, name: &str, text: &str) -> bool;

    /// Seconds since 1970, by a clock that is the same for everybody where there is one.
    fn now(&self) -> u64;
    /// Whether there are boards to be written on.
    fn boards(&self) -> bool;
    /// Writes on the board of this name, with the tape of the run. One's own better entry stays.
    fn score(&mut self, board: &str, score: i32, tape: &str);
    /// Asks for the first ten: `Told::Scores`.
    fn scores(&mut self, board: &str);
    /// Asks for a tape: `Told::Tape`.
    fn tape(&mut self, id: TapeId);

    /// What has been subscribed to in the Workshop and lies here ready, and where.
    fn others(&self) -> Vec<(u64, std::path::PathBuf)>;

    /// Asks for a line of text on the screen, for whoever holds no keyboard. False when there is no such thing, and then no `Typed` comes.
    fn write(&mut self, what: &str, now: &str, most: u32) -> bool;
    /// The pad in hand, where it is known better than the pad itself tells: Steam hands every pad on as one of Microsoft's.
    fn pad(&self) -> Option<PadKind>;
}

/// Whether this is somebody playing. What a bot does, what is tried in the lab and what lies in a folder of a test's own is nobody's
/// deed, and must not reach an account.
pub fn for_real(args: &[String], own_folder: bool) -> bool {
    !own_folder && !args.iter().any(|a| a.strip_prefix("--").is_some_and(|a| a == "autoplay" || a == "measure" || a == "inspect" || a.starts_with("lab")))
}
/// Starts the shop's program if there is one to start, and this is somebody playing. `asked` are the arguments of this program.
pub fn start(args: &[String]) -> Box<dyn Platform> {
    let asked = join_in(args);
    #[cfg(all(feature = "steam", not(target_arch = "wasm32")))]
    if for_real(args, std::env::var_os("GEM_DUNGEON_DATA").is_some()) && let Some(s) = steam::Steam::start(asked.clone()) { return Box::new(s); }
    Box::new(alone::Alone::nobody(asked))
}

/// `+connect_lobby NUMBER` is what Steam adds for an invitation that starts the game; `--join ADDRESS` is for a line without it.
pub fn join_in(args: &[String]) -> Option<Join> {
    args.windows(2).find_map(|w| match w[0].as_str() {
        "+connect_lobby" => w[1].parse().ok().filter(|n| *n != 0).map(|n| Join::Lobby(LobbyId(n))),
        "--join" => (!w[1].is_empty() && !w[1].starts_with("--")).then(|| Join::Address(w[1].clone())),
        _ => None,
    })
}

/// How long a name may be, in letters.
pub const NAME: usize = 32;
/// Other people's text: one line, no longer than `NAME`, and nothing in it that turns the writing round.
pub fn fit(name: &str) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    name.chars().filter(|c| !odd(*c)).take(NAME).collect::<String>().trim().to_string()
}

/// What friends are told. The words are in `steam/rich_presence.vdf`, one line for each `token`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Doing { #[default] Title, Above, /// With so many in the party, oneself among them.
    Below { floor: u32, gems: i32, party: u8 }, Crown, Lab }
impl Doing {
    pub fn of(w: Option<&World>, lab: bool, party: u8) -> Doing {
        match w {
            None => Doing::Title,
            Some(_) if lab => Doing::Lab,
            Some(w) if matches!(w.phase, Phase::Won | Phase::Lost) => Doing::Title,
            Some(w) if w.is_above() => Doing::Above,
            Some(w) if w.depth > FLOORS => Doing::Crown,
            Some(w) => Doing::Below { floor: w.depth + w.cycle * FLOORS, gems: w.player.gems, party },
        }
    }
    pub const TOKENS: [&str; 6] = ["#Title", "#Above", "#Below", "#BelowTogether", "#Crown", "#Lab"];
    pub fn token(&self) -> &'static str {
        match self { Doing::Title => "#Title", Doing::Above => "#Above", Doing::Below { party: 0 | 1, .. } => "#Below", Doing::Below { .. } => "#BelowTogether", Doing::Crown => "#Crown", Doing::Lab => "#Lab" }
    }
    /// What stands between percent signs in those words.
    pub fn fills(&self) -> Vec<(&'static str, String)> {
        match self { Doing::Below { floor, gems, party } => vec![("floor", floor.to_string()), ("gems", gems.to_string()), ("party", party.to_string())], _ => vec![] }
    }
}

/// What is counted with the account. Each only ever gets better, on whichever machine it was done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Count { Runs, Escapes, Gems, BestHaul, Deepest, Fastest }
impl Count {
    pub const ALL: [Count; 6] = [Count::Runs, Count::Escapes, Count::Gems, Count::BestHaul, Count::Deepest, Count::Fastest];
    /// The name it goes by with Steam, and what it is.
    pub fn info(self) -> (&'static str, &'static str) {
        [("RUNS", "Runs begun"), ("ESCAPES", "Escapes"), ("GEMS", "Gems carried off, in all"), ("BEST_HAUL", "Most gems in one escape"), ("DEEPEST", "Deepest floor"), ("FASTEST", "Fastest escape, in seconds")][self as usize]
    }
    pub fn all(r: &Records) -> Vec<(Count, i32)> {
        let n = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        Count::ALL.into_iter().map(|c| (c, match c { Count::Runs => n(r.runs), Count::Escapes => n(r.escapes), Count::Gems => n(r.gems_ever), Count::BestHaul => r.best_haul, Count::Deepest => n(r.deepest), Count::Fastest => r.fastest.ceil() as i32 })).collect()
    }
    /// The better of two. Nobody has escaped in no time at all: there 0 is nothing yet.
    pub fn best(self, a: i32, b: i32) -> i32 { if self == Count::Fastest && a.min(b) <= 0 { a.max(b) } else if self == Count::Fastest { a.min(b) } else { a.max(b) } }
}

/// Under which `Desk::rules` stands on a lobby.
const RULES: &str = "rules";
/// Seconds between two looks at what has been done and counted.
const LOOK: f32 = 2.;
/// Stands between the game and `Platform`: tells it what is new, and keeps what it said until somebody asks.
/// Whom the line between the players may listen to: everybody in the lobby, as of the last frame.
pub type Guests = std::sync::Arc<std::sync::Mutex<Vec<Who>>>;
pub struct Desk { pub guests: Guests, /// Two programs may play together when this is the same: it stands on the lobby.
    rules: String, pub place: Box<dyn Platform>, wait: f32, /// Where the player was asked to come, until they have answered.
    pub asked: Option<(Join, Option<Who>)>, /// The shop's window lies over the game.
    pub covered: bool, /// Two runs, until the player has said which.
    two: Option<Two>, /// Where play stood when it was last sent: when that changes, it is time again.
    stood: Option<(bool, u32, bool)>, day: Day, #[cfg(not(target_arch = "wasm32"))] shelf: crate::workshop::Shelf }
impl Desk {
    pub fn new(place: Box<dyn Platform>, rules: &str) -> Desk { Desk { guests: Guests::default(), rules: rules.into(), place, wait: 0., asked: None, covered: false, two: None, stood: None, day: Day::default(), #[cfg(not(target_arch = "wasm32"))] shelf: Default::default() } }
    pub fn find_courtyards(&mut self) { self.place.find_courtyards(&self.rules); }
    /// Before the game reads its store: what was played elsewhere is fetched.
    pub fn begin(&mut self, store: &crate::store::Store) { self.two = cloud::begin(store, &mut *self.place); }
    /// Puts the question to the player, if there is one.
    pub fn ask(&self, g: &mut Game) {
        let line = |t: &str| run_line(World::resume(t).as_ref());
        g.ui.ask_which(self.two.as_ref().map(|t| [line(&t.here), line(&t.there)]));
    }
    pub fn which(&mut self, here: bool, g: &mut Game) { if let Some(t) = self.two.take() { cloud::choose(g.store(), &mut *self.place, &t, here); g.read_again(); } }
    /// What there is goes with the account now.
    pub fn send(&mut self, g: &Game) { if let Some(t) = cloud::send(g.store(), &mut *self.place) { self.two = Some(t); } }
    /// Once a frame, after the game's. What was told is handed on for whoever leads the party.
    pub fn frame(&mut self, dt: f32, g: &mut Game) -> Vec<Told> {
        let mut told = self.place.turn();
        for t in &mut told { match t {
            Told::Opened(_) => self.place.note(RULES, &self.rules),
            // Whoever enters has to look for themselves: Steam would let anybody in.
            Told::Entered { .. } if self.place.noted(RULES).as_deref() != Some(&self.rules) => { self.place.leave(); *t = Told::NotEntered(Why::Version); }
            _ => {}
        } }
        for t in &told { match t { Told::Asked(j, by) => self.asked = Some((j.clone(), *by)), Told::Covered(on) => self.covered = *on, _ => {} } }
        if let Ok(mut g) = self.guests.lock() { *g = self.place.members(); }
        self.day(&told, g);
        self.wait -= dt;
        #[cfg(not(target_arch = "wasm32"))]
        self.others(g);
        if self.wait <= 0. {
            self.wait = LOOK;
            self.place.deeds(&g.records.deeds);
            self.place.counts(&Count::all(&g.records));
            let party = self.place.members().len().min(u8::MAX as usize) as u8;
            // The start of a floor, a pause and the way back to the title are when somebody may walk away from this machine.
            let stands = g.world.as_ref().map(|w| (g.paused, w.depth + w.cycle * (FLOORS + 1), matches!(w.phase, Phase::Won | Phase::Lost)));
            if !g.lab && stands != self.stood { self.stood = stands; self.send(g); }
            self.place.doing(&Doing::of(g.world.as_ref(), g.lab, party));
        }
        told
    }
}

/// The dungeon of the day, as far as the board is known.
#[derive(Default)]
struct Day { open: bool, day: u32, rows: Vec<Score>, #[cfg(not(target_arch = "wasm32"))] referee: Option<daily::Referee> }
#[cfg(not(target_arch = "wasm32"))]
impl Desk {
    fn others(&mut self, g: &mut Game) {
        for a in &g.asks.clone() { if let crate::game::Ask::Visit(n) = a && let Some(w) = self.shelf.world(*n) { g.visit(w); } }
        // Not beside a run: trying one takes a core for some seconds.
        if g.world.is_some() { return; }
        let new = self.wait <= 0.;
        if new { self.shelf.there(&self.place.others()); }
        if self.shelf.turn(&crate::aside::myself()) || new { g.ui.guests = self.shelf.guests(); }
    }
}
impl Desk {
    pub fn today(&self) -> u32 { daily::day(self.place.now()) }
    fn day(&mut self, told: &[Told], g: &mut Game) {
        for a in &g.asks { if let crate::game::Ask::Score { day, gems, tape } = a && self.place.boards() { self.place.score(&daily::board(*day, &self.rules), *gems, tape); } }
        g.ui.boards = self.place.boards();
        let open = g.ui.today_open();
        if open && !std::mem::replace(&mut self.day.open, open) {
            let day = self.today();
            self.day.rows.clear();
            self.day.day = day;
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(r) = &mut self.day.referee { r.forget(); }
            let ((y, m, d), played, t) = (daily::date(day), g.played(day), &mut g.ui.today);
            const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
            (t.date, t.delver, t.played) = (format!("{d} {} {y}", MONTHS[m as usize - 1]), daily::of(day).1, played);
            t.rows.clear();
            t.note = if self.place.boards() { "Asking for the board." } else { "There is a board where Steam is." }.into();
            if self.place.boards() { self.place.scores(&daily::board(day, &self.rules)); }
        }
        self.day.open = open;
        let t = &mut g.ui.today;
        for n in told { match n {
            Told::Scores(None) => t.note = "The board cannot be reached.".into(),
            Told::Scores(Some(rows)) => {
                if rows.is_empty() { t.note = "Nobody has come up yet today.".into(); }
                t.rows = rows.iter().map(|r| Row { place: r.place, name: String::new(), gems: r.score, me: r.who == self.place.me(), proof: if r.tape.is_some() { Proof::Waiting } else { Proof::Unsure } }).collect();
                self.day.rows = rows.clone();
                for id in rows.iter().filter_map(|r| r.tape) { self.place.tape(id); }
            }
            Told::Tape(id, tape) => match (tape, self.day.rows.iter().position(|r| r.tape == Some(*id))) {
                #[cfg(not(target_arch = "wasm32"))]
                (Some(tape), Some(k)) => {
                    self.day.referee.get_or_insert_with(|| daily::Referee::new(crate::aside::myself())).ask(id.0, self.day.day, self.day.rows[k].score, tape.clone());
                }
                (_, Some(k)) => if let Some(r) = t.rows.get_mut(k) { r.proof = Proof::Unsure; },
                _ => {}
            },
            _ => {}
        } }
        // Names come when they come.
        for (r, s) in t.rows.iter_mut().zip(&self.day.rows) { if r.name.is_empty() { r.name = self.place.name(s.who); } }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((id, v)) = self.day.referee.as_mut().and_then(|r| r.turn()) {
            for (r, s) in t.rows.iter_mut().zip(&self.day.rows) { if s.tape == Some(TapeId(id)) { r.proof = match v { daily::Verdict::Right => Proof::Right, daily::Verdict::Unsure => Proof::Unsure, daily::Verdict::Wrong(_) => Proof::Wrong }; } }
        }
    }
}
