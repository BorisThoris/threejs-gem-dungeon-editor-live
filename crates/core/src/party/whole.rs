//! A party as it stands, to the last bit, for a machine that comes to it late or has gone astray: the world as `crate::whole` packs
//! it, with the first one seated, and beside it everybody who stands aside. Only builds of the same rules hand it to each other.

use super::*;
use super::apart::Aside;
use crate::pack::{In, Out, Pack, pack};
use crate::whole::MOST;
use crate::writing::{bytes, letters, sum};

// The way to somebody is worked out again, as it is for the one who sits; what they see is filled before anybody asks it.
pack!(Own {
    scent, to_player, player_key, stride, loud_at, struck, still, reels_until, fell_on, brews, lamp_for, draft_at, plate_under, pitch, swing_tilt, edge, told_dull, coming, wants, salvaging, soothes_at,
} anew { view: vec![] });
pack!(Air { me, warned, tells, told });
pack!(Seat { player, delver, prompt, notice, notice_at, fate, haven, under, air, own, place, gone });
pack!(Aside { place, after, lamps });
pack!(After { mob, seat, till });

const HEAD: &str = "party9";
/// The same, from before a run could hold one of a kind.
const UNGIFTED: &str = "party8";
/// And from before a slime was made of lumps and a body knew the side it goes round by.
const UNCLUMPED: &str = "party7";
/// And from before a staff gathered.
const UNGATHERED: &str = "party6";
/// And from before dust hung in the air.
const DUSTLESS: &str = "party5";
/// And from when two that meet were known by their place in the table.
const PLACED: &str = "party4";

impl World {
    /// The party as it stands, in one line of text. Asked between two steps.
    pub fn party_whole(&self) -> String {
        let all = letters(&miniz_oxide::deflate::compress_to_vec(&self.party_pack(), 3));
        format!("{HEAD} {:016x} {all}", sum(&[&all]))
    }
    /// The same, not yet made small and sealed.
    pub fn party_pack(&self) -> Vec<u8> {
        let mut w = self.clone();
        w.sit(0);
        let mut o = Out(Vec::with_capacity(1 << 20), None);
        // Whoever lies there has no life left, which no world of one player can be saved with.
        w.player.lives.put(&mut o);
        w.player.lives = w.player.lives.max(1);
        w.put(&mut o);
        let rest = w.others_all();
        let awake: Vec<PlaceId> = w.links().awake().collect();
        let Party { mut out, seated: _, gone, after, aside, stair: _, said: _, lamps, got, turn: _, came, hands, share_mark, road_work, barter } = take(&mut w.party);
        if let Some(s) = out.first_mut() { **s = Seat::default(); }
        out.len().put(&mut o);
        for s in &out { s.put(&mut o); }
        ((gone, came), after, lamps, got).put(&mut o);
        // The places where the first one is not, and which of them are awake.
        (aside, awake).put(&mut o);
        rest.len().put(&mut o);
        for l in &rest { l.put(&mut o); }

        let more = road_work.is_some() || barter.written();
        if !hands.is_empty() || share_mark != 0 || more { (hands, share_mark).put(&mut o); }
        if more { (road_work, barter).put(&mut o); }
        o.0
    }
    /// And back: it goes on to the bit as the one it was written from. None for anything else than such a line.
    pub fn party_again(text: &str) -> Option<World> {
        let mut words = text.trim_end().splitn(3, ' ');
        let (head, of, all) = (words.next()?, words.next()?, words.next()?);
        if ![HEAD, UNGIFTED, UNCLUMPED, UNGATHERED, DUSTLESS, PLACED].contains(&head) || of != format!("{:016x}", sum(&[all])) { return None; }
        World::party_unpack_version(&miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes(all)?, MOST).ok()?, head == PLACED, head == PLACED || head == DUSTLESS, ![HEAD, UNGIFTED, UNCLUMPED].contains(&head), ![HEAD, UNGIFTED].contains(&head), head != HEAD)
    }
    /// Whoever leads a party can send anything, with the right sum under it: what comes of it can be played, or is None.
    pub fn party_unpack(packed: &[u8]) -> Option<World> { World::party_unpack_version(packed, false, false, false, false, false) }
    fn party_unpack_version(packed: &[u8], placed: bool, dustless: bool, no_gathers: bool, no_clump: bool, no_gifts: bool) -> Option<World> {
        let mut i = In::new(packed);
        (i.before_pairs, i.before_mob_rejoin, i.before_dust, i.before_gathers, i.before_clump, i.before_gifts) = (placed, placed, dustless, no_gathers, no_clump, no_gifts);
        let lives = i32::get(&mut i)?;
        let mut w = World::get(&mut i)?;
        let n = usize::get(&mut i).filter(|n| *n <= PARTY_MAX && *n != 1)?;
        let mut out: Vec<Box<Seat>> = vec![];
        for _ in 0..n { out.push(Box::new(Seat::get(&mut i)?)); }
        let ((gone, came), after, lamps, got) = Pack::get(&mut i)?;
        let (aside, awake): (Vec<Aside>, Vec<PlaceId>) = Pack::get(&mut i)?;
        let mut rest = vec![];
        for _ in 0..usize::get(&mut i).filter(|n| *n < 1000)? { rest.push(crate::places::Lifted::get(&mut i)?); }
        let (hands, share_mark): (Vec<crate::share::HandOff>, u32) = if i.left.is_empty() { Default::default() } else { Pack::get(&mut i)? };
        let (road_work, barter): (Option<crate::road::RoadWork>, crate::barter::Barters) = if i.left.is_empty() { Default::default() } else { Pack::get(&mut i)? };
        if !barter.sane(n) || hands.len() > PARTY_MAX || hands.iter().any(|h| h.giver >= n || h.receiver >= n || h.giver == h.receiver || !h.until.is_finite())
            || !i.left.is_empty() || i.other { return None; }
        if placed { for f in rest.iter_mut().map(|l| &mut l.floor).chain([&mut w.floor]) { crate::scrawl::reads_places(f); } }
        w.floor.count_things();
        w.player.holds_only_own();
        if let Some(text) = crate::save::get(w.checkpoint(), "locker") { w.home.lockers = crate::locker::Lockers::read(text)?; }
        w.save_sane()?;
        w.save_again()?;
        w.audit().ok()?;
        if let Some(work) = road_work {
            let cost = crate::tuning::road::WOOD;
            if !w.ways.above || work.wood > cost || (work.wood == cost) != w.home.road || work.founder && gone
                || work.finished_at.is_some_and(|t| !w.home.road || !f32::from_bits(t).is_finite()) { return None; }
        }
        for l in rest {
            let Some(l) = w.place_sane(l) else { continue };
            if awake.contains(&l.floor.place) { w.sim.links.awakens(l); } else { w.asleep.0.push(l.into()); }
        }
        if !w.links().awake().eq(awake.iter().copied()) { return None; }
        let is = |p: PlaceId| p == w.floor.place || awake.contains(&p);
        if !out.iter().skip(1).all(|s| is(s.place)) || !aside.iter().all(|a| is(a.place) && a.after.iter().all(|a| (a.seat as usize) < n) && a.lamps.iter().all(|l| (l.1 as usize) < n)) { return None; }
        w.party = Party { out, gone, after, aside, lamps, got, came, hands, share_mark, road_work, barter, ..Default::default() };
        if !w.party.after.iter().all(|a| (a.seat as usize) < n) || !w.party.lamps.iter().all(|l| l.0 < w.lights.len() && (l.1 as usize) < n) { return None; }
        for k in 1..n {
            w.sit(k);
            let has = w.player.lives;
            if !(0..100).contains(&has) { return None; }
            w.player.lives = has.max(1);
            w.player.holds_only_own();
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
