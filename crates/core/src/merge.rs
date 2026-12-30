//! The records of two machines that both went on from the same ones. Nothing that was found or done is lost, and nothing counts twice:
//! what has been added up since is added to the other's, and of a best there is the better.

use gem_matter::same::Alike;
use crate::home::Home;
use crate::hooks::HOOKS;
use crate::learn::Learnt;
use crate::state::Records;

/// All of the first, and then what only the second has.
fn both<T: Clone + PartialEq>(a: &[T], b: &[T]) -> Vec<T> { let mut v = a.to_vec(); for n in b { if !v.contains(n) { v.push(n.clone()); } } v }

/// `was` is what both began with; with nothing known of that, the default, and then what they had in common counts twice.
/// Whatever is about the machine and not about the player stays as it is in `ours`: so does how much of the run that lies here is in
/// `gems_ever` already. What was heard is put together by whoever can read it (`cloud`); here it is only not lost.
pub fn records(was: &Records, ours: &Records, theirs: &Records) -> Records {
    let sum = |f: fn(&Records) -> u32| f(theirs).saturating_add(f(ours).saturating_sub(f(was)));
    let (a, b) = (&ours.learnt, &theirs.learnt);
    let mut odd = if ours.odd.dry <= theirs.odd.dry { ours.odd.clone() } else { theirs.odd.clone() };
    odd.bare = ours.odd.bare.smaller(theirs.odd.bare);
    odd.met = both(&ours.odd.met, &theirs.odd.met);
    Records {
        runs: sum(|r| r.runs), escapes: sum(|r| r.escapes), gems_ever: sum(|r| r.gems_ever), best_haul: ours.best_haul.larger(theirs.best_haul), deepest: ours.deepest.larger(theirs.deepest),
        fastest: if ours.fastest.smaller(theirs.fastest) > 0. { ours.fastest.smaller(theirs.fastest) } else { ours.fastest.larger(theirs.fastest) },
        escaped_as: both(&theirs.escaped_as, &ours.escaped_as), deeds: both(&theirs.deeds, &ours.deeds), last_delver: ours.last_delver.or(theirs.last_delver), open: ours.open | theirs.open, odd,
        road_returns: ours.road_returns | theirs.road_returns,
        lake_practice: ours.lake_practice || theirs.lake_practice,
        counted: ours.counted, said: if ours.said.is_empty() { theirs.said.clone() } else { ours.said.clone() },
        learnt: Learnt {
            stuffs: both(&a.stuffs, &b.stuffs), met: both(&a.met, &b.met), told: both(&a.told, &b.told), did: both(&a.did, &b.did), found: both(&a.found, &b.found), beasts: both(&a.beasts, &b.beasts),
            lost: both(&a.lost, &b.lost), ate: both(&a.ate, &b.ate), still: both(&a.still, &b.still), gods: both(&a.gods, &b.gods), patterns: a.patterns | b.patterns,
        },
    }
}

/// The people above: whom one has met on either machine one has met. What they still hold against one is the worse of the two, and the
/// news they talk about is ours, if there is any. The hooks are for the lost of both, and the newest of them where there are too many.
pub fn home(ours: &Home, theirs: &Home) -> Home {
    let mut h = ours.clone();
    h.road |= theirs.road;
    h.hoist = h.hoist.newer(theirs.hoist);
    for (a, b) in h.folk.iter_mut().zip(&theirs.folk) { (a.met, a.dealt, a.sore) = (a.met | b.met, a.dealt | b.dealt, a.sore.larger(b.sore)); }
    if h.last.is_none() {
        h.last = theirs.last;
        for (a, b) in h.folk.iter_mut().zip(&theirs.folk) { a.told = b.told; }
    }
    h.gone = both(&theirs.gone, &ours.gone);
    h.gone.drain(..h.gone.len().saturating_sub(HOOKS));
    h
}
