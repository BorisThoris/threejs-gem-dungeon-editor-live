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
        grip.at = grip.at + (t.from.at - floor.at - V(0., 0., 0.38)) * back;
        let pose = self.pose;
        let open = if t.lay.weapon.needs_both_hands() { smooth((t.progress() - 0.60) / 0.40) } else { 0. };
        pose.at_grip(grip, cam, 1. - smooth(t.progress() * 1.8), open, None, &mut parts);
        out.held_grip_limbs_open(pose.f, &parts, pose.shift, cam, pose.left, [open, smooth((t.progress() - 0.92) / 0.08 + back)]);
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
        if let Some((lay, seen)) = events.iter().rev().filter_map(|e| e.weapon_lay()).find_map(|lay| {
            let seen = recent[lay.hand.index()]?;
            (lay.seat == world.seated() && seen.seat == lay.seat && seen.weapon == lay.weapon).then_some((lay, seen))
        }) {
            let transfer = Transfer::new(lay, seen.grip).with_section(seen.section);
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
