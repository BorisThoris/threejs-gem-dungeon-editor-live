//! A party as it stands, to the last bit, for a machine that comes to it late or has gone astray: the world as `crate::whole` packs
//! it, with the first one seated, and beside it everybody who stands aside. Only builds of the same rules hand it to each other.

use super::*;
use crate::pack::{In, Out, Pack, pack};
use crate::whole::MOST;
use crate::writing::{bytes, letters, sum};

// The way to somebody is worked out again, as it is for the one who sits; what they see is filled before anybody asks it.
pack!(Own {
    scent, to_player, player_key, stride, loud_at, struck, still, reels_until, fell_on, brews, lamp_for, draft_at, plate_under, pitch, swing_tilt, edge, told_dull, coming, wants, salvaging, soothes_at,
} anew { view: vec![] });
pack!(Air { me, warned, tells, told });
pack!(Seat { player, delver, prompt, notice, notice_at, fate, haven, under, air, own, gone });
pack!(After { mob, seat, till });

const HEAD: &str = "party2";

impl World {
    /// The party as it stands, in one line of text. Asked between two steps.
    pub fn party_whole(&self) -> String {
        let mut w = self.clone();
        w.sit(0);
        let mut o = Out(Vec::with_capacity(1 << 20), None);
        // Whoever lies there has no life left, which no world of one player can be saved with.
        w.player.lives.put(&mut o);
        w.player.lives = w.player.lives.max(1);
        w.put(&mut o);
        let Party { mut out, seated: _, gone, after, said: _, lamps, got, turn: _, came } = take(&mut w.party);
        if let Some(s) = out.first_mut() { **s = Seat::default(); }
        out.len().put(&mut o);
        for s in &out { s.put(&mut o); }
        ((gone, came), after, lamps, got).put(&mut o);
        let all = letters(&miniz_oxide::deflate::compress_to_vec(&o.0, 3));
        format!("{HEAD} {:016x} {all}", sum(&[&all]))
    }
    /// And back: it goes on to the bit as the one it was written from. None for anything else than such a line.
    pub fn party_again(text: &str) -> Option<World> {
        let mut words = text.trim_end().splitn(3, ' ');
        let (head, of, all) = (words.next()?, words.next()?, words.next()?);
        if head != HEAD || of != format!("{:016x}", sum(&[all])) { return None; }
        let packed = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes(all)?, MOST).ok()?;
        let mut i = In::new(&packed);
        let lives = i32::get(&mut i)?;
        let mut w = World::get(&mut i)?;
        let n = usize::get(&mut i).filter(|n| *n <= PARTY_MAX && *n != 1)?;
        let mut out: Vec<Box<Seat>> = vec![];
        for _ in 0..n { out.push(Box::new(Seat::get(&mut i)?)); }
        let ((gone, came), after, lamps, got) = Pack::get(&mut i)?;
        if !i.left.is_empty() || i.other { return None; }
        w.floor.count_things();
        w.save_sane()?;
        w.save_again()?;
        w.audit().ok()?;
        w.party = Party { out, gone, after, lamps, got, came, ..Default::default() };
        if !w.party.after.iter().all(|a| (a.seat as usize) < n) || !w.party.lamps.iter().all(|l| l.0 < w.lights.len() && (l.1 as usize) < n) { return None; }
        for k in 1..n {
            w.sit(k);
            let has = w.player.lives;
            if !(0..100).contains(&has) { return None; }
            w.player.lives = has.max(1);
            w.save_sane()?;
            w.player.lives = has;
            let s = &mut w.sim;
            s.to_player.again(&w.floor, &s.walk, s.player_key.1 == s.rev);
            s.view = vec![0; w.floor.tiles.len()];
        }
        w.sit(0);
        w.party.said.clear();
        if !(0..=w.player.max_lives).contains(&lives) { return None; }
        w.player.lives = lives;
        Some(w)
    }
}
