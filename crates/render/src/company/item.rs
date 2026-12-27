//! An observer sees the same slot and grip beat as the delver.

use crate::hands::{Hands, item::Reach};
use gem_core::{data::Family, item_use::ItemUse, tuning::{EYE_H, item_use::THROW, tossing}};
use gem_matter::{Figure, R, V, moves::{self, Does, Grip, Moves}, pitch, smooth, yaw};

pub(super) fn satchel(who: Figure, pose: &Moves, bob: f32) -> V {
    V(-0.26, 0., 0.82 + bob - pose.low * 0.24 - pose.slide * 0.2) * gem_matter::scale(who)
}

pub(super) struct Use {
    work: ItemUse,
    reach: Reach,
}

impl Use {
    pub(super) fn pose(work: ItemUse, who: Figure, bag: V, pose: &mut Moves, eyes: f32) -> Self {
        let reach = Reach::slot(work.slot as usize);
        let lead = reach.side();
        let progress = work.progress().min(1.);
        let recovery = work.recovery();
        let family = work.item.info().family;
        let rise = reach.raised(progress);
        let (does, beat) = match family {
            Family::Throw => (Does::Throw, 0.12 * rise + 0.38 * smooth(0.4, 1., progress) + 0.5 * recovery),
            Family::Potion => (Does::Drink, 0.74 * progress + 0.26 * recovery),
            Family::Scroll => (Does::Read, 0.74 * progress + 0.26 * recovery),
            _ => (Does::SetItem, 0.74 * progress + 0.26 * recovery),
        };
        (pose.does, pose.u, pose.left) = (Does::Nothing, 0., false);
        let eased = reach.reaches(progress);
        pose.lamp_hip = eased * (1. - smooth(0.64, 1., recovery));
        (pose.lamp, pose.guard, pose.left_ready) = (0., [0.; 2], false);
        let rest = moves::hand_grips(who, pose)[lead];
        (pose.does, pose.u, pose.left) = (does, beat, lead == 0);
        let ready = moves::hand_grips(who, pose)[lead];
        let size = gem_matter::scale(who);
        let from = reach.from(bag, size);
        let through = (from - rest.at).norm();
        let arc = V(-0.08, if lead == 0 { -0.13 } else { 0.13 }, 0.02) * (4. * rise * (1. - rise) * size);
        let turn = rest.turn.blend(gem_matter::aim(through, V(0., 0., 1.)), eased).blend(ready.turn, rise);
        let at = rest.at.lerp(from, eased).lerp(ready.at, rise) + arc;
        let by = if family == Family::Throw {
            let release = 1. - (1. / f32::from(THROW.0));
            let press = smooth(0.77, release, progress) * (1. - smooth(0., 0.28, recovery));
            // An unblocked cast leaves at the height and distance used by the loose item.
            let let_go = V(tossing::HAND, 0., eyes - (EYE_H - tossing::HIGH));
            at.lerp(let_go - V(0.04, 0., 0.06), press)
        } else { at };
        pose.reach[lead] = Some(Grip { at: by, turn });
        Self { reach, work }
    }

    pub(super) fn held(&self, hands: &[Grip; 2], tint: &[u8]) -> Option<(Figure, Grip)> {
        let work = self.work;
        if !self.reach.carries(work) { return None; }
        let figure = Hands::item_figure(work, tint);
        let at = hands[self.reach.side()].at;
        let progress = work.progress().min(1.);
        let side = if self.reach.side() == 0 { -1. } else { 1. };
        let tilt = match work.item.info().family {
            Family::Potion => -1.27 * smooth(0.45, 0.91, progress),
            Family::Throw => 0.48 * (1. - smooth(0.7, 1., progress)),
            Family::Scroll => -0.55,
            _ => 0.24 * smooth(0.48, 1., progress),
        };
        let turn = yaw(0.22 * side).then(pitch(tilt));
        Some((figure, Grip { at: at + V(0.04, 0., 0.06), turn: R::ID.blend(turn, self.reach.raised(progress)) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, Item, World};

    #[test]
    fn the_companion_takes_and_releases_the_star_with_the_hand_at_its_slot() {
        for (slot, hand) in [(0, 0), (7, 1)] {
            let mut w = World::lab(5);
            w.mobs.clear();
            w.player.slots = 16;
            w.player.items = vec![Item::ThrowingStar];
            w.player.gaps = (1 << slot) - 1;
            w.step(&Input { slot: slot + 1, ..Input::default() });
            let who = Figure::Courier;
            let grip = |w: &World| {
                let work = w.player.using.unwrap();
                let mut pose = Moves::default();
                let bag = satchel(who, &pose, 0.);
                let using = Use::pose(work, who, bag, &mut pose, w.player.eyes());
                let hands = moves::stand(who, &pose, &mut Vec::new());
                assert!(pose.reach[hand].is_some() && pose.reach[1 - hand].is_none());
                (using.held(&hands, &w.lore.tint), pose)
            };
            assert!(grip(&w).0.is_none(), "slot {slot}");
            for _ in 0..4 { w.step(&Input::default()); }
            assert_eq!(grip(&w).0.unwrap().0, Figure::ThrowingStar);
            assert_eq!(w.player.at(slot as usize), Some(Item::ThrowingStar));

            let mut interrupted = w.clone();
            interrupted.step(&Input { kick: true, ..Input::default() });
            assert!(interrupted.player.using.is_none());
            assert_eq!(interrupted.player.at(slot as usize), Some(Item::ThrowingStar));

            while w.player.using.unwrap().ticks < THROW.0 - 1 { w.step(&Input::default()); }
            let (_, star) = grip(&w).0.unwrap();
            let start = V(tossing::HAND, 0., w.player.eyes() - (EYE_H - tossing::HIGH));
            assert!((star.at - start).len() < 0.001, "slot {slot}");
            w.step(&Input::default());
            assert!(grip(&w).0.is_none());
            assert_eq!(w.player.at(slot as usize), None);
            assert_eq!(w.lost.iter().filter(|l| l.figure == Figure::ThrowingStar).count(), 1);
        }
    }
}
