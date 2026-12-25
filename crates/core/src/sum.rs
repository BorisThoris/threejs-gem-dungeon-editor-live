//! How weight finds its way, for all that is built: the bays of a roof, the boards of a deck, the blocks of a wall. Every piece
//! gives a little towards where its own weight and what it is joined to would have it, round after round, until none moves. What
//! a piece may bear, and what becomes of it when that is too much, is up to whoever asks: see `frame`, `spans` and `masonry`.
//!
//! In whole numbers, so that it comes out the same on every machine and in whatever lies still nothing moves at all.

use gem_matter::same::Alike;
/// Of these there are so many to the weight of a grain of stone; and what a joint is as stiff as that is as stiff as one bay to the next.
pub const UNIT: i32 = 16;
pub const JOINT: i32 = 64;
/// Joined to nothing there.
pub const NONE: u32 = u32::MAX;
/// Nothing is bent further than this.
const MOST: i64 = 1 << 30;

/// So many grains of stone, or so many tiles times that, in units.
pub fn units(grains: f32) -> i32 { (grains * UNIT as f32).round() as i32 }
pub fn grains(units: i32) -> f32 { units as f32 / UNIT as f32 }
/// How stiff something is that is so many times as stiff as one bay to the next.
pub fn stiff(times: f32) -> i32 { (times * JOINT as f32).round() as i32 }

/// One of them for as long as nobody takes anything away: what it weighs, which others it is joined to and how stiffly, how
/// stiffly it is joined to what never gives, and how far it is bent.
#[derive(Clone, Copy, Debug)]
pub struct Piece { pub weighs: i32, pub near: [(u32, i32); 6], pub firm: i32, pub bends: i32, /// Where it goes if nothing at all holds it.
    pub adrift: i32, /// Which of the others in the list beside them it is joined to as well, from and to: a stone may touch twenty.
    pub more: (u32, u32), /// How far it went in the last round.
    pub went: i32 }
impl Piece {
    pub const fn new(weighs: i32, bends: i32) -> Piece { Piece { weighs, near: [(NONE, 0); 6], firm: 0, bends, adrift: bends, more: (0, 0), went: 0 } }
}

/// At most so many rounds, each piece in its turn and at once in its place; no more once none went as far as `quiet`. Says how
/// far the one did in the last of them that went furthest.
pub fn rounds(all: &mut [Piece], n: usize, quiet: i32) -> i32 { rounds_with(all, &[], n, quiet) }
/// The same for pieces with more beside them than one on every side: those are in a list of their own.
pub fn rounds_with(all: &mut [Piece], beside: &[(u32, i32)], n: usize, quiet: i32) -> i32 {
    // All that stays the same from round to round is worked out once: what a piece weighs, how stiffly it is held, by what.
    struct Held { k: usize, weighs: i64, stiff: i64, from: usize, upto: usize }
    let mut by: Vec<(u32, i32)> = Vec::with_capacity(beside.len());
    let mut bends: Vec<i32> = all.iter().map(|p| p.bends).collect();
    let mut held = Vec::with_capacity(all.len());
    for (k, p) in all.iter().enumerate() {
        let from = by.len();
        by.extend(p.near.iter().chain(&beside[p.more.0 as usize..p.more.1 as usize]).filter(|n| n.0 != NONE));
        let stiff = p.firm as i64 + by[from..].iter().map(|n| n.1 as i64).sum::<i64>();
        // One that nothing pulls at and that is where it goes by itself stays there.
        if stiff > 0 || p.adrift != p.bends { held.push(Held { k, weighs: p.weighs as i64 * JOINT as i64, stiff, from, upto: by.len() }); }
    }
    if n > 0 { for p in all.iter_mut() { p.went = 0; } }
    let mut most = 0;
    for _ in 0..n {
        most = 0;
        for h in &held {
            let was = bends[h.k];
            let to = if h.stiff > 0 {
                let pulls = by[h.from..h.upto].iter().fold(h.weighs, |a, &(o, j)| a + j as i64 * bends[o as usize] as i64);
                (pulls / h.stiff).clamp(-MOST, MOST) as i32
            } else { all[h.k].adrift };
            let by = to - was;
            // Half as far again as the mark, for it is on its way there with all the others. One off is there, or it would go to and
            // fro for ever.
            let by = if by.abs() <= 1 { 0 } else { by + by / 2 };
            bends[h.k] = (was as i64 + by as i64).clamp(-MOST, MOST) as i32;
            all[h.k].went = by;
            most = most.larger(by.saturating_abs());
        }
        if most < quiet { break; }
    }
    for (p, b) in all.iter_mut().zip(bends) { p.bends = b; }
    most
}

#[cfg(test)]
mod tests {
    use super::*;
    /// So many in a row, each as heavy as the next, the two at the ends joined to what never gives.
    fn row(n: usize) -> Vec<Piece> {
        (0..n).map(|k| { let mut p = Piece::new(units(4000.), 0); if k > 0 { p.near[0] = (k as u32 - 1, JOINT); } else { p.firm += JOINT; } if k + 1 < n { p.near[1] = (k as u32 + 1, JOINT); } else { p.firm += JOINT; } p }).collect()
    }

    #[test]
    fn it_bends_as_a_beam_does_and_then_lies_quite_still() {
        for n in [1, 4, 9, 20] {
            let mut all = row(n);
            assert_eq!(rounds(&mut all, 4000, 1), 0, "{n} of them");
            // The middle of a row of n is bent by half of (k + 1) times (n - k) of what one weighs.
            for (k, p) in all.iter().enumerate() { let to = units(4000.) as f32 * ((k + 1) * (n - k)) as f32 / 2.; assert!((p.bends as f32 - to).abs() < to * 0.002, "{k} of {n}: {} and not {to}", p.bends); }
            let was: Vec<i32> = all.iter().map(|p| p.bends).collect();
            rounds(&mut all, 100, 0);
            assert_eq!(was, all.iter().map(|p| p.bends).collect::<Vec<_>>(), "nothing creeps");
        }
    }
    #[test]
    fn what_nothing_holds_goes_and_what_weighs_nothing_stays() {
        let mut all = [Piece { adrift: 900, ..Piece::new(units(1.), 0) }, Piece { firm: JOINT, ..Piece::new(0, 0) }];
        rounds(&mut all, 100, 1);
        assert!((all[0].bends - 900).abs() <= 1 && all[1].bends == 0, "{all:?}");
    }
}
