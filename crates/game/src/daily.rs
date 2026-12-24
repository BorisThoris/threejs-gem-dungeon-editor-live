//! One dungeon a day, the same for everybody, and a board of what was carried out of it. An entry brings the tape of its run, and whoever
//! looks at the board plays that tape again: only what comes out of it once more is called right.
//!
//! A tape says what was pressed, not who pressed it. That somebody played well can be proved, that no program did it for them cannot.

use gem_core::tape::{Entry, Player, Start, Tape};
use gem_core::rng::Rng;
use gem_core::{Delver, Phase};

const DAY: u64 = 24 * 60 * 60;
/// The longest run that is looked at, in steps, and the longest text: three hours at sixty a second.
pub const STEPS: u32 = 3 * 60 * 60 * 60;
pub const LETTERS: usize = 24 << 20;

/// Days since the first of January 1970, everywhere on earth at once.
pub fn day(seconds: u64) -> u32 { (seconds / DAY) as u32 }
/// What is dug that day, and who goes down.
pub fn of(day: u32) -> (u32, Delver) {
    let mut dice = Rng::named(day, "the dungeon of the day");
    (dice.next() % 1_000_000, *dice.pick(&Delver::ALL))
}
/// Year, month and day of the month.
pub fn date(day: u32) -> (u32, u32, u32) {
    // Counted from a first of March, so that the odd day comes last.
    let z = day + 719_468;
    let (era, d) = (z / 146_097, z % 146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let n = d - (365 * y + y / 4 - y / 100);
    let m = (5 * n + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (y + era * 400 + (month <= 2) as u32, month, n - (153 * m + 2) / 5 + 1)
}
/// The name of its board. Two versions of the game dig two dungeons, so each has its own.
pub fn board(day: u32, rules: &str) -> String { let (y, m, d) = date(day); format!("DAY_{y:04}{m:02}{d:02}_{rules}") }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict { /// It was played again, and that is what came of it.
    Right, /// It cannot be true.
    Wrong(&'static str), /// It went another way here than there. It may have been made by another build, or it may be made up.
    Unsure }

/// Plays a stranger's tape. The rules were not written against whoever makes one up by hand, and a fault in them ends the program: so this
/// is only for a program of its own, `referee`, that nobody misses.
pub fn judge(day: u32, gems: i32, text: &str) -> Verdict {
    if text.len() > LETTERS { return Verdict::Wrong("too long"); }
    let Some(t) = Tape::from_text(text) else { return Verdict::Wrong("no tape") };
    let (seed, delver) = of(day);
    if t.start != (Start::New { seed, delver }) || t.home != Default::default() || t.shown != Default::default() { return Verdict::Wrong("another dungeon"); }
    if t.steps() > STEPS { return Verdict::Wrong("too long"); }
    let hand = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    let sane = t.entries.iter().all(|e| match e { Entry::Steps { given, .. } => { let i = given.input(); hand(i.mx, 2.) && hand(i.my, 2.) && hand(i.pitch, 2.) && i.aim.is_none_or(|a| hand(a, 100.)) } _ => true });
    if !sane { return Verdict::Wrong("no hand does that"); }
    let Some((mut w, mut p)) = Player::new(&t) else { return Verdict::Wrong("no tape") };
    // Without marks that mean something here nobody can say where it went another way.
    if !p.tells() { return Verdict::Unsure; }
    while p.step(&mut w) { w.events.clear(); if p.parted().is_some() { return Verdict::Unsure; } }
    if w.phase != Phase::Won { return Verdict::Wrong("nobody got out"); }
    if w.player.gems != gems { return Verdict::Wrong("another haul"); }
    if p.parted().is_some() { Verdict::Unsure } else { Verdict::Right }
}

/// How this program is asked to be a referee, and to nothing else: the day and the haul follow, and the tape comes in at the door.
pub const ASKED: &str = "--referee";
/// The other half of `Referee`, before anything of the game is begun. True when that was what was asked.
#[cfg(not(target_arch = "wasm32"))]
pub fn referee(args: &[String]) -> bool {
    use std::io::Read;
    let [what, day, gems] = args else { return false };
    if what != ASKED { return false; }
    let mut text = String::new();
    let read = std::io::stdin().take(LETTERS as u64 + 1).read_to_string(&mut text).is_ok();
    let (Ok(day), Ok(gems), true) = (day.parse(), gems.parse(), read) else { return true };
    println!("{}", match judge(day, gems, &text) { Verdict::Right => "right", Verdict::Unsure => "unsure", Verdict::Wrong(_) => "wrong" });
    true
}

/// Seconds a tape may take. A long run is a minute's work.
#[cfg(not(target_arch = "wasm32"))]
const PATIENCE: f32 = 180.;
/// Has one tape after another played by a program of its own, while the game goes on. If it falls over, takes for ever or eats up its
/// memory, that is all that happens, and the tape is a wrong one.
#[cfg(not(target_arch = "wasm32"))]
pub struct Referee { by: std::path::PathBuf, wait: std::collections::VecDeque<(u64, u32, i32, String)>, at: Option<(u64, std::process::Child, std::time::Instant)> }
#[cfg(not(target_arch = "wasm32"))]
impl Referee {
    /// `by`: this program, wherever it lies.
    pub fn new(by: std::path::PathBuf) -> Referee { Referee { by, wait: Default::default(), at: None } }
    pub fn ask(&mut self, id: u64, day: u32, gems: i32, tape: String) { self.wait.push_back((id, day, gems, tape)); }
    /// Once a frame: what has been decided since.
    pub fn turn(&mut self) -> Option<(u64, Verdict)> {
        if let Some((id, child, since)) = &mut self.at {
            let id = *id;
            match child.try_wait() {
                Ok(None) if since.elapsed().as_secs_f32() < PATIENCE => return None,
                Ok(Some(_)) => {
                    use std::io::Read;
                    let mut said = String::new();
                    if let Some(o) = &mut child.stdout { let _ = o.take(64).read_to_string(&mut said); }
                    self.at = None;
                    return Some((id, match said.trim() { "right" => Verdict::Right, "unsure" => Verdict::Unsure, "wrong" => Verdict::Wrong("it does not play"), _ => Verdict::Wrong("it breaks the rules") }));
                }
                _ => { self.stop(); return Some((id, Verdict::Wrong("it never ends"))); }
            }
        }
        let (id, day, gems, tape) = self.wait.pop_front()?;
        match self.begin(day, gems, tape) { Ok(c) => { self.at = Some((id, c, std::time::Instant::now())); None } Err(_) => Some((id, Verdict::Unsure)) }
    }
    fn begin(&self, day: u32, gems: i32, tape: String) -> std::io::Result<std::process::Child> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut c = Command::new(&self.by);
        c.args([ASKED, &day.to_string(), &gems.to_string()]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        // No black window of its own.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let mut child = c.spawn()?;
        // It reads as slowly as it likes; the game does not wait for it.
        if let Some(mut to) = child.stdin.take() { std::thread::spawn(move || { let _ = to.write_all(tape.as_bytes()); }); }
        Ok(child)
    }
    fn stop(&mut self) { if let Some((_, mut c, _)) = self.at.take() { let _ = c.kill(); let _ = c.wait(); } }
}
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Referee { fn drop(&mut self) { self.stop(); } }
