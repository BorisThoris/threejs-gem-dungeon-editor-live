//! Rows of the bank as somebody in the lab would have them. A world that has some says so for as long as its own rules run
//! (`read`), and only on the thread they run on; everybody else goes on reading the bank as it is written. A run has none.

use crate::{Stuff, bank::Row};
use std::cell::Cell;

const N: usize = Stuff::ALL.len();
/// The whole bank again, with some numbers changed. Each change leaves the one before it behind for good: some two kilobytes,
/// and there is a hand behind every one of them.
#[derive(Clone, Copy)]
pub struct Rows(&'static [Row; N]);

thread_local! { static NOW: Cell<Option<Rows>> = const { Cell::new(None) }; }
#[inline]
pub(crate) fn row(s: Stuff) -> Option<&'static Row> { NOW.get().map(|r| &r.0[s as usize]) }

/// While this lives, `Stuff::row` answers with these rows, or, for None, with the bank's own.
#[must_use]
pub struct Reading(Option<Rows>);
pub fn read(rows: Option<Rows>) -> Reading { Reading(NOW.replace(rows)) }
impl Drop for Reading { fn drop(&mut self) { NOW.set(self.0); } }

/// Every number a row has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Number { Edge, Ball, Tinder, Lasts, Stands, Fuel, Comes, Takes, Passes, Melts, Freezes, Boils, /// These two are only looked at: the picture is painted before the lab opens.
    Gloss, Glow }
impl Number {
    pub const ALL: [Number; 14] = { use Number::*; [Edge, Ball, Tinder, Lasts, Stands, Fuel, Comes, Takes, Passes, Melts, Freezes, Boils, Gloss, Glow] };
    pub fn name(self) -> &'static str { use Number::*; match self { Edge => "edge", Ball => "ball", Tinder => "tinder", Lasts => "lasts", Stands => "stands", Fuel => "fuel", Comes => "comes", Takes => "takes", Passes => "passes", Melts => "melts", Freezes => "freezes", Boils => "boils", Gloss => "gloss", Glow => "glow" } }
    pub fn named(s: &str) -> Option<Number> { Number::ALL.into_iter().find(|n| n.name() == s) }
    /// None where the stuff has no such number.
    pub fn of(self, r: &Row) -> Option<f32> {
        use Number::*;
        let w = &r.warmth;
        match self { Edge => Some(r.edge), Ball => Some(r.ball), Tinder => Some(r.tinder), Lasts => r.flow.map(|f| f.lasts), Stands => r.flow.map(|f| f.stands), Fuel => r.flow.map(|f| f.fuel), Comes => Some(w.comes), Takes => Some(w.takes), Passes => Some(w.passes), Melts => w.melts.map(|m| m.0), Freezes => w.freezes.map(|m| m.0), Boils => w.boils, Gloss => Some(r.gloss as f32), Glow => Some(r.glow as f32) }
    }
    /// From where to where it may go in this row, and by how much at a time. None when it is not for changing: a number that
    /// is 0 says that the stuff does not do that at all, and the rules are written on that.
    fn range(self, r: &Row) -> Option<(f32, f32, f32)> {
        use Number::*;
        let now = self.of(r)?;
        Some(match self {
            Edge | Ball => (1., 20., 0.5),
            Tinder | Stands if now > 0. => (0.05, 1., 0.05),
            Lasts if now.is_finite() => (1., 600., 5.),
            Fuel if now > 0. => (0.5, 30., 0.5),
            // Ice comes frozen, whatever else.
            Comes => (-60., r.warmth.melts.map_or(1500., |m| m.0 - 1.), 10.),
            Takes if now > 0. => (0.01, 2., 0.05),
            Passes if r.warmth.takes > 0. => (0., 8., 0.25),
            Melts | Freezes => (-50., 200., 5.),
            Boils => (20., 800., 10.),
            _ => return None,
        })
    }
    fn set(self, r: &mut Row, to: f32) {
        use Number::*;
        let w = &mut r.warmth;
        match self {
            Edge => r.edge = to, Ball => r.ball = to, Tinder => r.tinder = to, Comes => w.comes = to, Takes => w.takes = to, Passes => w.passes = to, Boils => w.boils = Some(to),
            Lasts => if let Some(f) = &mut r.flow { f.lasts = to; }, Stands => if let Some(f) = &mut r.flow { f.stands = to; }, Fuel => if let Some(f) = &mut r.flow { f.fuel = to; },
            Melts => if let Some(m) = &mut w.melts { m.0 = to; }, Freezes => if let Some(m) = &mut w.freezes { m.0 = to; }, Gloss | Glow => {}
        }
    }
}

/// A stuff's row in these rows.
pub fn seen(rows: Option<Rows>, s: Stuff) -> &'static Row { rows.map_or(s.written(), |r| &r.0[s as usize]) }
/// One number changed. None when the bank could not have been written so.
pub fn with(rows: Option<Rows>, s: Stuff, n: Number, to: f32) -> Option<Rows> {
    let mut all: [Row; N] = std::array::from_fn(|i| *seen(rows, Stuff::ALL[i]));
    let (low, high, _) = n.range(&all[s as usize])?;
    if !to.is_finite() { return None; }
    let to = to.clamp(low, high);
    n.set(&mut all[s as usize], to);
    let w = all[s as usize].warmth;
    // What melts into something lies as deep as that does, and it freezes no higher than it melts.
    for k in [w.melts, w.freezes].into_iter().flatten().map(|m| m.1 as usize) {
        if n == Number::Stands { n.set(&mut all[k], to); }
        let o = &mut all[k].warmth;
        match n { Number::Melts => if let Some(f) = &mut o.freezes { f.0 = f.0.min(to); }, Number::Freezes => if let Some(m) = &mut o.melts { m.0 = m.0.max(to); }, _ => {} }
    }
    for r in &mut all { if let Some(m) = r.warmth.melts { r.warmth.comes = r.warmth.comes.min(m.0 - 1.); } }
    // The same as it is written is no change at all.
    if Stuff::ALL.iter().all(|s| all[*s as usize] == *s.written()) { return Some(Rows(plain())); }
    Some(Rows(Box::leak(Box::new(all))))
}
fn plain() -> &'static [Row; N] { static ALL: std::sync::OnceLock<[Row; N]> = std::sync::OnceLock::new(); ALL.get_or_init(|| Stuff::ALL.map(|s| *s.written())) }
/// The next value up or down.
pub fn turned(rows: Option<Rows>, s: Stuff, n: Number, up: bool) -> Option<Rows> {
    let r = seen(rows, s);
    let (now, (_, _, by)) = (n.of(r)?, n.range(r)?);
    // Onto the steps, so that going back comes back.
    let k = now / by;
    with(rows, s, n, if up { (k + 0.01).floor() + 1. } else { (k - 0.01).ceil() - 1. } * by)
}
/// What has been changed: which number of which stuff, and what it is now.
pub fn changes(rows: Option<Rows>) -> Vec<(Stuff, Number, f32)> {
    Stuff::ALL.into_iter().flat_map(|s| Number::ALL.into_iter().filter_map(move |n| { let now = n.of(seen(rows, s))?; (Some(now) != n.of(s.written())).then_some((s, n, now)) })).collect()
}
/// The arm of `Stuff::written` that would make it so, to paste.
pub fn printed(rows: Option<Rows>, s: Stuff) -> String {
    let mut t = format!("Stuff::{s:?} => const {{ &{:?} }},", seen(rows, s)).replace("inf", "f32::INFINITY");
    for o in Stuff::ALL { t = t.replace(&format!(", {o:?}))"), &format!(", Stuff::{o:?}))")); }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_read_here_and_now_and_nowhere_else() {
        let rows = with(None, Stuff::Iron, Number::Edge, 9.);
        assert_eq!(Stuff::Iron.row().edge, 4.);
        {
            let _it = read(rows);
            assert_eq!((Stuff::Iron.row().edge, Stuff::Bone.row()), (9., Stuff::Bone.written()));
            std::thread::spawn(|| assert_eq!(Stuff::Iron.row().edge, 4.)).join().unwrap();
            // A run inside of it reads the bank, and the lab goes on after.
            { let _run = read(None); assert_eq!(Stuff::Iron.row().edge, 4.); }
            assert_eq!(Stuff::Iron.row().edge, 9.);
        }
        assert_eq!(Stuff::Iron.row(), Stuff::Iron.written());
    }

    /// However far any number is turned, it is a bank the bank's own tests would pass.
    #[test]
    fn no_turn_makes_a_bank_that_could_not_be() {
        for s in Stuff::ALL { for n in Number::ALL { for up in [true, false] {
            let mut rows = None;
            for _ in 0..200 { match turned(rows, s, n, up) { Some(r) => rows = Some(r), None => break } }
            for s in Stuff::ALL {
                let (r, was) = (seen(rows, s), s.written());
                assert!(r.edge >= 1. && r.ball >= 1. && (0. ..=1.).contains(&r.tinder), "{n:?} {s:?}");
                assert_eq!((r.tinder > 0., r.warmth.takes > 0.), (was.tinder > 0., was.warmth.takes > 0.), "{n:?} {s:?}");
                if let Some(f) = r.flow { assert!(f.lasts > 0. && f.stands > 0. && f.stands <= 1. && (f.fuel > 0.) == (r.tinder > 0.)); }
                if let Some((at, into)) = r.warmth.melts {
                    let i = seen(rows, into);
                    assert!(i.warmth.freezes.unwrap().0 <= at && r.warmth.comes < at && i.flow.map(|f| f.stands) == r.flow.map(|f| f.stands), "{n:?} {up} {s:?}");
                }
            }
        } } }
        // There and back is nothing changed.
        let rows = turned(turned(None, Stuff::Iron, Number::Edge, true), Stuff::Iron, Number::Edge, false);
        assert!(rows.is_some() && changes(rows).is_empty());
        assert_eq!(changes(with(None, Stuff::Oil, Number::Fuel, 9.)), [(Stuff::Oil, Number::Fuel, 9.)]);
    }

    #[test]
    fn a_row_is_printed_as_it_would_be_written() {
        let t = printed(with(None, Stuff::Water, Number::Stands, 0.5), Stuff::Water);
        assert_eq!(t, "Stuff::Water => const { &Row { name: \"water\", edge: 1.0, ball: 1.0, cracks: 0, tinder: 0.0, gloss: 14, glow: 0, gleams: 0.0, flow: Some(Flow { lasts: 45.0, stands: 0.5, fuel: 0.0, rgb: [38, 62, 74] }), warmth: Warmth { comes: 12.0, takes: 0.03, passes: 0.0, melts: None, freezes: Some((0.0, Stuff::Ice)), boils: Some(100.0) }, grows: None, airs: Some(Airs { name: \"steam\", rises: 0.7, lasts: 3.5, spreads: 2.4, hides: 1.0, chokes: 0.0, scalds: 0.5, fuel: 0.0, rgb: [176, 186, 190] }) } },");
        assert!(printed(None, Stuff::Ice).contains("lasts: f32::INFINITY"));
        // That is Rust: what is pasted here is what `Stuff::Water` was printed as, but for the one number.
        use crate::bank::{Airs, Flow, Row, Warmth};
        const PASTED: &Row = const { &Row { name: "water", edge: 1.0, ball: 1.0, cracks: 0, tinder: 0.0, gloss: 14, glow: 0, gleams: 0.0, flow: Some(Flow { lasts: 45.0, stands: 0.35, fuel: 0.0, rgb: [38, 62, 74] }), warmth: Warmth { comes: 12.0, takes: 0.03, passes: 0.0, melts: None, freezes: Some((0.0, Stuff::Ice)), boils: Some(100.0) }, grows: None, airs: Some(Airs { name: "steam", rises: 0.7, lasts: 3.5, spreads: 2.4, hides: 1.0, chokes: 0.0, scalds: 0.5, fuel: 0.0, rgb: [176, 186, 190] }) } };
        assert_eq!(PASTED, Stuff::Water.written());
    }
}
