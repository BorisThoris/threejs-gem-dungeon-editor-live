//! Fit the delver's sleeves to the hands that carry a long weapon.

use crate::{grains::Grains, scene::laid_weapon::Transfer, weapon_mesh::{Vertex, grip::{self, Hold, HoldAt, Sleeve}}};
use gem_core::{Delver, Player, Weapon, ether::Body, seen, wield::Hand};
use gem_matter::{Figure, R, V, Zone, moves::{self, Grip, Moves}, smooth};

const ZONES: [Zone; 2] = [Zone::ArmL, Zone::ArmR];

#[derive(Default)]
pub(super) struct Arms {
    revision: u32,
    sleeves: [Option<Sleeve>; 2],
    skin: [Option<Body>; 3],
    scratch: Vec<Vertex>,
}

impl Arms {
    pub fn draw(&mut self, who: Delver, p: &Player, rev: &mut u32, body: &Body, figure: Figure, pose: &Moves,
        hands: [Grip; 2], grips: [Option<(Hold, f32)>; 2], yaw: R, origin: V, out: &mut Grains) -> Option<(u32, &Body)>
    {
        if grips.iter().all(Option::is_none) { return None; }
        if self.revision != body.rev {
            self.sleeves = ZONES.map(|zone| {
                let side = usize::from(zone == Zone::ArmR);
                let _view = moves::near_view(figure);
                let limb = seen::limb_of(who, p, 0, zone);
                Sleeve::of(&limb, side).map(|mut sleeve| { sleeve.batter(p, side); sleeve })
            });
            self.skin.fill(None);
            self.revision = body.rev;
        }
        let joints = moves::arm_joints(figure, pose);
        let masked = std::array::from_fn(|side| {
            let Some((hold, open)) = grips[side] else { return false; };
            self.sleeves[side].as_ref().is_some_and(|sleeve| sleeve.in_world(&mut out.weapon_mesh, &mut self.scratch,
                HoldAt { hold, grip: hands[side], side, open }, joints[side], yaw, origin))
        });
        let mask = u32::from(masked[0]) | u32::from(masked[1]) << 1;
        if mask == 0 { return None; }
        let skin = self.skin[(mask - 1) as usize].get_or_insert_with(|| {
            let covered = seen::body_under_sleeves(who, p, *rev, masked);
            *rev = covered.rev;
            covered
        });
        Some((mask, skin))
    }
}

pub(super) fn grips(holding: Option<Weapon>, hand: Hand, brace: f32, transfer: Option<Transfer>) -> [Option<(Hold, f32)>; 2] {
    let weapon = transfer.map(|t| t.lay.weapon).or(holding).filter(|w| matches!(w, Weapon::Maul | Weapon::Greatsword));
    let Some(hold) = weapon.and_then(|w| grip::hold(w.arm())) else { return [None; 2]; };
    let hand = transfer.map_or(hand, |t| t.lay.hand);
    let [lead, support] = if let Some(t) = transfer {
        if t.thrown() {
            [smooth(0.12, 0.52, t.progress()), smooth(0., 0.36, t.progress())]
        } else { [smooth(0.92, 1., t.progress() + t.withdrawal()), smooth(0.60, 1., t.progress())] }
    } else { [0., 1. - smooth(0., 1., brace)] };
    let mut grips = [None; 2];
    grips[hand.other().index()] = Some((hold, lead));
    if transfer.is_some() || brace > 0.6 { grips[hand.index()] = Some((hold, support)); }
    grips
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;

    #[test]
    fn both_heavy_grips_use_world_depth_and_keep_the_class_sleeves() {
        for &who in Delver::ALL {
            let world = World::lab(7);
            let p = &world.player;
            let figure = seen::figure(who);
            let body = seen::body(who, p, 0);
            let mut revision = body.rev;
            let mut arms = Arms::default();
            let mut out = Grains::default();
            for weapon in [Weapon::Maul, Weapon::Greatsword] {
                for hand in Hand::ALL {
                    let mut pose = Moves { left_ready: hand == Hand::Left, ..Default::default() };
                    let lead = hand.other().index();
                    pose.reach[lead] = Some(moves::hand_grips(figure, &pose)[lead]);
                    super::super::melee::brace_lift(p, figure, hand, &mut pose, &mut 1., (weapon, 1.));
                    let hands = moves::hand_grips(figure, &pose);
                    let (mask, skin) = arms.draw(who, p, &mut revision, &body, figure, &pose, hands,
                        grips(Some(weapon), hand, 1., None), R::ID, V::default(), &mut out).expect("both arms have a surface");
                    assert_eq!(mask, 3, "{who:?} {weapon:?} {hand:?}");
                    assert!(ZONES.iter().all(|&zone| skin.share(zone) == 0. && body.share(zone) == 1.));
                    assert!(out.weapon_mesh.iter().all(|v| v.depth == 1. && v.at.iter().all(|x| x.is_finite())));
                    out.weapon_mesh.clear();
                }
            }
        }
    }
}
