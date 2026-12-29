//! What a blade made two of flows back into one, when it is left alone. The pieces of one whole make for each other as long as nobody is
//! within their reach and no blow has gone into them for a while, and once they have touched for long enough the smaller goes into the larger.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::mobs::open_line;
use crate::tries::MOBS;
use crate::tuning::power;

/// What a piece knows of the one it makes for.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rejoin {
    /// Where that stood at the last look, in tiles.
    pub to: Option<(f32, f32)>, /// For how long the two have touched, in seconds.
    pub touched: f32,
}
crate::pack::pack!(Rejoin { to, touched });

/// How wide it stands, whole, in tiles.
fn wide(m: &Mob) -> f32 { plan(m.figure()).size.0 }
/// What one of these is a piece of, or itself if it is a piece of nothing.
fn grows_into(kind: MobKind) -> MobKind { MOBS.into_iter().find(|k| *k != kind && nature(*k).is_some_and(|n| n.splits == Some(kind))).unwrap_or(kind) }

impl World {
    /// Whether anybody could strike it or be struck by it.
    fn beset(&self, m: &Mob) -> bool {
        let near = m.reaches(m.best()).near;
        self.everybody().any(|(_, p)| (p.x - m.x).hypotenuse(p.y - m.y) <= near)
    }
    /// Whether it is a piece of something, and is left alone.
    fn flows_back(&self, m: &Mob) -> bool {
        nature(m.kind).is_some_and(|n| n.splits.is_some()) && Kin::of(m).of != 0 && m.fightable() && matches!(m.mode, Mode::Idle | Mode::Chase)
            && m.has_control() && m.h < 0.4 && !m.stiff() && !m.burning() && self.time >= m.hurt_until + LEFT_ALONE && !self.beset(m)
    }
    /// The nearest other piece of the same whole that the same runs in, with nothing between, and how far apart their sides are. Of two as near
    /// it is the one with the lower id.
    fn mate(&self, a: usize, among: &[usize]) -> Option<(usize, f32)> {
        let m = &self.mobs[a];
        among.iter().copied().filter(|b| *b != a).filter_map(|b| {
            let o = &self.mobs[b];
            let gap = (o.x - m.x).hypotenuse(o.y - m.y).hypotenuse(o.z - m.z) - (wide(m) + wide(o)) * 0.5;
            (Kin::of(o).of == Kin::of(m).of && o.sap() == m.sap() && gap <= SEEKS && open_line(&self.floor, (m.x, m.y, m.z), (o.x, o.y), 0.3, &self.sim.walk)).then_some((b, gap))
        }).min_by(|p, q| p.1.against(&q.1).then(self.mobs[p.0].id.cmp(&self.mobs[q.0].id)))
    }
    /// Looks who is left alone, and makes one of any two that have touched for long enough.
    pub(super) fn rejoin_step(&mut self) {
        if !self.sim.beat.is_multiple_of(EVERY) { return; }
        let free: Vec<usize> = (0..self.mobs.len()).filter(|k| self.flows_back(&self.mobs[*k])).collect();
        let (mut now, mut pairs) = (vec![], vec![]);
        for &a in &free {
            let Some((b, gap)) = self.mate(a, &free) else { continue };
            let o = &self.mobs[b];
            // Only two that are each other's nearest: a third waits until they are one.
            let both = gap <= TOUCHES && self.mate(b, &free).is_some_and(|m| m.0 == a);
            let touched = if both { self.mobs[a].rejoin.touched.smaller(o.rejoin.touched) + EVERY as f32 * DT } else { 0. };
            if touched >= REJOINS && a < b { pairs.push((a, b)); }
            now.push((a, Rejoin { to: Some((o.x, o.y)), touched }));
        }
        for m in &mut self.mobs { m.rejoin = Rejoin::default(); }
        for (a, r) in now { self.mobs[a].rejoin = r; }
        if pairs.is_empty() { return; }
        let mut mobs = std::mem::take(&mut self.mobs);
        for (a, b) in pairs {
            let (left, right) = mobs.split_at_mut(b);
            let (one, other) = (&mut left[a], &mut right[0]);
            // The larger stays where it is, and of two alike the one with the lower id.
            if (other.body.left, one.id) > (one.body.left, other.id) { self.being_joins(other, one); } else { self.being_joins(one, other); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// It makes for the other piece, unless somebody is within reach. Says whether it does.
    pub(super) fn being_flows(&mut self, m: &mut Mob, speed: f32) -> bool {
        let Some(to) = m.rejoin.to else { return false };
        matches!(m.mode, Mode::Idle | Mode::Chase) && !self.beset(m) && self.errand(m, to, speed * FLOWS)
    }
    /// All of `o` goes into `m`, which becomes what the two are pieces of if there is enough for that. What finds no place lies on the floor.
    fn being_joins(&mut self, m: &mut Mob, o: &mut Mob) {
        for b in [&mut *m, &mut *o] { if b.body.skin.is_empty() { b.body = Body::of(b.figure(), true, b.body.rev); } }
        let (p, q) = (plan(m.figure()), plan(o.figure()));
        let theirs: Vec<(usize, Skin)> = (0..q.slots.len()).filter(|i| o.body.skin[*i].held).map(|i| (i, o.body.skin[i])).collect();
        let mut grown = m.clone();
        grown.kind = grows_into(m.kind);
        let mut left = theirs.clone();
        if grown.kind != m.kind {
            left.extend((0..p.slots.len()).filter(|i| m.body.skin[*i].held).map(|i| (i, m.body.skin[i])));
            (grown.body, grown.limp) = (Body::of(grown.figure(), false, m.body.rev), None);
            grown.body.ill = m.body.ill;
            let of = grown.figure();
            left = fills(&mut grown.body, of, left);
        }
        if grown.kind != m.kind && grown.enough() { (m.kind, m.body, m.limp) = (grown.kind, grown.body, None); }
        else { let of = m.figure(); left = fills(&mut m.body, of, theirs); }
        m.body.ill = m.body.ill.larger(o.body.ill);
        // It lives by its size, and by no more than there was in the two of them.
        let whole = nature(m.kind).map_or(1, |n| n.hp) * power(self.cycle);
        let share = (whole as f32 * m.body.left as f32 / m.body.skin.len() as f32).ceil() as i32;
        m.max_hp = share.larger(m.max_hp).smaller(m.max_hp + o.max_hp);
        m.hp = (m.hp + o.hp).smaller(m.max_hp);
        let (a, b) = (Kin::of(m), Kin::of(o));
        Kin { may: (a.may + b.may).smaller(PIECES), ..a }.tell(m);
        (m.wits.icy, m.wits.mixed) = (m.wits.icy || o.wits.icy, m.wits.mixed || o.wits.mixed);
        let to = self.within(m.x, m.y);
        for (k, (_, s)) in left.into_iter().enumerate() {
            let a = k as f32 * 2.4;
            let (x, y) = self.home(o.x + a.cosine() * 0.15, o.y + a.sine() * 0.15, o.h + 0.2, to);
            self.free(s.loose(x, y, o.h + 0.2, (a.cosine() * 0.5, a.sine() * 0.5, 0.7), false));
        }
        self.appetite_drops(o);
        o.body = Body::of(o.figure(), false, o.body.rev);
        (o.gone, o.hp) = (true, 0);
        o.set(Mode::Dead);
        for b in [&mut *m, o] { b.rejoin = Rejoin::default(); }
        self.being_says(m, OWN);
    }
}
