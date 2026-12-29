//! How much of a body's weight the legs can take, and where the remaining parts go to catch it.

use crate::blows::through_delver;
use crate::minds::Move;
use crate::state::{Mob, Mode};
use crate::tuning::minds::{DRAWN, LANE_NEAR, LANE_STEP, LANE_STEPS, MIN_SWING_STEP, SWING_S, SWING_TOUCH};
use crate::tuning::{DT, PLAYER_R};
use crate::tuning::ether::*;
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Can, Figure, Part, R, V, Zone, anatomy, pitch, plan, pose, roll, strike};
use std::f32::consts::TAU;
use std::sync::OnceLock;

const LEGS: [Zone; 2] = [Zone::LegL, Zone::LegR];
const ARMS: [Zone; 2] = [Zone::ArmL, Zone::ArmR];

impl Mob {
    /// Each leg earns its own footing. A body with another way of moving has no loss of footing here.
    pub(crate) fn leg_support(&self) -> [f32; 2] {
        if self.body.skin.is_empty() { return [1.; 2]; }
        let Some(o) = anatomy(self.figure()).organs.iter().find(|o| o.can == Can::Walk && o.of == LEGS) else { return [1.; 2] };
        LEGS.map(|z| ((self.body.share(z) - o.none) / (o.full - o.none)).clamp(0., 1.))
    }

    pub(crate) fn crawl_low(&self) -> f32 { (1. - self.leg_support().into_iter().sum::<f32>()).larger(0.) }

    fn pull_phase(&self) -> f32 { (self.t * TAU / CRAWL_CYCLE).sine() }

    /// The hand in contact pulls, then releases as the other comes through.
    pub(crate) fn crawl_traction(&self) -> f32 {
        let wave = self.pull_phase();
        let pull = wave.larger(0.) * self.limb(Zone::ArmL) + (-wave).larger(0.) * self.limb(Zone::ArmR);
        CRAWL_TRACTION + (1. - CRAWL_TRACTION) * pull
    }

    /// The hand the crawling posture means to plant, if its palm is still there.
    pub(crate) fn wants_palm(&self) -> Option<Zone> {
        if self.crawl_low() <= 0. || self.flies() || self.falling() || matches!(self.mode, Mode::Dead | Mode::Sleep) || self.laid_low() { return None; }
        let left = self.pull_phase() > 0.;
        let arms = if left { ARMS } else { [ARMS[1], ARMS[0]] };
        arms.into_iter().find(|&z| self.limb(z) >= crate::tuning::footing::PURCHASE && !palms(self.figure(), z).is_empty())
    }

    /// The desired posture before the falling body and its joints catch up with it.
    pub(crate) fn brace(&self, out: &mut [Part], tips: f32, rolls: f32) -> Option<(R, V)> {
        let [l, r] = self.leg_support();
        if l + r == 2. || matches!(self.mode, Mode::Dead | Mode::Sleep) || self.laid_low() { return None; }
        let f = self.figure();
        let p = plan(f);
        // One leg can hold the weight. With less than one leg, the chest comes down towards the hands.
        let low = (1. - l - r).larger(0.);
        let stride = ((self.x - self.px).hypotenuse(self.y - self.py) / CRAWL_STEP).smaller(1.);
        let wave = self.pull_phase();
        if low > 0. {
            let a = joints(f);
            for (i, z) in ARMS.into_iter().enumerate() {
                let Some(root) = a.root[i] else { continue };
                let s = &p.slots[root];
                let at = out[s.part as usize].put(s.at);
                let pull = if i == 0 { -wave } else { wave };
                let reach = low * self.body.share(z) * CRAWL_REACH * (stride * pull - tips);
                let turn = pitch(reach);
                for (part, own) in out.iter_mut().zip(&a.own) {
                    if *own == Some(i) { *part = Part { at: at + turn.go(part.at - at), turn: turn.then(part.turn) }; }
                }
            }
            if let Some(neck) = a.neck {
                let s = &p.slots[neck];
                let at = out[s.part as usize].put(s.at);
                let turn = pitch(-low * self.can(Can::See) * CRAWL_LOOK);
                for &k in &a.head {
                    let part = &mut out[k as usize];
                    *part = Part { at: at + turn.go(part.at - at), turn: turn.then(part.turn) };
                }
            }
        }
        let turn = roll((r - l) * LIMP_LEANS + rolls * (1. - low)).then(pitch(low * CRAWL_LEANS + tips * (1. - low) + tips * low * CRAWL_TIPS));
        let mut bottom = f32::MAX;
        for (i, s) in p.slots.iter().enumerate() {
            if matches!(s.zone, Zone::Held | Zone::Loose) || self.body.skin.get(i).is_some_and(|s| !s.held) { continue; }
            bottom = bottom.smaller(turn.go(out[s.part as usize].put(s.at)).2);
        }
        let lift = if bottom == f32::MAX { 0. } else { p.grain * 0.5 - bottom };
        Some((turn, V(-p.size.1 * CRAWL_CENTRE * low, (r - l) * p.grain, lift)))
    }
}

impl Mob {
    /// How far it turns with the blow it is at, for what it still has to strike with.
    pub(crate) fn lane(&self) -> f32 {
        let f = self.figure();
        static ALL: [OnceLock<Lanes>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
        let make = || [Move::Blow, Move::Rake].map(|by| lanes(f, self.striking_zones(by), self.comes_within(by)));
        let all = match gem_matter::sheet::of(f) { Some(s) => s.keep(14, make), None => ALL[f as usize].get_or_init(make) };
        let has = ARMS.map(|z| self.limb(z) >= crate::tuning::footing::PURCHASE);
        all[(self.wits.by == Move::Rake) as usize][match has { [true, false] => 1, [false, true] => 2, _ => 0 }]
    }
}

/// For a blow and for a rake: how far round it turns with both arms, with the left alone and with the right alone.
type Lanes = [[f32; 3]; 2];

/// None at all if anything it strikes with meets somebody straight ahead, and otherwise the turn that brings most of it down on them.
fn lanes(f: Figure, zones: u16, near: f32) -> [f32; 3] {
    const TURNS: usize = LANE_STEPS * 2 + 1;
    let bit = |z: Zone| 1u16 << z as u8;
    let with = [zones, zones & !(bit(ARMS[1]) | bit(Zone::Held)), zones & !bit(ARMS[0])];
    // Straight ahead first, and then from the smallest turn to the widest.
    let turns: [f32; TURNS] = std::array::from_fn(|i| i.div_ceil(2) as f32 * LANE_STEP * if i % 2 == 1 { -1. } else { 1. });
    // Seen from the body, whoever is meant goes round the other way.
    let at = turns.map(|a| { let (s, c) = a.sine_cosine(); LANE_NEAR.map(|k| V(c * near * k, -s * near * k, 0.)) });
    let (p, falls) = (plan(f), strike(f));
    let mut hits = [[0u32; TURNS]; 3];
    let (mut was, mut now) = (vec![], vec![]);
    pose(f, Act::Attack, falls * DRAWN, &mut was);
    for k in 0..=(SWING_TOUCH / DT) as usize {
        pose(f, Act::Attack, falls + (1. - falls) * (k as f32 * DT / SWING_S).smaller(1.), &mut now);
        for s in p.slots.iter().filter(|s| zones & bit(s.zone) != 0) {
            let (a, b) = (was[s.part as usize].put(s.at), now[s.part as usize].put(s.at));
            let r = p.grain * s.big * 0.5;
            // It passes nowhere near how far off anybody would stand.
            let way = (b - a).len() + PLAYER_R + r;
            let far = b.0.hypotenuse(b.1);
            if (b - a).len() < MIN_SWING_STEP || far + way < near * LANE_NEAR[0] || far - way > near { continue; }
            for (i, stands) in at.iter().enumerate() {
                let n = stands.iter().filter(|q| through_delver(a - **q, b - **q, crate::heights::HEAD, r).is_some()).count() as u32;
                for (all, z) in hits.iter_mut().zip(with) { if z & bit(s.zone) != 0 { all[i] += n; } }
            }
        }
        std::mem::swap(&mut was, &mut now);
    }
    hits.map(|n| {
        if n[0] > 0 { return 0.; }
        let mut best = 0;
        for i in 1..TURNS { if n[i] > n[best] { best = i; } }
        turns[best]
    })
}

/// The shoulder is the top of a resting arm, and the neck is at the base of the head.
struct Joints { root: [Option<usize>; 2], own: Vec<Option<usize>>, neck: Option<usize>, head: Vec<u16>, palms: [Vec<usize>; 2] }

pub(crate) fn palms(f: Figure, z: Zone) -> &'static [usize] {
    ARMS.iter().position(|&arm| arm == z).map_or(&[], |k| &joints(f).palms[k][..])
}
fn joints(f: Figure) -> &'static Joints {
    static ALL: [OnceLock<Joints>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let p = plan(f);
        let mut rest = vec![];
        pose(f, Act::Idle, 0., &mut rest);
        let mut a = Joints { root: [None; 2], own: vec![None; p.parts], neck: None, head: vec![], palms: [vec![], vec![]] };
        let mut high = [f32::MIN; 2];
        let mut low = f32::MAX;
        for (i, s) in p.slots.iter().enumerate() {
            let part = s.part as usize;
            if s.over == Zone::Head {
                a.head.push(s.part);
                let h = rest[part].put(s.at).2;
                if s.zone == Zone::Head && h < low { low = h; a.neck = Some(i); }
            }
            let Some(side) = ARMS.iter().position(|z| *z == s.over).or_else(|| (s.zone == Zone::Held).then_some(1)) else { continue };
            a.own[part] = Some(side);
            let h = rest[part].put(s.at).2;
            if s.zone == ARMS[side] && h > high[side] { high[side] = h; a.root[side] = Some(i); }
        }
        for (k, z) in ARMS.into_iter().enumerate() {
            let Some(root) = a.root[k] else { continue };
            let shoulder = rest[p.slots[root].part as usize].put(p.slots[root].at);
            let d = |s: &gem_matter::Slot| (rest[s.part as usize].put(s.at) - shoulder).len();
            let skin = || p.slots.iter().enumerate().filter(|(_, s)| s.zone == z && !s.worn && !s.thin);
            let reach = skin().map(|(_, s)| d(s)).fold(0., Alike::larger);
            a.palms[k].extend(skin().filter(|(_, s)| d(s) >= reach - p.grain * 2.).map(|(i, _)| i));
        }
        a.head.sort_unstable();
        a.head.dedup();
        a
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(10, make), None => ALL[f as usize].get_or_init(make) }
}
