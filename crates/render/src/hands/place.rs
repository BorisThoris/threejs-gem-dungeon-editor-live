//! Lower the live loose body from the last drawn grip to the floor.

use super::{floor::HandPose, smooth};
use crate::{camera::Camera, grains::Grains, level::Level, scene::laid_weapon::Transfer};
use gem_core::{Act, Event, Weapon, World, wield::Hand};
use gem_matter::{R, V, aim, moves::Grip};

#[derive(Clone, Copy)]
pub(super) struct Seen {
    seat: usize,
    weapon: Weapon,
    pose: HandPose,
    grip: Grip,
    section: R,
}

impl Seen {
    #[cfg(test)]
    pub(super) fn grip(self) -> Grip { self.grip }

    pub fn new(seat: usize, weapon: Weapon, pose: HandPose, cam: &Camera, made: Option<gem_core::make::Make>) -> Self {
        Self::at(seat, weapon, pose, pose.world_part(cam), made)
    }

    pub(super) fn at(seat: usize, weapon: Weapon, pose: HandPose, part: gem_matter::Part, made: Option<gem_core::make::Make>) -> Self {
        let turn = aim(part.turn.2, part.turn.0);
        let grip = Grip { at: part.at, turn };
        let (length, width) = gem_core::make::proportions(weapon, made);
        let side = if pose.left { -1. } else { 1. };
        // Preserve the drawn blade's proportions and framing at the start of the release.
        let section = R(turn.back(part.turn.0) * width, turn.back(part.turn.1) * (width * side), turn.back(part.turn.2) * length);
        Self { seat, weapon, pose, grip, section }
    }
}

pub(super) struct Placement {
    transfer: Transfer,
    pose: HandPose,
}

impl Placement {
    fn draw(&self, world: &World, level: &Level, cam: &Camera, alpha: f32, out: &mut Grains) {
        let t = self.transfer;
        let mut parts = std::mem::take(&mut out.spare[0]);
        let Some(frame) = t.frame(world, level, alpha, &mut parts) else { out.spare[0] = parts; return; };
        let mut grip = frame.grip;
        let floor = frame.floor;
        frame.draw(&mut parts, out);
        let back = t.withdrawal();
        let pose = self.pose;
        let (support, release) = if t.thrown() {
            grip = t.follow_through(floor);
            (smooth(t.progress() * 2.8), smooth((t.progress() - 0.12) / 0.40))
        } else {
            grip.at = grip.at + (t.from.at - floor.at - V(0., 0., 0.38)) * back;
            (smooth((t.progress() - 0.60) / 0.40), smooth((t.progress() - 0.92) / 0.08 + back))
        };
        let open = if t.lay.weapon.needs_both_hands() { support } else { 0. };
        pose.at_grip(grip, cam, 1. - smooth(t.progress() * 1.8), open, None, &mut parts);
        out.held_grip_limbs_open(pose.f, &parts, pose.shift, cam, pose.left, [open, release]);
        out.spare[0] = parts;
    }
}

impl super::Hands {
    pub(crate) fn prepare_placement(&mut self, world: Option<&World>, events: &[Event], dt: f32) -> Option<u32> {
        let recent = std::mem::take(&mut self.last_held);
        let Some(world) = world.filter(|w| {
            let p = &w.player;
            matches!(p.act, Act::Idle | Act::Walk | Act::Run) && p.using.is_none() && !p.climbing() && !p.motion.swim
        }) else { self.placement = None; return None; };
        if let Some(p) = &mut self.placement
            && (p.transfer.lay.seat != world.seated() || !p.transfer.step(world, dt))
        { self.placement = None; }
        if let Some((lay, thrown, seen)) = events.iter().rev().filter_map(|e| e.weapon_release()).find_map(|(lay, thrown)| {
            let seen = recent[lay.hand.index()]?;
            (lay.seat == world.seated() && seen.seat == lay.seat && seen.weapon == lay.weapon).then_some((lay, thrown, seen))
        }) {
            let transfer = Transfer::new(lay, seen.grip).with_section(seen.section).for_throw(thrown);
            if transfer.live(world) { self.placement = Some(Placement { transfer, pose: seen.pose }); }
        }
        self.placement.as_ref().and_then(|p| p.transfer.hidden())
    }

    pub(crate) fn draw_placement(&self, world: &World, level: &Level, cam: &Camera, alpha: f32, out: &mut Grains) {
        if let Some(placement) = &self.placement { placement.draw(world, level, cam, alpha, out); }
    }

    pub(super) fn placing(&self, hand: Hand) -> bool {
        self.placement.as_ref().is_some_and(|p| p.transfer.lay.hand == hand || p.transfer.lay.weapon.needs_both_hands())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, tuning::DT};

    #[test]
    fn both_blades_follow_through_when_steady_hands_trade_the_lead() {
        let run = |swap: bool| {
            let mut world = World::lab(5);
            world.mobs.clear();
            world.player.weapons = vec![Weapon::Sword, Weapon::Knife];
            world.player.weapon = Weapon::Sword;
            assert!(world.equip_in(Hand::Left, Weapon::Knife).is_empty());

            let _arms = gem_matter::moves::near_view(gem_core::seen::figure(world.delver));
            let mut hands = super::super::Hands::default();
            let mut out = Grains::default();
            let mut camera = Camera::default();
            camera.tan = (1., 9. / 16.);
            let mut frame = |world: &World| {
                out.begin(DT, gem_core::inspect::Lens::Off);
                out.wear_arms(world);
                camera.follow(world, 0., gem_core::View::default(), 0., DT, false);
                hands.hold(world, &world.events, &camera, &mut out, (640., 360.), world.time, DT, false, false, None);
                hands.last_held
            };
            let grips = |items: [Option<Seen>; 2]| items.map(|item| item.expect("both weapons are drawn").grip);
            for _ in 0..65 {
                world.step(&Input::default());
                frame(&world);
            }
            let ready = grips(frame(&world));
            world.step(&Input { offhand: true, ..Default::default() });
            assert_eq!((world.player.act, world.player.weapon_hand()), (Act::Attack, Hand::Left));
            let started = grips(frame(&world));
            for h in Hand::ALL {
                let i = h.index();
                let travel = (started[i].at - ready[i].at).len();
                let angle = (started[i].turn.2 - ready[i].turn.2).len();
                assert!(travel < 0.045 && angle < 0.05, "{h:?} leaves the ready grip by {travel:.3} and turns by {angle:.3}");
            }
            let left = Hand::Left.index();
            let right = Hand::Right.index();
            let mut travel = 0f32;
            for _ in 0..65 {
                world.step(&Input::default());
                let grip = grips(frame(&world))[left];
                travel = travel.max((grip.at - ready[left].at).len());
                if world.player.act != Act::Attack { break; }
            }
            assert!(travel > 0.16, "the knife follows its stroke, moving {travel:.3}");
            world.step(&Input { attack: swap, ..Default::default() });
            assert_eq!(world.player.weapon_hand(), if swap { Hand::Right } else { Hand::Left });
            let swapped = grips(frame(&world));
            if swap {
                assert_eq!(world.player.act, Act::Attack);
                let travel = (swapped[right].at - ready[right].at).len();
                assert!(travel < 0.045, "the sword starts from its ready grip, moving {travel:.3}");
            }
            let follow = std::array::from_fn::<_, 5, _>(|_| {
                world.step(&Input::default());
                grips(frame(&world))[left]
            });
            (swapped[left], follow)
        };
        let (held, rest) = run(false);
        let (swapped, followed) = run(true);
        for (frame, (a, b)) in [(held, swapped)].into_iter().chain(rest.into_iter().zip(followed)).enumerate() {
            let place = (a.at - b.at).len();
            let angle = (a.turn.2 - b.turn.2).len();
            assert!(place < 0.02 && angle < 0.025, "frame {frame}: the knife's recovery moved by {place:.3} and turned by {angle:.3} when the sword began");
        }
    }
}
