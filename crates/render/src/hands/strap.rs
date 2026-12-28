//! How a weapon travels between a live grip and the place it is carried.

use gem_core::{Event, Player, Weapon, wield::{DrawFrom, FloorPickup, Hand, WeaponDraw}};
use gem_matter::V;

#[derive(Clone, Copy, Default)]
enum Route { #[default] Low, Hip, Back, Floor, Exchange, Shoulder }

impl From<DrawFrom> for Route {
    fn from(place: DrawFrom) -> Self {
        match place {
            DrawFrom::Carried => Self::Low,
            DrawFrom::Hip => Self::Hip,
            DrawFrom::Back => Self::Back,
            DrawFrom::Shoulder => Self::Shoulder,
            DrawFrom::Floor => Self::Floor,
            DrawFrom::OtherHand => Self::Exchange,
        }
    }
}

impl Route {
    fn from_mounts(weapon: Weapon, mounts: [Option<Weapon>; 3]) -> Self {
        if mounts[0] == Some(weapon) { Self::Hip }
        else if mounts[1] == Some(weapon) { Self::Back }
        else if mounts[2] == Some(weapon) { Self::Shoulder }
        else { Self::Low }
    }

    fn pose(self, down: f32) -> (V, f32, f32) {
        let arc = 4. * down * (1. - down);
        let (shift, turn, tilt) = match self {
            Self::Low => (V(-0.19 * down, 0.26 * arc, -0.64 * down), 0.12 * arc, -0.17 * down),
            Self::Hip => {
                let clear = super::smooth((1. - down) * 2.);
                (V(-0.28 * down, 0.52 * down + 0.12 * arc, -0.78 * down + 0.10 * arc), 0.24 * down * clear, -0.42 * down + 0.10 * arc)
            }
            Self::Back => {
                let clear = super::smooth((1. - down) * 2.);
                (V(-0.46 * down, 0.54 * down + 0.30 * arc, 0.84 * down - 0.14 * arc), 0.38 * down + 0.29 * arc, 0.48 * down * clear)
            }
            Self::Shoulder => (V(-0.42 * down, 0.48 * down + 0.17 * arc, 0.80 * down + 0.12 * arc),
                0.32 * down + 0.23 * arc, 0.38 * down + 0.16 * arc),
            Self::Floor => (V(0.13 * down, 0.12 * arc, -0.92 * down), 0.04 * down, -0.30 * down),
            Self::Exchange => (V(0.10 * arc, -0.95 * down, -0.19 * arc), -0.40 * arc, -0.15 * arc),
        };
        (shift, turn, tilt)
    }

    fn in_hand(self, hand: Hand, down: f32) -> (V, f32, f32) {
        let (mut shift, turn, tilt) = self.pose(down);
        if hand == Hand::Left && matches!(self, Self::Shoulder) {
            // Either hand reaches for the grip above the right shoulder.
            shift.1 -= 1.24 * down;
        }
        (shift, if hand == Hand::Left { -turn } else { turn }, tilt)
    }
}

#[derive(Default)]
struct SpareDraw {
    route: Route,
    draw: Option<WeaponDraw>,
    age: f32,
}

/// The held weapon, or an empty hand reaching for the next grip.
#[derive(Clone, Copy)]
pub(super) enum DrawPhase {
    Stow(Weapon, DrawFrom, f32),
    Reach(f32),
    Raise(f32),
}

fn phase(draw: Option<WeaponDraw>, mut age: f32) -> DrawPhase {
    let Some(draw) = draw else { return DrawPhase::Raise((age / DrawFrom::Carried.travel_time()).min(1.)); };
    if let Some((old, to)) = draw.stowing() {
        let stow = to.travel_time();
        if age < stow { return DrawPhase::Stow(old, to, age / stow); }
        age -= stow;
    }
    let reach = draw.reach_time();
    if age < reach { return DrawPhase::Reach(age / reach); }
    DrawPhase::Raise(((age - reach) / draw.from.travel_time()).min(1.))
}

impl SpareDraw {
    fn pose(&self, weapon: Weapon) -> Option<(Weapon, Route, f32)> {
        match phase(self.draw, self.age) {
            DrawPhase::Stow(old, to, u) => Some((old, to.into(), super::smooth(u))),
            DrawPhase::Reach(_) => None,
            DrawPhase::Raise(u) => Some((weapon, self.route, 1. - super::smooth(u))),
        }
    }
}

#[derive(Default)]
pub(super) struct Motion {
    mounts: [Option<Weapon>; 3],
    shown: [Option<Weapon>; 2],
    chosen: Option<(Hand, Weapon)>,
    old_hand: Hand,
    draw: Route,
    leave: Route,
    other: SpareDraw,
    lead: Option<(WeaponDraw, f32)>,
    pass: Option<(WeaponDraw, f32)>,
    seat: Option<usize>,
    pending: [Option<WeaponDraw>; 2],
    floor: [Option<FloorPickup>; 2],
    pub(super) stows: crate::stow::Stows,
}

impl super::Hands {
    /// Remember draws that happen while the satchel covers the hands.
    pub(crate) fn note_weapon_draws(&mut self, world: Option<&gem_core::World>, events: &[Event]) {
        let seat = world.map(|w| w.seated());
        self.motion.note(seat, events);
        self.note_support_pass(seat, events);
    }
}

impl Motion {
    fn note(&mut self, seat: Option<usize>, events: &[Event]) {
        if self.seat != seat { self.pending = [None; 2]; self.forget_lead(); }
        self.seat = seat;
        if let Some(seat) = seat {
            self.stows.note(events, seat);
            for pickup in events.iter().filter_map(|e| e.floor_pickup()).filter(|p| p.seat == seat) {
                self.floor[pickup.hand.index()] = Some(pickup);
            }
        }
        for draw in events.iter().filter_map(|e| e.weapon_draw()).filter(|d| Some(d.seat) == seat) {
            self.pending[draw.hand.index()] = Some(draw);
            let leaving = Hand::ALL.map(|h| draw.passing(h, 0.).map(|(weapon, _)| weapon));
            let long = Hand::ALL.into_iter().find_map(|hand| {
                let weapon = self.shown[hand.index()]?;
                (weapon.needs_both_hands() && leaving[hand.index()] == Some(weapon)
                    && self.shown[hand.other().index()].is_none())
                    .then_some(WeaponDraw { hand: hand.other(), weapon, stowed: None, ..draw })
            });
            let short = (leaving == self.shown && leaving.into_iter().flatten().all(|w| !w.needs_both_hands())).then_some(draw);
            self.pass = long.or(short).filter(|draw| draw.from == DrawFrom::OtherHand).map(|draw| (draw, 0.));
            if let Some((weapon, DrawFrom::OtherHand)) = draw.stowed {
                let hand = draw.hand.other();
                self.pending[hand.index()] = Some(WeaponDraw { hand, weapon, from: DrawFrom::OtherHand, stowed: None, ..draw });
            }
        }
    }

    fn take(&mut self, hand: Hand, weapon: Weapon) -> Option<WeaponDraw> {
        self.pending[hand.index()].take().filter(|d| d.weapon == weapon)
    }


    pub(super) fn take_floor(&mut self, hand: Hand, weapon: Weapon) -> Option<FloorPickup> {
        self.floor[hand.index()].take().filter(|pickup| pickup.weapon == weapon)
    }

    /// Says whether this weapon was already visible in this hand on the last frame.
    pub(super) fn observe(&mut self, p: &Player, held: Option<Weapon>, from_floor: bool, off: Option<Weapon>, dt: f32) -> bool {
        let hand = p.weapon_hand();
        let wanted = p.weapon;
        let [hip, strap] = p.slung_arms();
        let mounts = [hip, strap, p.back_weapon()];
        let command = self.take(hand, wanted);
        let moving_off = self.lead.filter(|(draw, _)| draw.hand == hand.other() && off == Some(draw.weapon));
        if let Some(draw) = command { self.lead = (draw.from_mount() || draw.from == DrawFrom::Floor).then_some((draw, 0.)); }
        if let Some((draw, age)) = &mut self.lead {
            if (draw.hand, draw.weapon) != (hand, wanted) || p.visible_weapon_in(hand).is_none() || p.act == gem_core::Act::Dead
                || draw.from == DrawFrom::Floor && !matches!(p.act, gem_core::Act::Idle | gem_core::Act::Walk | gem_core::Act::Run)
            {
                self.lead = None;
            } else {
                *age += dt;
            }
        }
        let seen = self.shown[hand.index()] == Some(wanted) && command.is_none();
        let spare = hand.other().index();
        if let Some(w) = off {
            let command = self.take(hand.other(), w);
            if self.shown[spare] != off || command.is_some() {
                let route = command.map_or_else(|| Route::from_mounts(w, self.mounts), |d| d.from.into());
                self.other = SpareDraw { route, draw: command, age: 0. };
            } else if let Some((draw, age)) = moving_off {
                self.other = SpareDraw { route: draw.from.into(), draw: Some(draw), age };
            } else if self.chosen.is_some_and(|(h, _)| h.index() == spare) {
                self.other = SpareDraw { age: DrawFrom::Carried.travel_time(), ..SpareDraw::default() };
            }
            self.other.age += dt;
        }
        self.shown[spare] = off;
        self.shown[hand.index()] = p.visible_weapon_in(hand);
        if self.chosen != Some((hand, wanted)) || !seen && self.shown[hand.index()].is_some() {
            self.old_hand = if self.lead.is_some() { hand } else { self.chosen.map_or(hand, |(hand, _)| hand) };
            self.chosen = Some((hand, wanted));
            self.draw = command.map_or_else(|| if from_floor { Route::Floor } else { Route::from_mounts(wanted, self.mounts) }, |d| d.from.into());
            self.leave = if let Some((_, to)) = command.and_then(WeaponDraw::stowing).filter(|_| self.lead.is_some()) { to.into() }
                else { held.map_or(Route::Low, |w| {
                    if let Some((_, to)) = command.and_then(|d| d.stowed).filter(|(weapon, _)| *weapon == w) { return to.into(); }
                    if p.weapons.contains(&w) { Route::from_mounts(w, mounts) } else { Route::Floor }
                }) };
        }
        self.mounts = mounts;
        seen
    }

    pub(super) fn lead_phase(&mut self) -> Option<DrawPhase> {
        let (draw, age) = self.lead?;
        let frame = phase(Some(draw), age);
        if matches!(frame, DrawPhase::Raise(up) if up >= 1.) { self.lead = None; }
        Some(frame)
    }

    pub(super) fn forget_lead(&mut self) { self.lead = None; self.pass = None; self.floor = [None; 2]; self.stows = Default::default(); }

    pub(super) fn pass(&mut self, p: &Player, dt: f32, clear: bool) -> Option<(WeaponDraw, f32)> {
        let (draw, age) = self.pass.as_mut()?;
        let long = draw.weapon.needs_both_hands();
        let visible = Hand::ALL.map(|hand| p.visible_weapon_in(hand).filter(|_| !long || hand == p.weapon_hand()));
        let received = Hand::ALL.map(|hand| draw.passing(hand, 1.)
            .filter(|_| !long || hand == draw.hand).map(|(weapon, _)| weapon));
        if !clear || !matches!(p.act, gem_core::Act::Idle | gem_core::Act::Walk | gem_core::Act::Run)
            || visible != received || long && (p.rests_two_handed_weapon() || draw.weapon == Weapon::Bow && p.arms.draw > 0. || p.arms.load > 0.)
        {
            self.pass = None;
            return None;
        }
        let u = *age / draw.ready_time();
        if u >= 1. {
            self.pass = None;
            return None;
        }
        *age += dt;
        self.shown = visible;
        self.chosen = Some((p.weapon_hand(), p.weapon));
        self.pending = [None; 2];
        self.lead = None;
        self.other = SpareDraw { age: DrawFrom::Carried.travel_time(), ..SpareDraw::default() };
        Some((*draw, u))
    }

    pub(super) fn off_frame(&self, hand: Hand, weapon: Weapon) -> Option<(Weapon, V, f32, f32)> {
        let (weapon, route, down) = self.other.pose(weapon)?;
        let (shift, turn, tilt) = route.in_hand(hand, down);
        Some((weapon, shift, turn, tilt))
    }

    pub(super) fn stow_frame(&self, hand: Hand) -> Option<(Weapon, V, f32, f32)> {
        let (stow, u) = self.stows.frame(hand)?;
        let down = super::smooth(if stow.to == DrawFrom::Hip { u * u } else { u });
        let (mut shift, turn, tilt) = Route::from(stow.to).in_hand(hand, down);
        if stow.to == DrawFrom::Hip && hand == Hand::Left {
            // The hip loop is on the right, so the left hand crosses below the view.
            shift.1 -= 1.36 * down;
        }
        Some((stow.weapon, shift, turn, tilt))
    }

    pub(super) fn support_open(&self, away: bool, up: f32, rest: f32) -> f32 {
        let route = if away { self.leave } else { self.draw };
        let reach = match route { Route::Back | Route::Shoulder => 0.42, Route::Floor => 0.25, _ => 0.16 };
        let off = 1. - super::smooth((up - reach) / (0.90 - reach));
        off.max(rest)
    }

    pub(super) fn frame(&self, away: bool, hand: Hand, down: f32) -> (Hand, V, f32, f32) {
        let (route, hand) = if away { (self.leave, self.old_hand) } else { (self.draw, hand) };
        let (shift, turn, tilt) = route.in_hand(hand, down);
        (hand, shift, turn, tilt)
    }
}

/// The second hand leaves the handle toward its own side, free of whatever the lead hand raises.
pub(super) fn release_grip(f: gem_matter::Figure, parts: &mut [gem_matter::Part], open: f32, shift: V) {
    if open == 0. { return; }
    let Some((palm, _)) = gem_matter::hands::limb_anchors(f)[0] else { return; };
    let by = (V(-0.15, -0.57, -0.77) - shift * 0.8) * open;
    // The support arm is built after the weapon and lead arm.
    for p in &mut parts[palm..] { p.at = p.at + by; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_crossbow_keeps_its_pass_when_the_lead_hand_changes() {
        let mut w = gem_core::World::lab(7);
        w.player.weapon = Weapon::Crossbow;
        w.player.weapons = vec![Weapon::Crossbow];
        w.player.arms.arrows = 2;
        w.player.arms.draw = 1.;
        let mut motion = Motion::default();
        motion.observe(&w.player, Some(Weapon::Crossbow), false, None, 0.);
        assert!(w.equip_in(Hand::Left, Weapon::Crossbow).is_empty());
        let expected = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap();
        motion.note(Some(0), &w.events);
        let duration = expected.ready_time();
        assert_eq!(motion.pass(&w.player, duration * 0.5, true), Some((expected, 0.)));
        assert_eq!(motion.pass(&w.player, duration * 0.5, true), Some((expected, 0.5)));
        assert_eq!(motion.pass(&w.player, 0., true), None);
        assert!(w.player.crossbow_loaded());
    }

    #[test]
    fn a_lead_back_draw_stows_reaches_and_raises_on_the_shared_clock() {
        let mut w = gem_core::World::lab(7);
        w.player.weapon = Weapon::Sword;
        w.player.weapons = vec![Weapon::Sword, Weapon::Bow];
        assert!(w.player.strap(Weapon::Bow));
        assert!(w.equip(Weapon::Bow).is_empty());
        let draw = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap();
        assert_eq!(draw.from, DrawFrom::Back);
        let stow = DrawFrom::Hip.travel_time();
        let reach = draw.reach_time();
        assert!(reach > 0.);
        let mut motion = Motion::default();
        motion.note(Some(0), &w.events);
        motion.observe(&w.player, Some(Weapon::Sword), false, None, stow * 0.5);
        assert!(matches!(motion.lead_phase(), Some(DrawPhase::Stow(Weapon::Sword, DrawFrom::Hip, u)) if (u - 0.5).abs() < 0.001));
        motion.observe(&w.player, Some(Weapon::Sword), false, None, stow * 0.5 + reach * 0.5);
        assert!(matches!(motion.lead_phase(), Some(DrawPhase::Reach(u)) if (u - 0.5).abs() < 0.001));
        motion.observe(&w.player, Some(Weapon::Bow), false, None, reach * 0.5 + draw.from.travel_time() * 0.5);
        assert!(matches!(motion.lead_phase(), Some(DrawPhase::Raise(up)) if (up - 0.5).abs() < 0.001));
        motion.observe(&w.player, Some(Weapon::Bow), false, None, draw.from.travel_time() * 0.51);
        assert!(matches!(motion.lead_phase(), Some(DrawPhase::Raise(1.))));
        assert!(motion.lead_phase().is_none());
    }

    #[test]
    fn the_draw_remembers_its_mount_after_its_occupant_has_changed() {
        let mut w = gem_core::World::lab(7);
        w.player.weapon = Weapon::Sword;
        w.player.weapons = vec![Weapon::Sword, Weapon::Axe];
        assert!(w.player.strap(Weapon::Axe));
        assert!(w.equip(Weapon::Axe).is_empty());
        assert_eq!(w.player.slung_arms()[0], Some(Weapon::Sword));

        let mut motion = Motion::default();
        motion.note(Some(1), &w.events);
        assert!(motion.pending.iter().all(Option::is_none));
        motion.note(Some(0), &w.events);
        motion.note(Some(0), &[]);
        motion.observe(&w.player, Some(Weapon::Sword), false, None, 0.02);
        let expected = Route::Hip.pose(0.65);
        assert_eq!(motion.frame(false, Hand::Right, 0.65), (Hand::Right, expected.0, expected.1, expected.2));
        assert_eq!(motion.frame(true, Hand::Right, 0.65), (Hand::Right, expected.0, expected.1, expected.2));
    }

    #[test]
    fn the_support_hand_meets_the_grip_after_the_weapon_clears_the_back() {
        use gem_matter::{Act, Figure, Zone, plan, pose};
        let m = Motion { draw: Route::Back, leave: Route::Back, ..Motion::default() };
        assert_eq!(m.support_open(false, 0.38, 0.), 1.);
        assert!(m.support_open(false, 0.63, 0.) < 1.);
        assert_eq!(m.support_open(false, 0.90, 0.), 0.);
        assert_eq!(m.support_open(true, 0.90, 0.), 0.);
        assert_eq!(m.support_open(false, 1., 1.), 1.);

        for f in [Figure::ArmGreatsword, Figure::ArmMaul] {
            let mut closed = vec![];
            pose(f, Act::Idle, 0., &mut closed);
            let mut open = closed.clone();
            release_grip(f, &mut open, 1., Route::Back.pose(0.7).0);
            for s in &plan(f).slots {
                let k = s.part as usize;
                match s.zone {
                    Zone::ArmL => assert!((open[k].at - closed[k].at).len() > 0.4, "{f:?} support part {k}"),
                    Zone::Held | Zone::ArmR => assert_eq!(open[k], closed[k], "{f:?} {:?} part {k}", s.zone),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn the_back_and_the_hip_move_the_hand_in_opposite_directions() {
        let mounts = [Some(Weapon::Sword), Some(Weapon::Bow), Some(Weapon::Greatsword)];
        let hip = Route::from_mounts(Weapon::Sword, mounts);
        let back = Route::from_mounts(Weapon::Bow, mounts);
        let shoulder = Route::from_mounts(Weapon::Greatsword, mounts);
        assert!(hip.pose(0.65).0.2 < -0.4);
        assert!(back.pose(0.65).0.2 > 0.4);
        assert_eq!(hip.pose(0.).0, V::default());
        assert_eq!(back.pose(0.).0, V::default());
        assert!(shoulder.in_hand(Hand::Right, 1.).0.1 > 0.4);
        assert!(shoulder.in_hand(Hand::Left, 1.).0.1 < -0.5);
    }
}

#[cfg(test)]
mod spare_tests {
    use super::*;

    #[test]
    fn the_spare_grip_puts_away_the_old_weapon_before_the_new_one_clears_its_mount() {
        let draw = WeaponDraw { seat: 0, hand: Hand::Left, weapon: Weapon::Knife, from: DrawFrom::Hip,
            stowed: Some((Weapon::Axe, DrawFrom::Carried)) };
        let mut motion = SpareDraw { route: draw.from.into(), draw: Some(draw), age: 0. };
        assert_eq!(motion.pose(draw.weapon).unwrap().0, Weapon::Axe);
        motion.age = DrawFrom::Carried.travel_time() + draw.reach_time() * 0.5;
        assert!(motion.pose(draw.weapon).is_none());
        motion.age = draw.ready_time() - 0.08;
        let (weapon, _, down) = motion.pose(draw.weapon).unwrap();
        assert_eq!(weapon, Weapon::Knife);
        assert!(down > 0.);
        motion.age = draw.ready_time() + 0.0001;
        assert_eq!(motion.pose(draw.weapon).unwrap().2, 0.);
    }
}
