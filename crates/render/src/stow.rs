//! A weapon stays in its moving hand until it reaches the mount.
use gem_core::{Event, Player, wield::{DrawFrom, Hand, WeaponStow}};

#[derive(Default)]
pub(crate) struct Stows([Option<(WeaponStow, f32)>; 2]);

impl Stows {
    pub fn note(&mut self, events: &[Event], seat: usize) {
        for stow in events.iter().filter_map(|e| e.weapon_stow()).filter(|s| s.seat == seat) {
            self.0[stow.hand.index()] = Some((stow, 0.));
        }
    }

    pub fn step(&mut self, p: &Player, dt: f32, clear: [bool; 2]) {
        let mounts = p.slung_arms();
        for hand in Hand::ALL {
            let slot = &mut self.0[hand.index()];
            if let Some((stow, age)) = slot {
                let mounted = match stow.to {
                    DrawFrom::Hip => mounts[0] == Some(stow.weapon),
                    DrawFrom::Back => mounts[1] == Some(stow.weapon),
                    DrawFrom::Shoulder => p.back_weapon() == Some(stow.weapon),
                    DrawFrom::Carried => p.weapons.contains(&stow.weapon) && !p.arm_assigned(stow.weapon),
                    _ => false,
                };
                if *age >= stow.to.travel_time() || !clear[hand.index()]
                    || p.weapon_in(hand).is_some() || p.guards_with(hand) || !mounted
                {
                    *slot = None;
                } else {
                    *age += dt;
                }
            }
        }
    }

    pub fn frame(&self, hand: Hand) -> Option<(WeaponStow, f32)> {
        let (stow, age) = self.0[hand.index()]?;
        let progress = age / stow.to.travel_time();
        (progress < 1.).then_some((stow, progress))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, Weapon, World};

    #[test]
    fn putting_away_one_weapon_is_visible_until_it_meets_its_mount() {
        let mut w = World::party(7, &Delver::ALL[..2]);
        w.sit(1);
        w.player.weapons = vec![Weapon::Sword];
        let hand = Hand::Left;
        assert!(w.equip_in(hand, Weapon::Sword).is_empty());
        assert!(w.stow_arm(Weapon::Sword));
        let mut moving = Stows::default();
        moving.note(&w.events, 0);
        assert!(moving.frame(hand).is_none());
        moving.note(&w.events, 1);
        let half = DrawFrom::Hip.travel_time() * 0.5;
        moving.step(&w.player, half, [true; 2]);
        let (stow, u) = moving.frame(hand).unwrap();
        assert_eq!((stow.weapon, stow.to, u), (Weapon::Sword, DrawFrom::Hip, 0.5));
        assert!(moving.frame(hand.other()).is_none());
        moving.step(&w.player, half, [true; 2]);
        assert!(moving.frame(hand).is_none());
    }

    #[test]
    fn a_fresh_draw_takes_the_weapon_out_of_the_stow_pose() {
        let mut w = World::lab(7);
        w.player.weapons = vec![Weapon::Sword];
        let hand = w.player.weapon_hand();
        assert!(w.stow_arm(Weapon::Sword));
        let mut moving = Stows::default();
        moving.note(&w.events, w.seated());
        assert!(moving.frame(hand).is_some());
        assert!(w.equip_in(hand, Weapon::Sword).is_empty());
        moving.step(&w.player, 0., [true; 2]);
        assert!(moving.frame(hand).is_none());
    }

    #[test]
    fn both_hands_finish_sheathing_when_only_one_weapon_uses_the_hip_loop() {
        let mut w = World::lab(7);
        w.player.weapon = Weapon::Sword;
        w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
        w.player.slots = 16;
        let other = w.player.weapon_hand().other();
        assert!(w.equip_in(other, Weapon::Knife).is_empty());
        w.events.clear();
        assert!(w.sheath_loadout().is_empty());

        let mut moving = Stows::default();
        moving.note(&w.events, w.seated());
        let half = DrawFrom::Hip.travel_time() * 0.5;
        moving.step(&w.player, half, [true; 2]);
        let left = moving.frame(Hand::Left).unwrap();
        let right = moving.frame(Hand::Right).unwrap();
        assert!(left.1 > 0. && right.1 > 0.);
        assert!([left.0.to, right.0.to].contains(&DrawFrom::Hip));
        assert!([left.0.to, right.0.to].contains(&DrawFrom::Carried));
        moving.step(&w.player, half, [true; 2]);
        assert!(Hand::ALL.into_iter().all(|h| moving.frame(h).is_none()));
    }
}
