//! A run being written down as text, a little in every picture, so that nobody feels it. Only a copy of the world has to be made at once,
//! for the world goes on, and that is a tenth of packing it; packing the copy, squeezing it, turning it into letters and adding it up can
//! wait. `World::save_exact` does the same in one go.
//! What the line says is told in `crate::whole`.

use gem_matter::same::Alike;
use crate::pack::{Out, Parts};
use crate::places::Lifted;
use crate::state::World;
use crate::tuning::save::*;
use crate::whole::{shape, shape_asleep};
use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, TDEFLStatus, compress_to_output, create_comp_flags_from_zip_params};
use std::ops::{Deref, Range};
use std::sync::Arc;

/// The first of the letters a save is written in: the 32,768 from here on, 15 bits each. A browser gives a page room for so many
/// letters, whatever they are, and there are no gaps, no spaces and no halves of letters among these.
const LETTER: u32 = 0x3400;
fn letter(n: u32) -> char { char::from_u32(LETTER + n).expect("it is a letter") }

/// Bytes on their way into letters. The last letter says how many bits of the one before it are nothing.
#[derive(Default)]
struct Letters { text: String, left: u32, n: u32 }
impl Letters {
    fn more(&mut self, b: &[u8]) {
        for b in b {
            (self.left, self.n) = (self.left << 8 | *b as u32, self.n + 8);
            if self.n >= 15 { self.n -= 15; self.text.push(letter(self.left >> self.n)); self.left &= (1 << self.n) - 1; }
        }
    }
    fn ends(mut self) -> String {
        let none = (15 - self.n) % 15;
        if self.n > 0 { self.text.push(letter(self.left << none)); }
        self.text.push(letter(none));
        self.text
    }
}
pub(crate) fn letters(b: &[u8]) -> String { let mut o = Letters::default(); o.more(b); o.ends() }
/// And back. None if they are not letters, or say something else than they were made of.
pub(crate) fn bytes(s: &str) -> Option<Vec<u8>> {
    let of = |c: char| (c as u32).checked_sub(LETTER).filter(|n| *n < 1 << 15);
    let mut all = s.chars();
    let none = of(all.next_back()?).filter(|n| *n < 15)?;
    let mut o = Vec::with_capacity(s.len() / 3 * 15 / 8 + 2);
    let (mut left, mut n) = (0u32, 0);
    for c in all {
        (left, n) = (left << 15 | of(c)?, n + 15);
        while n >= 8 { n -= 8; o.push((left >> n) as u8); left &= (1 << n) - 1; }
    }
    // Eight bits and more of nothing have been taken for one that is there.
    if none >= 8 { (left, n) = (left | (o.pop()? as u32) << n, n + 8); }
    (none == n && left == 0).then_some(o)
}

/// What is so large that some of its fields are written one by one too.
trait Whole: Parts { fn inside(&self, name: &str) -> Option<&dyn Parts>; }
impl Whole for World { fn inside(&self, name: &str) -> Option<&dyn Parts> { match name { "floor" => Some(&self.floor), "sim" => Some(&self.sim), _ => None } } }
impl Whole for Lifted { fn inside(&self, name: &str) -> Option<&dyn Parts> { match name { "floor" => Some(&self.floor), "sim" => Some(&*self.sim), _ => None } } }
/// One of those that is being packed: the same bytes as `Pack::put` gives, a field at a time.
struct Packing<T> { of: T, at: (usize, usize), out: Out }
impl<T: Deref<Target: Whole + Sized>> Packing<T> {
    fn new(of: T) -> Packing<T> { Packing { of, at: (0, 0), out: Out(Vec::with_capacity(1 << 20), None) } }
    /// A field more of it. Whether that was the last.
    fn goes_on(&mut self) -> bool {
        let names = self.of.names();
        let inner = match self.of.inside(names[self.at.0]) { Some(p) => { p.part(self.at.1, &mut self.out); p.names().len() } None => { self.of.part(self.at.0, &mut self.out); 1 } };
        self.at.1 += 1;
        if self.at.1 == inner { self.at = (self.at.0 + 1, 0); }
        self.at.0 == names.len()
    }
}

/// Something packed that is being squeezed into letters.
struct Squeezed { packed: Vec<u8>, at: usize, by: Box<CompressorOxide>, out: Letters }
impl Squeezed {
    fn new(packed: Vec<u8>, hard: u8) -> Squeezed { Squeezed { packed, at: 0, by: Box::new(CompressorOxide::new(create_comp_flags_from_zip_params(hard.into(), 0, 0))), out: Letters::default() } }
    /// A piece more of it. Whether that was the last.
    fn goes_on(&mut self) -> bool {
        let to = (self.at + PIECE).smaller(self.packed.len());
        let last = to == self.packed.len();
        let out = &mut self.out;
        let (is, n) = compress_to_output(&mut self.by, &self.packed[self.at..to], if last { TDEFLFlush::Finish } else { TDEFLFlush::None }, |b| { out.more(b); true });
        assert!(n == to - self.at && is == if last { TDEFLStatus::Done } else { TDEFLStatus::Okay }, "it cannot be squeezed: {is:?}, {n} of {}", to - self.at);
        self.at = to;
        last
    }
}

pub struct Writing { /// The world as it stood, and when it has been packed.
    copy: Option<Packing<Box<World>>>, world: Option<Squeezed>, /// The places that sleep, and the one of them that is being written for the first time.
    asleep: Vec<Arc<Lifted>>, wakes: Option<Packing<Arc<Lifted>>>, first: Option<Squeezed>, start: String, /// The line, once all of it is there; what of it is added up, and how far that has come.
    line: String, adds: Vec<Range<usize>>, sum: u64 }
impl Writing {
    pub(crate) fn new(packed: Vec<u8>, asleep: Vec<Arc<Lifted>>, start: String) -> Writing {
        Writing { copy: None, world: Some(Squeezed::new(packed, SQUEEZE)), asleep, wakes: None, first: None, start, line: String::new(), adds: vec![], sum: NOTHING }
    }
    /// A little more of it, and the line when it is done. Not to be asked again after that.
    pub fn goes_on(&mut self) -> Option<String> {
        if let Some(c) = &mut self.copy {
            // To let go of it takes as long as a field or two.
            if self.world.is_some() { self.copy = None; } else if c.goes_on() { self.world = Some(Squeezed::new(std::mem::take(&mut c.out.0), SQUEEZE)); }
            return None;
        }
        if let Some(l) = self.asleep.iter().find(|l| l.text.get().is_none()) {
            let Some(s) = &mut self.first else {
                let p = self.wakes.get_or_insert_with(|| Packing::new(l.clone()));
                if p.goes_on() { self.first = Some(Squeezed::new(std::mem::take(&mut p.out.0), SQUEEZE_ASLEEP)); self.wakes = None; }
                return None;
            };
            if s.goes_on() {
                let all = self.first.take().expect("it was just there").out.ends();
                // Whoever else has written it meanwhile has written the same.
                let _ = l.text.set(format!("{}:{:016x}:{all}", l.floor.place.0, shape_asleep()));
            }
            return None;
        }
        if let Some(s) = &mut self.world {
            if s.goes_on() { let all = self.world.take().expect("it was just there").out.ends(); self.lines_up(&all); }
            return None;
        }
        let r = self.adds.first_mut().expect("there is the start of the floor");
        let to = (r.start + PIECE).smaller(r.end);
        self.sum = add(self.sum, &self.line.as_bytes()[r.start..to]);
        r.start = to;
        if r.start == r.end { self.adds.remove(0); }
        if !self.adds.is_empty() { return None; }
        self.line.replace_range(SUM, &format!("{:016x}", self.sum));
        Some(std::mem::take(&mut self.line))
    }
    /// All of it in its places but the sum.
    fn lines_up(&mut self, all: &str) {
        let asleep: Vec<&str> = self.asleep.iter().map(|l| &**l.text.get().expect("each has been written")).collect();
        self.line = String::with_capacity(all.len() + asleep.iter().map(|a| a.len() + 1).sum::<usize>() + self.start.len() + 64);
        self.line += &format!("gem{} {:016x} {:016x}", if asleep.is_empty() { 2 } else { 3 }, shape(), 0);
        self.adds = vec![SHAPE];
        for part in [Some(all), (!asleep.is_empty()).then(|| asleep.join(",")).as_deref(), Some(&*self.start)].into_iter().flatten() {
            self.line.push(' ');
            let from = self.line.len();
            self.line += part;
            self.adds.push(from..self.line.len());
        }
    }
    /// The rest of it at once.
    pub fn ends(mut self) -> String { loop { if let Some(line) = self.goes_on() { return line; } } }
}
/// Where the shape and the sum stand in a line.
const SHAPE: Range<usize> = 5..21;
const SUM: Range<usize> = 22..38;
/// What a sum begins with.
const NOTHING: u64 = 0xcbf2_9ce4_8422_2325;
fn add(sum: u64, b: &[u8]) -> u64 { b.iter().fold(sum, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)) }
/// The number that stands for a text in so many parts.
pub(crate) fn sum(parts: &[&str]) -> u64 { parts.iter().fold(NOTHING, |h, p| add(h, p.as_bytes())) }

impl World {
    /// Begins to write down the run as it stands now. None where there is none to go back to: see `save_exact`.
    pub fn save_begins(&self) -> Option<Writing> {
        let start = self.checkpoint_now();
        (!start.is_empty()).then(|| Writing { copy: Some(Packing::new(Box::new(self.clone()))), world: None, asleep: self.asleep.0.clone(), wakes: None, first: None, start, line: String::new(), adds: vec![], sum: NOTHING })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_are_the_bytes_they_were_made_of() {
        for n in 0..70usize {
            for fill in [0u8, 255, 0x5a] {
                let b: Vec<u8> = (0..n).map(|k| fill ^ (k as u8).wrapping_mul(if fill == 0x5a { 37 } else { 0 })).collect();
                let mut l = Letters::default();
                for b in b.chunks(7) { l.more(b); }
                let t = l.ends();
                assert_eq!(bytes(&t).as_deref(), Some(&b[..]), "{n} bytes");
                assert_eq!(t.chars().count(), 1 + (n * 8).div_ceil(15));
                assert!(t.chars().all(|c| c.len_utf16() == 1 && !c.is_whitespace()));
            }
        }
        for bad in ["", "A", "\u{3407}", "\u{3400}\u{340f}", "\u{3400}\u{3400}", "\u{3401}\u{3407}"] { assert_eq!(bytes(bad), None, "{bad:?}"); }
    }
    /// However long it takes, it is the run as it stood when it was begun.
    #[test]
    fn a_run_that_goes_on_is_written_as_it_was() {
        let mut w = World::above(3, crate::data::Delver::ALL[0]);
        w.set_stays(true);
        w.go_under(0);
        let (then, mut writes) = (w.clone(), w.save_begins().unwrap());
        assert!(w.asleep.0[0].text.get().is_none(), "nothing of it is written yet");
        let mut n = 0;
        let line = loop { if let Some(l) = writes.goes_on() { break l; } n += 1; w.step(&crate::state::Input::default()); };
        assert!(n > 5, "in {n} pieces");
        assert!(line == then.save_exact() && line != w.save_exact());
        let mut p = Packing::new(&then);
        while !p.goes_on() {}
        assert!(p.out.0 == then.save_pack(), "a field at a time gives other bytes");
        let back = World::resume(&line).expect("it reads back");
        assert_eq!((back.save_differs(&then), back.asleep.places().count()), (None, 1));
    }
}
