//! One dungeon with everybody in it, as the session asks for it.

use crate::SEATS;
use crate::item::Held;
use crate::party::Party;
use gem_core::tape::Between;
use gem_core::*;

/// Steps between two sums of all of it.
const MARKS: u32 = 600;

pub struct Together { /// Not here while it is lent.
    w: Option<World>, at: u32, /// The sum of all of it at every so many steps, for whoever wants to hold two of them against each other.
    pub marks: Vec<(u32, u64)>, /// All that was done to it, a line for each step and for all there is between two, if somebody wants it: see `Again`.
    pub tape: Option<String> }
impl Together {
    /// With somebody at the first seat.
    pub fn new(seed: u32, delver: Delver) -> Together {
        Together { w: Some(World::party(seed, &[delver])), at: 0, marks: vec![], tape: None }
    }
    /// A hosted company begins above, where everybody arrives with their own kit.
    pub fn in_courtyard(seed: u32, delver: Delver) -> Together {
        Together::from_courtyard(World::shared_yard(seed, delver))
    }
    /// Seats the owner in the world they have already been playing.
    pub fn from_courtyard(world: World) -> Together {
        Together { w: Some(world), at: 0, marks: vec![], tape: None }
    }
    /// From its beginning on: whoever has come later has not seen that.
    pub fn taped(seed: u32, delver: Delver) -> Together { Together { tape: Some(format!("party {seed} {}\n", delver as usize)), ..Together::new(seed, delver) } }
    fn notes(&mut self, line: impl FnOnce() -> String) { if let Some(t) = &mut self.tape { t.push_str(&line()); t.push('\n'); } }
    /// Between two steps, with the first one seated.
    pub fn world(&self) -> &World { self.w.as_ref().expect("the world is lent") }
    fn w(&mut self) -> &mut World { self.w.as_mut().expect("the world is lent") }
    /// For a test that wants two to part.
    pub fn world_mut(&mut self) -> &mut World { self.w() }
    /// The world as somebody has it, for as long as it is only looked at. It has to be back before the next step.
    pub fn lend(&mut self, seat: usize) -> Option<World> {
        if seat >= self.w.as_ref()?.seats() { return None; }
        let mut w = self.w.take()?;
        w.sit(seat);
        Some(w)
    }
    /// There is a delver here now, including one who is lying down.
    pub fn has_seat(&self, seat: usize) -> bool { seat < self.world().seats() && !self.world().left(seat) }
    pub fn back(&mut self, mut w: World) { w.sit(0); self.w = Some(w); }
}
impl Party for Together {
    fn step(&mut self, given: &[Input; SEATS]) {
        let n = self.world().seats();
        self.notes(|| given[..n].iter().map(|i| Held::from(i).text()).collect::<Vec<_>>().join(" "));
        let w = self.w.as_mut().expect("the world is lent");
        let given = &given[..w.seats()];
        w.step_party(given);
        self.at += 1;
        if self.at.is_multiple_of(MARKS) { let all = self.sums().iter().fold(0u64, |h, s| (h.rotate_left(17) ^ s.1).wrapping_mul(0x9e37_79b9_7f4a_7c15)); self.marks.push((self.at, all)); if self.marks.len() > 64 { self.marks.remove(0); } }
    }
    fn does(&mut self, seat: usize, what: &Between) {
        if seat >= self.world().seats() || self.world().left(seat) { return; }
        self.notes(|| format!("does {seat} {}", what.text()));
        self.w().by(seat, |w| what.on(w));
    }
    fn comes(&mut self, seat: usize, delver: Delver) { self.notes(|| format!("comes {seat} {}", delver as usize)); self.w().joins_at(seat, delver); }
    fn goes(&mut self, seat: usize) { self.notes(|| format!("goes {seat}")); self.w().quits(seat); }
    fn sums(&self) -> Vec<(&'static str, u64)> { tape::sums(self.world()) }
    fn save(&self) -> Option<String> { Some(format!("{} {}", self.at, self.world().party_whole())) }
    fn read(text: &str) -> Option<Together> {
        let (at, all) = text.split_once(' ')?;
        Some(Together { at: at.parse().ok()?, w: Some(World::party_again(all)?), marks: vec![], tape: None })
    }
    fn landing(&self) -> bool { let w = self.world(); w.phase == Phase::Descend || w.dwell < 3. }
    fn courtyard_open(&self) -> bool { self.world().courtyard_arrival().is_some() }
    fn crosses(&mut self, seat: usize, delver: Delver) -> bool {
        if !self.w().joins_courtyard(seat, delver) { return false; }
        self.notes(|| format!("crosses {seat} {}", delver as usize));
        let p = self.world().seat(seat);
        let event = Event::crossed(self.at.saturating_add(1), seat, p.x, p.y);
        self.w().events.push(event);
        true
    }
    /// What is one's own, and what all may hear.
    fn heard(&mut self, seat: usize, into: &mut Vec<Event>) {
        let w = self.w();
        // A joining machine may replay steps from before its body arrived.
        if seat >= w.seats() || w.quit(seat) { w.events.clear(); return; }
        w.hears(seat);
        into.append(&mut w.events);
    }
}

/// A run of several played once more, out of what `Together::tape` wrote down: to film it, through whose eyes one likes.
pub struct Again<'a> { lines: std::str::Lines<'a>, pub party: Together }
impl<'a> Again<'a> {
    pub fn new(tape: &'a str) -> Option<Again<'a>> {
        let mut lines = tape.lines();
        let (seed, delver) = lines.next()?.strip_prefix("party ")?.split_once(' ')?;
        Some(Again { lines, party: Together::new(seed.parse().ok()?, Delver::from_index(delver.parse().ok()?)?) })
    }
    /// The next step, and what each was given in it. None at the end, and at a line that cannot be read.
    pub fn step(&mut self) -> Option<[Input; SEATS]> {
        loop {
            let line = self.lines.next()?;
            let mut words = line.splitn(3, ' ');
            let (what, mut seat) = (words.next()?, || words.next()?.parse::<usize>().ok().filter(|k| *k < SEATS));
            match what {
                "does" => { let k = seat()?; self.party.does(k, &Between::from_text(words.next()?)?); }
                "comes" => { let k = seat()?; self.party.comes(k, Delver::from_index(words.next()?.parse().ok()?)?); }
                "goes" => { let k = seat()?; self.party.goes(k); }
                "crosses" => { let k = seat()?; if !self.party.crosses(k, Delver::from_index(words.next()?.parse().ok()?)?) { return None; } }
                _ => {
                    let mut given = [Input::default(); SEATS];
                    for (i, t) in given.iter_mut().zip(line.split(' ')) { *i = Held::from_text(t)?.input(); }
                    self.party.step(&given);
                    return Some(given);
                }
            }
        }
    }
}
