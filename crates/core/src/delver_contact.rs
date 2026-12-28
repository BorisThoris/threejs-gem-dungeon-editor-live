//! A delver keeps their footing against the parts of a creature that are actually in the way.

use crate::blows::through_delver;
use crate::minds::Move;
use crate::sim::angle_gap;
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, PLAYER_R, crowd::*};
use crate::wall_pose::{Room, breadth, clusters};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, Zone, plan};

#[derive(Clone, Copy)]
struct Contact { at: V, n: V, time: f32, deep: f32, closing: f32, rake: bool }

impl World {
    /// Resolve standing contact with the seated delver. The party runs this once per occupied seat.
    pub(crate) fn keeps_apart(&mut self, m: &mut Mob) {
        if !m.fightable() { return; }
        // Whoever leans into a blow does not shove the delver out from under it. Only a delver who walks into them is still stopped.
        let p = &self.player;
        if m.leans_in() && V(p.vx, p.vy, 0.).dot(V(m.x - p.x, m.y - p.y, 0.)) <= 0. { return; }
        let Some(hit) = self.delver_contact(m) else { return };
        let cp = self.crowd_weight(m);
        let dp = if self.player.climbing() { 0. } else {
            let p = &self.player;
            let grip = if p.vz == 0. && !p.motion.swim { self.grips(p.x, p.y) } else { 0. };
            1. / (self.player_heft().larger(1.) * (1. + grip * BRACES))
        };
        if cp + dp == 0. { return; }
        let creature = cp / (cp + dp);
        let delver = 1. - creature;
        let approaching = V(m.px - m.x, m.py - m.y, 0.).dot(hit.n);
        let incoming = V(self.player.vx, self.player.vy, 0.).dot(hit.n).larger(0.);
        let radius = (plan(m.figure()).size.0 * 0.5).clamp(RADIUS.0, RADIUS.1);
        let far = hit.deep.smaller(SEPARATE + hit.closing * YIELDS);
        let left = self.crowd_slide(m, hit.n, radius, far * creature);
        let left = if dp > 0. { self.delver_slides(-hit.n, far * delver + left) } else { left };
        if cp > 0. { self.crowd_slide(m, hit.n, radius, left); }
        self.stops_at_the_shop(m);
        m.room = self.floor.room_of(m.x, m.y);

        // Cancel only motion into the meeting. A new bump can give way at the point where it was felt.
        if hit.closing > 0. {
            let speed = hit.closing / DT;
            self.player.vx -= hit.n.0 * speed * delver;
            self.player.vy -= hit.n.1 * speed * delver;
            if hit.time > SEAM && cp > 0. {
                if speed * creature >= REELS_AT { self.crowd_reel(m, hit.at, hit.n, speed * creature); }
                else if incoming > 0. {
                    m.steps_back(hit.n.1.arctangent2(hit.n.0), speed.smaller(incoming) * creature / crate::tuning::tumble::SLIDES);
                }
            }
        }
        // An unarmed creature can already have its hands up against its quarry before their roots are near enough to rake.
        if hit.rake && approaching > SEAM && m.mode == Mode::Chase && m.can_use(Move::Rake) {
            self.rakes_on_contact(m);
        }
    }

    /// Whoever is as tall as the player's eyes keeps out of them. It gives way itself, and where it cannot, the player does.
    pub(crate) fn keeps_from_face(&mut self, m: &mut Mob) {
        use crate::tuning::{EYE_H, fair::*};
        if !m.fightable() || matches!(m.mode, Mode::Sleep | Mode::Down) || m.h > 0.4 || m.kind == crate::map::MobKind::Crown { return; }
        // What throws itself at somebody means to arrive.
        if m.mode == Mode::Attack && m.wits.by.reach().dash > 0. { return; }
        let size = plan(m.figure()).size;
        let want = if self.player.moving { WALKED_INTO } else { APART * (size.1 / EYE_H).smaller(APART_MOST) };
        // Whoever has only its hands left has to come nearer than that to use them.
        let near = m.comes_within(m.best());
        let want = if near < want { want.smaller(near * AT_HAND) } else { want };
        let (dx, dy) = (m.x - self.player.x, m.y - self.player.y);
        let d = dx.hypotenuse(dy);
        if size.1 < EYE_H * 0.75 || d >= want || d < 1e-4 || self.mob_above(m).abs() > 1. { return; }
        let n = V(dx / d, dy / d, 0.);
        let left = self.crowd_slide(m, n, (size.0 * 0.5).clamp(RADIUS.0, RADIUS.1), (want - d) * (GIVES_WAY * DT).smaller(1.));
        if !self.player.climbing() { self.delver_slides(-n, left); }
        self.stops_at_the_shop(m);
        m.room = self.floor.room_of(m.x, m.y);
    }

    fn rakes_on_contact(&mut self, m: &mut Mob) {
        let seat = self.seated();
        self.turns_to_quarry(m);
        let quarry = self.seated();
        self.sit(seat);
        let dir = self.to_player(m).1;
        if quarry == seat && angle_gap(dir, m.face) <= crate::tuning::footing::FACES && self.sees_player(m, false) && !self.waits_its_turn() {
            self.draws_back(m);
        }
    }

    fn delver_slides(&mut self, n: V, far: f32) -> f32 {
        if far <= SEAM { return 0.; }
        let (x, y) = (self.player.x, self.player.y);
        self.slide_player(self.player.z, n.0 * far, n.1 * far, false);
        let p = &mut self.player;
        if (p.x, p.y) != (x, y) { p.room = self.floor.room_of(p.x, p.y); }
        (far - ((p.x - x) * n.0 + (p.y - y) * n.1)).larger(0.)
    }

    fn delver_contact(&self, m: &Mob) -> Option<Contact> {
        let p = &self.player;
        let f = m.figure();
        let bp = plan(f);
        let (wide, tall) = bp.size;
        let center = V(m.x, m.y, m.h + tall * 0.5);
        let reach = wide.larger(tall).larger(m.limp.iter().flat_map(|l| &l.limbs).filter(|l| l.mass > 0.)
            .map(|l| (l.at - center).len() + l.round.sqrt() * 2.).fold(0., Alike::larger));
        let feet = (V(p.px, p.py, p.pz), V(p.x, p.y, p.z));
        let base = (if self.floor.tall { m.pz } else { self.floor.ground_at(m.px, m.py) },
            if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) });
        let (start, end) = (V(m.px, m.py, base.0), V(m.x, m.y, base.1));
        let head = p.headroom();
        // Reject pairs by their relative root paths before asking the room for either pose.
        let middle = V(0., 0., center.2);
        through_delver(start + middle - feet.0, end + middle - feet.1, head, reach)?;
        let (mut was, mut now, mut spare) = (Vec::new(), Vec::new(), Default::default());
        m.stand_in(self, 0., &mut was, &mut spare);
        m.stand_in(self, 1., &mut now, &mut spare);
        let old_shift = V(0., 0., base.0) - feet.0;
        let new_shift = V(0., 0., base.1) - feet.1;
        let mut room = None;
        let mut met: Option<Contact> = None;
        let rake = if m.mode == Mode::Chase && m.foe_blows() && m.best() == Move::Rake && m.can_use(Move::Rake) { m.striking_zones(Move::Rake) } else { 0 };
        let mut has_rake = false;
        // What has roots stands with its trunk. Its stems bend aside for whoever walks among them.
        let bends = |z: Zone| m.rooted() && matches!(z, Zone::ArmL | Zone::ArmR);
        for (k, ((a, b), groups)) in was.iter().zip(&now).zip(clusters(f)).enumerate() {
            if m.striking_part(k) { continue; }
            let scale = breadth(a).larger(breadth(b));
            for group in groups {
                let (u, v) = (a.put(group.at) + old_shift, b.put(group.at) + new_shift);
                if through_delver(u, v, head, group.reach * scale).is_none() { continue; }
                for &i in &group.slots {
                    let s = &bp.slots[i];
                    if s.thin || bends(s.zone) || s.zone == Zone::Held || s.zone == Zone::Loose && !s.plate() || m.body.skin.get(i).is_some_and(|g| !g.held) { continue; }
                    let (u, v) = (a.put(s.at) + old_shift, b.put(s.at) + new_shift);
                    let r = bp.grain * s.big * scale * 0.5;
                    let Some(t) = through_delver(u, v, head, r) else { continue };
                    let at = u.lerp(v, t);
                    let d = if t <= SEAM && u.0 * v.0 + u.1 * v.1 >= 0. { v } else { at };
                    // A grain along the top or bottom belongs to the vertical pass if the round part is still outside the side.
                    let cap = (d.2 - head).larger(-d.2);
                    let across = d.0.hypotenuse(d.1);
                    let rim = (across - PLAYER_R).larger(0.);
                    if cap >= r * crate::tuning::falls::BEARS_UP && (cap.hypotenuse(rim) >= r - SEAM || r - cap < PLAYER_R + r - across) { continue; }
                    let mut n = V(d.0, d.1, 0.);
                    if n.dot(n) < SEAM * SEAM { n = V(m.x - p.x, m.y - p.y, 0.); }
                    if n.dot(n) < SEAM * SEAM { n = V(u.0 - v.0, u.1 - v.1, 0.); }
                    if n.dot(n) < SEAM * SEAM { continue; }
                    let n = n.norm();
                    let deep = PLAYER_R + r - v.dot(n);
                    // The piece was already alongside, and left through the top or bottom.
                    if deep <= SEAM || t <= SEAM && (v.2 < -r || v.2 > head + r) { continue; }
                    let stops = met.is_none_or(|h| t < h.time || t == h.time && deep > h.deep);
                    let can_rake = !has_rake && rake & (1 << s.zone as u8) != 0;
                    if !stops && !can_rake { continue; }
                    let base = feet.0.lerp(feet.1, t);
                    let here = base + at;
                    let there = base + V(0., 0., at.2.clamp(0., head));
                    let room = room.get_or_insert_with(|| Room::around_world(self, end + middle, reach + PLAYER_R));
                    if room.sweep(there, here, 0.).is_some() || room.shut(here, r) { continue; }
                    has_rake |= can_rake;
                    if stops { met = Some(Contact { at: here, n, time: t, deep, closing: (u - v).dot(n).larger(0.), rake: false }); }
                }
            }
        }
        met.map(|mut hit| { hit.rake = has_rake; hit })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;

    fn runs_at_rat(above: f32) -> (World, Mob) {
        let mut w = World::lab(5);
        (w.floor.things, w.floor.made) = Default::default();
        w.mobs.clear();
        w.lab_beast(MobKind::Rat, 9.5, 6.5);
        let mut m = w.mobs.remove(0);
        m.set(Mode::Idle);
        (m.face, m.since) = (0., 1.);
        let x = m.x - 0.15;
        let old = m.x - 0.95;
        let ground = w.floor.ground_at(m.x, m.y);
        (m.z, m.pz, m.px, m.py) = (ground, ground, m.x, m.y);
        let p = &mut w.player;
        (p.x, p.px, p.y, p.py) = (x, old, m.y, m.y);
        (p.vx, p.z, p.pz) = ((x - old) / DT, ground + above, ground + above);
        (w, m)
    }

    #[test]
    fn a_running_delver_and_a_rat_both_give_where_they_meet() {
        let (mut w, mut m) = runs_at_rat(0.);
        let (dx, mx, speed) = (w.player.x, m.x, w.player.vx);
        let hit = w.delver_contact(&m).expect("the running delver meets the rat's attached body");
        assert!(hit.time > 0. && hit.time < 1. && hit.n.0 > 0., "the rat began in front of the runner");
        w.keeps_apart(&mut m);
        assert!(w.player.x < dx && m.x > mx, "both bodies gave way along the permitted ground");
        assert!(w.player.vx < speed, "the delver lost forward speed at contact");
        assert!(m.limp.is_some() || m.slips.0 > 0., "the rat received part of the closing movement");
    }

    #[test]
    fn a_delver_can_clear_the_same_rat_without_a_push() {
        let (mut w, mut m) = runs_at_rat(1.);
        let (dx, mx, speed) = (w.player.x, m.x, w.player.vx);
        assert!(w.delver_contact(&m).is_none());
        w.keeps_apart(&mut m);
        assert_eq!((w.player.x, m.x, w.player.vx), (dx, mx, speed));
    }
}
