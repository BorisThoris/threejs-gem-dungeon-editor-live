//! Which hand holds each weapon. The active hand lends its weapon and recovery clock to the stroke rules.

use crate::{Act, Ev, Event, Input, Player, Weapon, World};
use gem_matter::{V, aim, moves::Grip, same::Alike};

mod loadout;
pub use loadout::LoadSlot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    #[default] Right,
    Left,
}
crate::pack::pack_enum!(Hand { Right, Left });

impl Hand {
    pub const ALL: [Self; 2] = [Self::Right, Self::Left];
    pub fn index(self) -> usize { self as usize }

    pub fn other(self) -> Self {
        match self { Self::Right => Self::Left, Self::Left => Self::Right }
    }
}

/// Where a weapon travels from when it comes to hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawFrom { Carried, Hip, Back, Floor, OtherHand, Shoulder }

impl DrawFrom {
    const ALL: [Self; 6] = [Self::Carried, Self::Hip, Self::Back, Self::Floor, Self::OtherHand, Self::Shoulder];

    /// Time to clear the carry point and raise the weapon.
    pub fn travel_time(self) -> f32 {
        use crate::tuning::arms::{DRAW_BACK, DRAW_FLOOR, DRAW_HAND, DRAW_PASS};
        match self {
            Self::Back | Self::Shoulder => DRAW_BACK,
            Self::Floor => DRAW_FLOOR,
            Self::OtherHand => DRAW_PASS,
            Self::Carried | Self::Hip => DRAW_HAND,
        }
    }
}

/// The weapon that came to hand and what it displaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponDraw {
    pub seat: usize,
    pub hand: Hand,
    pub weapon: Weapon,
    pub from: DrawFrom,
    pub stowed: Option<(Weapon, DrawFrom)>,
}

const _: () = assert!(Weapon::ALL.len() < 64);

impl WeaponDraw {
    /// The weapon comes from the rack, hip or back, without a floor pickup or a handoff.
    pub fn from_mount(self) -> bool {
        matches!(self.from, DrawFrom::Carried | DrawFrom::Hip | DrawFrom::Back | DrawFrom::Shoulder)
            && !self.stowed.is_some_and(|(_, to)| to == DrawFrom::Floor)
    }

    /// Handing an item off and letting it go to the floor have their own poses.
    pub fn stowing(self) -> Option<(Weapon, DrawFrom)> {
        self.stowed.filter(|(_, to)| !matches!(to, DrawFrom::Floor | DrawFrom::OtherHand))
    }

    pub fn reach_time(self) -> f32 {
        if self.from == DrawFrom::OtherHand || self.stowing().is_some_and(|(_, to)| to == self.from) { 0. }
        else { self.from.travel_time() * crate::tuning::arms::DRAW_REACH }
    }

    /// The weapon is clear of its mount and the hand is ready to act.
    pub fn ready_time(self) -> f32 {
        if self.from == DrawFrom::OtherHand && (self.weapon.needs_both_hands()
            || self.stowed.is_some_and(|(weapon, to)| to == DrawFrom::OtherHand && weapon.needs_both_hands()))
        {
            return crate::tuning::arms::DRAW_LONG_PASS;
        }
        self.from.travel_time() + self.reach_time() + self.stowing().map_or(0., |(_, to)| to.travel_time())
    }

    /// Where each weapon belongs at this point in a pass. At the meeting they change hands.
    pub fn passing(self, hand: Hand, u: f32) -> Option<(Weapon, Hand)> {
        let from = self.hand.other();
        let receiver = if u < 0.5 { from } else { self.hand };
        if hand == receiver { Some((self.weapon, from)) }
        else { self.stowed.filter(|(_, to)| *to == DrawFrom::OtherHand).map(|(weapon, _)| (weapon, self.hand)) }
    }

    fn cells(self) -> u64 {
        let stowed = self.stowed.map_or(0, |(w, to)| (w as u64 + 1) << 12 | (to as u64) << 18);
        1 | (self.hand as u64) << 1 | (self.from as u64) << 2 | (self.weapon as u64) << 6 | stowed | (self.seat as u64) << 21
    }
}

/// A held weapon is going onto its own mount without drawing a replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponStow {
    pub seat: usize,
    pub hand: Hand,
    pub weapon: Weapon,
    pub to: DrawFrom,
}

impl WeaponStow {
    fn cells(self) -> u64 {
        2 | (self.hand as u64) << 5 | (self.to as u64) << 2 | (self.weapon as u64) << 6 | (self.seat as u64) << 21
    }
}

impl Event {
    pub fn weapon_stow(self) -> Option<WeaponStow> {
        let cells = self.cells;
        if self.kind != Ev::Draw || cells & 3 != 2 { return None; }
        let to = *DrawFrom::ALL.get((cells >> 2 & 7) as usize)?;
        if !matches!(to, DrawFrom::Carried | DrawFrom::Hip | DrawFrom::Back | DrawFrom::Shoulder) { return None; }
        Some(WeaponStow {
            seat: (cells >> 21) as usize,
            hand: Hand::ALL[(cells >> 5 & 1) as usize],
            weapon: Weapon::from_index((cells >> 6 & 63) as usize)?,
            to,
        })
    }

    /// Where this draw started, even after the weapon has left its old place.
    pub fn weapon_draw(self) -> Option<WeaponDraw> {
        let cells = self.cells;
        if self.kind != Ev::Draw || cells & 1 == 0 { return None; }
        let weapon_at = |shift: u32| Weapon::from_index((cells >> shift & 63) as usize);
        let place_at = |shift: u32| DrawFrom::ALL.get((cells >> shift & 7) as usize).copied();
        let stowed = ((cells >> 12 & 63) as usize).checked_sub(1).and_then(Weapon::from_index);
        Some(WeaponDraw {
            seat: (cells >> 21) as usize,
            hand: Hand::ALL[(cells >> 1 & 1) as usize],
            weapon: weapon_at(6)?,
            from: place_at(2)?,
            stowed: stowed.zip(place_at(18)),
        })
    }
}

/// A named weapon's grip just before it left the floor, in world coordinates.
#[derive(Clone, Copy, Debug)]
pub struct FloorPickup {
    pub seat: usize,
    pub hand: Hand,
    pub weapon: Weapon,
    pub grip: Grip,
}

const PICKUP_AXES: u32 = 10;
const _: () = assert!(crate::party::PARTY_MAX <= 256);

impl FloorPickup {
    pub(crate) fn event(self) -> Event {
        let turn = self.grip.turn;
        let axes = [turn.0.0, turn.0.1, turn.0.2, turn.2.0, turn.2.1, turn.2.2];
        let cells = axes.into_iter().enumerate().fold(
            1 | (self.hand as u64) << 1 | (self.seat as u64) << 2,
            |cells, (i, v)| cells | (u64::from((v.clamp(-1., 1.) * 127.).round() as i8 as u8) << (PICKUP_AXES + i as u32 * 8)),
        );
        let V(x, y, h) = self.grip.at;
        Event { kind: Ev::WeaponGet, x, y, h, n: self.weapon as usize as f32, cells, ..Default::default() }
    }
}

impl Event {
    /// Pickups that draw a physical weapon carry the last floor pose with the usual collection cue.
    pub fn floor_pickup(self) -> Option<FloorPickup> {
        if self.kind != Ev::WeaponGet || self.cells & 1 == 0 { return None; }
        let axis = |shift| (self.cells >> shift) as u8 as i8 as f32 / 127.;
        let vector = |shift| V(axis(shift), axis(shift + 8), axis(shift + 16));
        Some(FloorPickup {
            seat: (self.cells >> 2 & 255) as usize,
            hand: Hand::ALL[(self.cells >> 1 & 1) as usize],
            weapon: Weapon::from_index(self.n as usize)?,
            grip: Grip { at: V(self.x, self.y, self.h), turn: aim(vector(PICKUP_AXES + 24), vector(PICKUP_AXES)) },
        })
    }
}

/// The loose body created when a named weapon leaves its hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponLay {
    pub seat: usize,
    pub hand: Hand,
    pub weapon: Weapon,
    pub loose: u32,
}

const THROWN_WEAPON: u64 = 1 << 63;

impl WeaponLay {
    pub(crate) fn thrown(self, (x, y): (f32, f32)) -> Event {
        let cells = THROWN_WEAPON | u64::from(self.loose) | (self.hand as u64) << 32
            | (self.seat as u64) << 33 | (self.weapon as u64) << 41;
        Event { kind: Ev::Thrown, x, y, cells, ..Default::default() }
    }

    pub(crate) fn event(self, (x, y): (f32, f32)) -> Event {
        let cells = u64::from(self.loose) | (self.hand as u64) << 32 | (self.seat as u64) << 33;
        Event { kind: Ev::WeaponLay, x, y, cells, n: self.weapon as usize as f32, ..Default::default() }
    }
}

impl Event {
    /// The weapon and its live loose body, with the flag set for a throw.
    pub fn weapon_release(self) -> Option<(WeaponLay, bool)> {
        if self.kind == Ev::Thrown && self.cells & THROWN_WEAPON != 0 {
            return Some((WeaponLay {
                seat: (self.cells >> 33 & 255) as usize,
                hand: Hand::ALL[(self.cells >> 32 & 1) as usize],
                weapon: Weapon::from_index((self.cells >> 41 & 63) as usize)?,
                loose: self.cells as u32,
            }, true));
        }
        self.weapon_lay().map(|laid| (laid, false))
    }

    pub fn weapon_lay(self) -> Option<WeaponLay> {
        (self.kind == Ev::WeaponLay).then_some(WeaponLay {
            seat: (self.cells >> 33) as usize,
            hand: Hand::ALL[(self.cells >> 32 & 1) as usize],
            weapon: Weapon::from_index(self.n as usize)?,
            loose: self.cells as u32,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Support {
    #[default] Weapon,
    Shield,
    Torch,
    Lantern,
}
crate::pack::pack_enum!(Support { Weapon, Shield, Torch, Lantern });

/// The same support item has gone from the opposite hand to this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportPass {
    pub seat: usize,
    pub hand: Hand,
    pub of: Support,
}

impl SupportPass {
    pub fn duration(self) -> f32 {
        if self.of == Support::Shield { crate::tuning::shields::RAISES }
        else { DrawFrom::OtherHand.travel_time() }
    }
}

impl Event {
    pub fn support_pass(self) -> Option<SupportPass> {
        if self.kind != Ev::SupportPass { return None; }
        let of = if self.cells & 2 == 0 { Support::Shield } else { Support::Torch };
        Some(SupportPass { seat: (self.cells >> 2) as usize, hand: Hand::ALL[(self.cells & 1) as usize], of })
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lift {
    pub place: crate::places::PlaceId,
    pub id: u32,
    pub drops: [Option<Weapon>; 2],
    pub steps: u8,
}
crate::pack::pack!(Lift { place, id, drops, steps });

// Bit 1 records an empty active hand. Bit 2 introduces a lift in progress. Bit 3 introduces the quick slots.
// Older saves leave those bits clear.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Active {
    hand: Hand,
    empty: bool,
    lift: Option<Lift>,
    quick: [Option<Weapon>; 3],
}
impl crate::pack::Pack for Active {
    fn put(&self, out: &mut crate::pack::Out) {
        let quick = self.quick.iter().any(Option::is_some);
        out.byte(self.hand as u8 | (self.empty as u8) << 1 | (self.lift.is_some() as u8) << 2 | (quick as u8) << 3);
        if let Some(lift) = self.lift { lift.put(out); }
        if quick { self.quick.put(out); }
    }
    fn get(input: &mut crate::pack::In) -> Option<Self> {
        let n = input.byte()?;
        if n >= 16 { return None; }
        let lift = if n & 4 == 0 { None } else {
            let lift = Lift::get(input)?;
            if !(1..crate::tuning::takes::LIFT_STEPS).contains(&lift.steps) { return None; }
            Some(lift)
        };
        let quick = if n & 8 == 0 { [None; 3] } else { <[Option<Weapon>; 3]>::get(input)? };
        Some(Self { hand: Hand::ALL[(n & 1) as usize], empty: n & 2 != 0, lift, quick })
    }
    fn shape(s: &mut crate::pack::Shape) { Hand::shape(s); }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Wield {
    /// The weapon in the hand that is not running the current stroke.
    spare: Option<Weapon>,
    active: Active,
    spare_ready: f32,
    spare_loads_until: f32,
    support: [Support; 2],
    pressed: [bool; 2],
    lowered: [bool; 2],
    /// The hand whose blow comes next, and until when it may. While a blow is held back it is the hand that is drawn beside it, and since when.
    /// Below zero that hand is drawn back the whole way.
    waiting: Option<(Hand, f32)>,
}
crate::pack::pack!(Wield { spare, active, spare_ready, spare_loads_until, support, pressed, lowered, waiting });

impl Weapon {
    /// Arms whose draw, swing or firing mechanism needs both hands.
    pub fn needs_both_hands(self) -> bool {
        gem_matter::hands::two_handed(self.arm())
    }
}

impl Wield {
    /// An attack still waiting for its hand can be put away before the hand takes something else.
    pub(crate) fn clear_attack(&mut self) { self.waiting = None; }
    /// Whether another hand is still to strike after this one.
    pub(crate) fn owes_blow(&self) -> bool { self.waiting.is_some() }
    pub(crate) fn fist_pressed(&mut self, hand: Hand, down: bool) -> bool {
        let was = std::mem::replace(&mut self.pressed[hand.index()], down);
        down && !was
    }
    pub(crate) fn lift(&self) -> Option<Lift> { self.active.lift }
    pub(crate) fn set_lift(&mut self, lift: Option<Lift>) { self.active.lift = lift; }
}

impl Player {
    pub fn weapon_in(&self, hand: Hand) -> Option<Weapon> {
        if self.weapon_hand() == hand { (!self.wield.active.empty && !self.weapons.is_empty()).then_some(self.weapon) } else { self.wield.spare }
    }

    /// The weapon is still assigned while a shield is in front of it.
    pub fn visible_weapon_in(&self, hand: Hand) -> Option<Weapon> {
        if self.wield.support[hand.index()] == Support::Weapon { self.weapon_in(hand) } else { None }
    }

    pub fn shield_selected(&self, hand: Hand) -> bool {
        self.wield.support[hand.index()] == Support::Shield && self.gear.shield_in(hand).is_some()
    }

    pub(crate) fn held_clear(&self, hand: Hand) -> bool { self.wield.support[hand.index()] == Support::Weapon && self.weapon_in(hand).is_none() }

    pub fn shield_lowered(&self, hand: Hand) -> bool { self.wield.lowered[hand.index()] }

    fn can_raise_shield(&self, hand: Hand) -> bool {
        (!self.has_two_handed_weapon() || self.rests_two_handed_weapon())
            && (self.shield_selected(hand) || hand == Hand::Left && self.shield_free(hand) && self.gear.shield_in(hand).is_some())
    }

    pub fn can_guard_with_shield(&self) -> bool {
        Hand::ALL.into_iter().any(|hand| self.can_raise_shield(hand))
    }
    pub fn torch_selected(&self, hand: Hand) -> bool { self.wield.support[hand.index()] == Support::Torch && self.gear.torch_in(hand).is_some() }

    pub fn lamp_hand(&self) -> Hand {
        if self.wield.support[Hand::Right.index()] == Support::Lantern { Hand::Right } else { Hand::Left }
    }
    pub fn lamp_hand_free(&self) -> bool {
        let h = self.lamp_hand();
        match self.wield.support[h.index()] {
            Support::Lantern => true,
            Support::Weapon => self.weapon_in(h).is_none(),
            _ => false,
        }
    }

    pub(crate) fn hold_kit_extra(&mut self, weapon: Weapon) { self.wield.spare = Some(weapon); }

    pub fn weapon_hand(&self) -> Hand { self.wield.active.hand }

    /// Whether each hand has a weapon of its own to strike with. A shield, a light, a staff or a gun is none.
    pub(crate) fn pair_of_blades(&self) -> bool {
        Hand::ALL.into_iter().all(|hand| self.visible_weapon_in(hand).is_some_and(|w| w.supports_parry() && !w.needs_both_hands()
            && crate::tuning::arms::follow(w, 2).is_some()))
    }

    /// Draws the other hand back beside the one that leads. Let go early, it stays as far as it came and strikes when its turn comes.
    pub(crate) fn draws_beside(&mut self, held: bool, time: f32) {
        let Some(next) = self.wield.spare else { return };
        let hand = self.weapon_hand().other();
        let begins = time.larger(self.wield.spare_ready);
        let since = self.wield.waiting.filter(|(h, _)| *h == hand).map_or(begins, |(_, since)| since);
        let lead = std::mem::replace(&mut self.weapon, next);
        let full = self.charge_time();
        self.weapon = lead;
        let since = if since < 0. { since } else if !held { begins } else if time - since >= full { -since } else { since };
        self.wield.waiting = Some((hand, since));
    }

    /// The hand that leads lets go. The other one waits until that blow is over, however long its weapon takes.
    pub(crate) fn follows_lead(&mut self, time: f32) {
        use crate::tuning::arms::{BUFFER, CHARGE_RETURN, CHARGE_SET, CHARGE_WIND};
        let w = self.working_arm();
        let lasts = w.windup * CHARGE_WIND + CHARGE_SET + w.recovery * CHARGE_RETURN * self.gear.recovery(self.weapon);
        let until = time + lasts + BUFFER;
        self.wield.waiting = self.wield.waiting.map(|(hand, since)| (hand, if since < 0. { -until } else { until }));
    }

    fn change_weapon_hand(&mut self, hand: Hand, weapon: Weapon) {
        self.wield.spare = self.weapon_in(self.weapon_hand());
        self.weapon = weapon;
        self.wield.active = Active { hand, empty: false, lift: None, ..self.wield.active };
        std::mem::swap(&mut self.ready_at, &mut self.wield.spare_ready);
        std::mem::swap(&mut self.gear.loads_until, &mut self.wield.spare_loads_until);
    }

    /// If the last striking hand is holding a light, guard with the blade already in the other hand.
    pub(crate) fn use_exposed_guard(&mut self, time: f32) {
        if self.visible_weapon_in(self.weapon_hand()).is_some() || self.wield.spare_ready > time
            || self.using.is_some() || self.arms.wedged { return; }
        let hand = self.weapon_hand().other();
        let Some(weapon) = self.visible_weapon_in(hand).filter(|w| w.supports_parry() && !w.needs_both_hands()) else { return; };
        self.change_weapon_hand(hand, weapon);
        let counter = self.arms.counter;
        self.arms.clear_grip();
        (self.arms.counter, self.arms.held, self.arms.pressed) = (counter, false, false);
        self.wield.clear_attack();
    }

    pub(crate) fn draw_mount(&self, weapon: Weapon) -> DrawFrom {
        let [hip, back] = self.slung_arms();
        if self.back_weapon() == Some(weapon) { DrawFrom::Shoulder }
        else if hip == Some(weapon) { DrawFrom::Hip }
        else if back == Some(weapon) { DrawFrom::Back }
        else { DrawFrom::Carried }
    }


    pub(crate) fn draw_weapon(&mut self, weapon: Weapon) {
        self.weapon = weapon;
        self.wield.active.empty = false;
        if weapon.needs_both_hands() { (self.lamp_up, self.raise) = (false, 0.); }
    }

    pub fn has_two_handed_weapon(&self) -> bool {
        self.visible_weapon_in(self.weapon_hand()).is_some_and(Weapon::needs_both_hands)
    }

    /// Whether the other hand is empty, and can go to what is heavy for one.
    pub(crate) fn helping_hand(&self) -> bool {
        let off = self.weapon_hand().other();
        self.held_clear(off) && self.gear.shield_in(off).is_none() && !(self.lamp_up && off == self.lamp_hand())
    }

    /// The weapon is lowered to let its support hand carry a light or raise the shield.
    pub fn rests_two_handed_weapon(&self) -> bool {
        if !self.has_two_handed_weapon() || self.arms.draw > 0. || self.arms.load > 0.
            || matches!(self.act, Act::Attack | Act::Charge | Act::Parry | Act::Kick | Act::Hurt | Act::Dead)
        { return false; }
        let support = self.weapon_hand().other();
        self.torch_selected(support) || (support == self.lamp_hand() && self.lamp_up && self.lamp_hand_free())
            || (self.gear.shield_in(support).is_some() && (self.shield_selected(support) && !self.shield_lowered(support) || support == Hand::Left && self.held_clear(support)))
    }

    pub(crate) fn weapon_selection_sane(&self) -> bool {
        if self.weapons.is_empty() || self.wield.active.empty { self.weapon == Weapon::default() }
        else { self.weapons.contains(&self.weapon) }
    }

    /// Whatever is not theirs any more goes out of their hands and off their back. What they still have comes to hand instead of it.
    pub(crate) fn holds_only_own(&mut self) {
        let own = |w: &Weapon| self.weapons.contains(w);
        let hands = &mut self.wield;
        for w in &mut hands.active.quick { *w = w.filter(own); }
        if !self.weapons.contains(&self.weapon) && !hands.active.empty && let Some(w) = self.weapons.first() { self.weapon = *w; }
        if self.weapons.is_empty() || hands.active.empty { self.weapon = Weapon::default(); }
        hands.spare = hands.spare.filter(|w| own(w) && (hands.active.empty || *w != self.weapon));
    }

    pub(crate) fn wield_sane(&self) -> bool {
        self.wield.spare.is_none_or(|w| (self.wield.active.empty || w != self.weapon) && self.weapons.contains(&w))
            && [self.wield.spare_ready, self.wield.spare_loads_until].iter().all(|v| v.is_finite() && *v >= 0.)
            && self.wield.waiting.is_none_or(|(_, t)| t.is_finite())
            && self.wield.active.quick.iter().enumerate().all(|(k, w)| w.is_none_or(|w| self.weapons.contains(&w) && !self.wield.active.quick[..k].contains(&Some(w))))
    }

    pub(crate) fn wield_checkpoint(&self) -> Option<String> {
        let w = &self.wield;
        let bits = |side: Hand| w.support[side.index()] as u8 | (w.lowered[side.index()] as u8) << 2;
        let support = bits(Hand::Right) | bits(Hand::Left) << 3 | (w.active.empty as u8) << 6;
        let quick = w.active.quick.iter().any(Option::is_some);
        if w.active.hand == Hand::Right && w.spare.is_none() && support == 0 && !quick { return None; }
        let name = |w: Option<Weapon>| w.map_or(String::new(), |w| (w as usize).to_string());
        let text = format!("{},{},{}", (w.active.hand == Hand::Left) as u8, name(w.spare), support);
        Some(if quick { format!("{text},{},{},{}", name(w.active.quick[0]), name(w.active.quick[1]), name(w.active.quick[2])) } else { text })
    }

    pub(crate) fn read_wield_checkpoint(&mut self, text: &str) -> Option<()> {
        let (hand, rest) = text.split_once(',')?;
        let mut fields = rest.split(',');
        let spare = fields.next()?;
        let data = fields.next().unwrap_or("0").parse::<u8>().ok().filter(|n| *n < 128)?;
        let read = |s: &str| if s.is_empty() { Some(None) } else { Some(Some(Weapon::from_index(s.parse().ok()?)?)) };
        let quick = if let Some(left) = fields.next() {
            [read(left)?, read(fields.next()?)?, read(fields.next()?)?]
        } else { [None; 3] };
        if fields.next().is_some() { return None; }
        for side in Hand::ALL {
            let at = data >> (side.index() * 3);
            self.wield.support[side.index()] = match at & 3 { 0 => Support::Weapon, 1 => Support::Shield, 2 => Support::Torch, _ => Support::Lantern };
            self.wield.lowered[side.index()] = at & 4 != 0;
        }
        self.wield.active = Active { hand: match hand { "0" => Hand::Right, "1" => Hand::Left, _ => return None }, empty: data & 64 != 0, lift: None, quick };
        self.wield.spare = read(spare)?;
        self.wield_sane().then_some(())
    }
}

impl World {
    pub(crate) fn empty_weapon_hand(&mut self) {
        let p = &mut self.player;
        p.weapon = Weapon::default();
        p.wield.active.empty = true;
        p.wield.clear_attack();
        p.arms.clear_grip();
        p.gear.loads_until = 0.;
        if matches!(p.act, Act::Parry | Act::Charge | Act::Attack) { p.act = Act::Idle; }
    }

    pub(crate) fn restore_weapon_in(&mut self, hand: Hand, weapon: Weapon) {
        if self.player.weapon_hand() == hand { self.player.draw_weapon(weapon); }
        else { self.player.wield.spare = Some(weapon); }
    }

    pub(crate) fn clear_other_weapon(&mut self, w: Weapon) {
        if self.player.wield.spare == Some(w) { self.player.wield.spare = None; }
    }

    pub(crate) fn show_draw(&mut self, hand: Hand, weapon: Weapon, from: DrawFrom, was: Option<Weapon>) -> WeaponDraw {
        let p = &self.player;
        let stowed = was.filter(|&w| w != weapon).map(|w| {
            let to = if p.weapon_in(hand.other()) == Some(w) { DrawFrom::OtherHand }
                else if p.weapons.contains(&w) { p.draw_mount(w) }
                else { DrawFrom::Floor };
            (w, to)
        });
        self.show_draw_stowing(hand, weapon, from, stowed)
    }

    fn show_draw_stowing(&mut self, hand: Hand, weapon: Weapon, from: DrawFrom, stowed: Option<(Weapon, DrawFrom)>) -> WeaponDraw {
        let p = &self.player;
        let draw = WeaponDraw { seat: self.seated(), hand, weapon, from, stowed };
        self.events.push(Event { kind: Ev::Draw, x: p.x, y: p.y, n: p.gear.like(weapon) as usize as f32, cells: draw.cells(), ..Event::default() });
        if from == DrawFrom::OtherHand {
            let ready = self.time + draw.ready_time();
            self.player.ready_at = self.player.ready_at.larger(ready);
            if self.player.wield.spare.is_some() {
                self.player.wield.spare_ready = self.player.wield.spare_ready.larger(ready);
            }
            if matches!(self.player.act, Act::Parry | Act::Charge) {
                (self.player.act, self.player.arms.held) = (Act::Idle, false);
            }
        } else if from == DrawFrom::Floor {
            let ready = self.time + draw.ready_time();
            let p = &mut self.player;
            if p.weapon_hand() == hand { p.ready_at = p.ready_at.larger(ready); }
            else { p.wield.spare_ready = p.wield.spare_ready.larger(ready); }
        } else if draw.from_mount() && self.player.weapon_hand() == hand {
            self.player.ready_at = self.player.ready_at.larger(self.time + draw.ready_time());
        }
        draw
    }

    /// Assign a weapon already carried or draw it from the satchel within reach.
    pub fn equip_in(&mut self, hand: Hand, weapon: Weapon) -> String {
        if self.arm_on_floor() == Some(weapon) { self.draw_satchel_arm(hand, weapon) }
        else { self.equip_from(hand, weapon, None) }
    }

    fn draw_satchel_arm(&mut self, hand: Hand, weapon: Weapon) -> String {
        let Some(id) = self.open_pack().filter(|&id| self.satchel_arm(id) == Some(weapon)) else {
            return "Get closer to your satchel first.".into();
        };
        if !matches!(self.player.act, Act::Idle | Act::Walk | Act::Run) || self.player.using.is_some() {
            return "Finish what your hands are doing first.".into();
        }
        let Some((_, mid, turn)) = self.goods_lie(id) else { return "The satchel is moving.".into() };
        let grip = crate::bags::satchel_arm_grip(mid + V(0., 0., self.floor.ground_at(mid.0, mid.1)), turn);
        let strapped = std::mem::take(&mut self.floor.things[id].v);
        let said = self.equip_from(hand, weapon, Some(DrawFrom::Floor));
        if !said.is_empty() {
            self.floor.things[id].v = strapped;
            return said;
        }
        // This hand carries the lift, even when the other hand struck last.
        if self.player.weapon_hand() != hand {
            self.player.change_weapon_hand(hand, weapon);
            self.draw_ready(weapon);
        }
        self.events.push(FloorPickup { seat: self.seated(), hand, weapon, grip }.event());
        String::new()
    }

    pub(crate) fn strap_room(&self, weapon: Weapon, frees: Option<Weapon>) -> bool {
        weapon.sling().is_some_and(|k| {
            (k == 0 || self.player.wears_satchel())
                && self.player.slung_arms()[k].is_none_or(|on| on == weapon || Some(on) == frees)
        })
    }

    fn hand_can_take(&self, hand: Hand, weapon: Weapon) -> bool {
        let p = &self.player;
        p.weapon_in(hand).is_none_or(|was| was == weapon || p.weapon_in(hand.other()) == Some(weapon)
            || self.strap_room(was, Some(weapon)))
    }

    pub(crate) fn pickup_hand(&self, weapon: Weapon) -> Result<Hand, String> {
        if !self.can_move_weapon() { return Err("Finish what your hands are doing first.".into()); }
        let p = &self.player;
        if weapon == Weapon::Found && p.gear.piece.is_some() && !p.arm_assigned(weapon) {
            return Err("Draw or set down your stowed find first.".into());
        }
        if weapon != Weapon::Found && p.weapons.contains(&weapon) {
            return Err(format!("You already carry a {}.", weapon.info().name));
        }
        if !self.sim.lab && weapon.sling().is_none() && let Some(&held) = p.weapons.iter().find(|&&w| w != weapon && w.sling().is_none() && p.back_weapon() != Some(w)) {
            return Err(format!("Set down {} first. This weapon needs a hand.", p.gear.info(held).name));
        }
        let first = p.weapon_hand();
        let other = first.other();
        if self.sim.lab || self.hand_can_take(first, weapon) || p.held_clear(other) { return Ok(first); }
        if self.hand_can_take(other, weapon) { return Ok(other); }
        Err("Both hands are full. Make room on a strap or set down a weapon.".into())
    }

    pub(crate) fn make_weapon_room(&mut self, hand: Hand, weapon: Weapon) {
        if !self.sim.lab && self.can_move_weapon() && !self.hand_can_take(hand, weapon)
            && self.player.held_clear(hand.other()) && let Some(old) = self.player.weapon_in(hand)
            && (weapon.sling().is_some() || old.sling().is_some())
        {
            self.equip_from(hand.other(), old, Some(DrawFrom::OtherHand));
        }
    }

    pub(crate) fn select_weapon_hand(&mut self, hand: Hand) {
        if self.player.weapon_hand() != hand && let Some(weapon) = self.player.visible_weapon_in(hand) {
            self.player.change_weapon_hand(hand, weapon);
            self.draw_ready(weapon);
        }
    }

    pub fn equip_refusal(&self, hand: Hand, weapon: Weapon) -> Option<&'static str> {
        if self.player.using.is_some() || self.player.arms.wedged || self.player.arms.load > 0.
            || matches!(self.player.act, Act::Kick | Act::Hurt | Act::Dead)
            || self.player.act == Act::Attack && !self.sim.struck {
            return (self.player.visible_weapon_in(hand) != Some(weapon)).then_some("Finish what your hands are doing first.");
        }
        if !self.sim.lab && weapon.sling().is_none()
            && self.player.weapon_in(hand.other()).is_some_and(|other| other != weapon && other.sling().is_none())
        {
            return Some("Set down the other oversized weapon first.");
        }
        if !self.sim.lab && !self.hand_can_take(hand, weapon) {
            return Some("Set down the weapon in that hand or free its strap first.");
        }
        None
    }

    pub fn can_stow_arm(&self, weapon: Weapon) -> bool {
        self.can_move_weapon() && self.player.arm_assigned(weapon) && self.strap_room(weapon, None)
    }

    pub fn stow_arm(&mut self, weapon: Weapon) -> bool {
        if !self.can_stow_arm(weapon) { return false; }
        let p = &self.player;
        let hand = if p.weapon_in(p.weapon_hand()) == Some(weapon) { p.weapon_hand() } else { p.weapon_hand().other() };
        self.stow_in(hand, weapon, None);
        true
    }

    fn stow_in(&mut self, hand: Hand, weapon: Weapon, to: Option<DrawFrom>) -> f32 {
        let p = &self.player;
        let shown = p.visible_weapon_in(hand) == Some(weapon);
        self.clear_weapon_in(hand, weapon);
        if shown {
            let to = to.unwrap_or_else(|| self.player.draw_mount(weapon));
            self.show_stow(hand, weapon, to)
        } else {
            0.
        }
    }

    fn clear_weapon_in(&mut self, hand: Hand, weapon: Weapon) {
        if hand == self.player.weapon_hand() { self.empty_weapon_hand(); }
        else { self.clear_other_weapon(weapon); }
    }

    fn show_stow(&mut self, hand: Hand, weapon: Weapon, to: DrawFrom) -> f32 {
        let p = &self.player;
        let stow = WeaponStow { seat: self.seated(), hand, weapon, to };
        self.events.push(Event { kind: Ev::Draw, x: p.x, y: p.y, n: p.gear.like(weapon) as usize as f32, cells: stow.cells(), ..Event::default() });
        to.travel_time()
    }

    pub(crate) fn equip_from(&mut self, hand: Hand, weapon: Weapon, source: Option<DrawFrom>) -> String {
        if !self.player.weapons.contains(&weapon) { return "You do not have that.".into(); }
        if self.arm_on_floor() == Some(weapon) { return "That weapon is strapped to your satchel on the floor.".into(); }
        if let Some(why) = self.equip_refusal(hand, weapon) { return why.into(); }
        self.equip_ready(hand, weapon, source, None);
        String::new()
    }

    fn equip_ready(&mut self, hand: Hand, weapon: Weapon, source: Option<DrawFrom>, stowed: Option<(Weapon, DrawFrom)>) -> Option<WeaponDraw> {
        let was = self.player.visible_weapon_in(hand);
        let other = self.player.weapon_in(hand.other()) == Some(weapon);
        let from = source.unwrap_or_else(|| if other { DrawFrom::OtherHand } else { self.player.draw_mount(weapon) });
        if self.player.lamp_hand() == hand && self.player.wield.support[hand.index()] == Support::Lantern { (self.player.lamp_up, self.player.raise) = (false, 0.); }
        self.clear_support(hand);
        let p = &mut self.player;
        if p.weapon_in(hand) != Some(weapon) {
            if other {
                // Moving one of the held weapons trades the hands, including an empty one.
                p.wield.active.hand = p.weapon_hand().other();
            } else if p.weapon_hand() == hand {
                self.draw_ready(weapon);
            } else {
                p.wield.spare = Some(weapon);
                p.wield.spare_ready = self.time;
                p.wield.spare_loads_until = 0.;
            }
        }
        let p = &mut self.player;
        if !p.lamp_hand_free() && p.lamp_up { (p.lamp_up, p.raise) = (false, 0.); }
        if was != Some(weapon) {
            let draw = if stowed.is_some() { self.show_draw_stowing(hand, weapon, from, stowed) }
                else { self.show_draw(hand, weapon, from, was) };
            let p = &mut self.player;
            if p.weapon_hand() != hand && !other && from != DrawFrom::Floor
                && !weapon.needs_both_hands() && !p.weapon.needs_both_hands()
            {
                p.wield.spare_ready = p.wield.spare_ready.larger(self.time + draw.ready_time());
            }
            return Some(draw);
        }
        None
    }

    pub fn ready_support(&mut self, hand: Hand, of: Support) -> String {
        match of {
            Support::Shield => self.ready_shield_in(hand),
            Support::Torch => self.ready_torch_in(hand),
            Support::Lantern => self.ready_lantern_in(hand),
            Support::Weapon => self.player.weapon_in(hand).map_or_else(String::new, |w| self.equip_in(hand, w)),
        }
    }

    fn make_support_room(&mut self, hand: Hand) -> bool {
        if self.sim.lab { return true; }
        self.player.weapon_in(hand).is_none_or(|weapon| self.stow_arm(weapon))
    }

    /// The same lantern may be carried in either hand.
    fn ready_lantern_in(&mut self, hand: Hand) -> String {
        if matches!(self.player.act, Act::Attack | Act::Kick | Act::Hurt) { return "Finish what your hands are doing first.".into(); }
        if !self.make_support_room(hand) { return "Free this hand before raising the lantern.".into(); }
        let other = hand.other();
        if self.player.wield.support[other.index()] == Support::Lantern { self.clear_support(other); }
        self.clear_support(hand);
        self.player.wield.support[hand.index()] = Support::Lantern;
        String::new()
    }

    /// Bring a shield to a hand, moving it if the only shield is in the other one.
    pub fn ready_shield_in(&mut self, hand: Hand) -> String {
        if matches!(self.player.act, Act::Attack | Act::Kick | Act::Hurt) { return "Finish what your hands are doing first.".into(); }
        let from = hand.other();
        let passes = self.player.gear.shield_in(hand).is_none();
        let shown = passes && self.player.gear.shield_in(from).is_some()
            && (self.player.shield_selected(from) || self.player.shield_free(from));
        if passes && self.player.gear.shield_in(from).is_none() { return "You do not have a shield.".into(); }
        if !self.make_support_room(hand) { return "Free this hand before raising the shield.".into(); }
        if passes {
            if self.player.shield_selected(from) { self.clear_support(from); }
            let gear = &mut self.player.gear;
            std::mem::swap(&mut gear.shield, &mut gear.shield_right);
            for h in Hand::ALL { *gear.shield_raise_mut(h) = 0.; }
        }
        let p = &mut self.player;
        if hand == p.lamp_hand() { (p.lamp_up, p.raise) = (false, 0.); }
        if passes || !p.shield_selected(hand) { p.wield.pressed[hand.index()] = false; }
        p.wield.waiting = None;
        p.wield.support[hand.index()] = Support::Shield;
        p.wield.lowered[hand.index()] = false;
        if shown { self.show_support_pass(hand, Support::Shield); }
        String::new()
    }

    /// Bring one carried torch out, or pass it over if there is only one.
    pub fn ready_torch_in(&mut self, hand: Hand) -> String {
        if matches!(self.player.act, Act::Attack | Act::Kick | Act::Hurt) { return "Finish what your hands are doing first.".into(); }
        let from = hand.other();
        let passes = self.player.gear.torch_in(hand).is_none();
        let shown = passes && self.player.torch_held(from).is_some();
        if passes && self.player.gear.torch_in(from).is_none() { return "You do not have a torch.".into(); }
        if !self.make_support_room(hand) { return "Free this hand before raising the torch.".into(); }
        if passes {
            if self.player.torch_selected(from) { self.clear_support(from); }
            self.player.gear.torches.swap(hand.index(), from.index());
        }
        let p = &mut self.player;
        if hand == p.lamp_hand() { (p.lamp_up, p.raise) = (false, 0.); }
        if passes || !p.torch_selected(hand) { p.wield.pressed[hand.index()] = false; }
        p.wield.waiting = None;
        p.wield.support[hand.index()] = Support::Torch;
        if shown { self.show_support_pass(hand, Support::Torch); }
        String::new()
    }

    fn show_support_pass(&mut self, hand: Hand, of: Support) {
        let cells = (self.seated() as u64) << 2 | u64::from(of == Support::Torch) << 1 | hand as u64;
        let p = &self.player;
        self.events.push(Event { kind: Ev::SupportPass, x: p.x, y: p.y, cells, ..Default::default() });
    }

    pub(crate) fn clear_support(&mut self, hand: Hand) {
        self.player.wield.support[hand.index()] = Support::Weapon;
        self.player.wield.lowered[hand.index()] = false;
        self.player.wield.pressed[hand.index()] = false;
        self.player.wield.waiting = None;
    }

    pub(crate) fn bring_up_shields(&mut self) -> bool {
        let p = &mut self.player;
        let mut shield = false;
        for hand in Hand::ALL {
            if p.can_raise_shield(hand) {
                p.wield.lowered[hand.index()] = false;
                shield = true;
            }
        }
        shield
    }

    /// The existing stroke code reads the weapon that actually took the input. An occupied pair
    /// stays readied while alternating attacks. Taking up a two-handed weapon still takes a draw.
    pub(crate) fn choose_weapon_hand(&mut self, input: &Input) -> Input {
        let mut input = *input;
        if input.combat && !input.attack && !input.offhand { return input; }
        let bare = self.player.unarmed();
        for side in Hand::ALL {
            let button = if side == Hand::Right { &mut input.attack } else { &mut input.offhand };
            if self.player.wield.support[side.index()] == Support::Weapon { continue; }
            let pressed = std::mem::replace(&mut self.player.wield.pressed[side.index()], *button);
            if *button && !pressed && !matches!(self.player.act, Act::Hurt | Act::Dead) {
                if self.player.wield.support[side.index()] == Support::Lantern && !input.lamp { self.tends_lantern(); }
                else if self.player.torch_selected(side) { self.toggle_torch(side); }
                else if self.player.shield_selected(side) {
                    self.player.wield.lowered[side.index()] ^= true;
                    if self.player.shield_lowered(side) { *self.player.gear.shield_raise_mut(side) = 0.; }
                }
            }
            *button = false;
        }
        let p = &mut self.player;
        if bare || matches!(p.act, Act::Parry | Act::Charge) { return input; }
        if input.kick || input.next || input.prev || matches!(p.act, Act::Hurt | Act::Dead) { p.wield.waiting = None; }
        let queued = p.wield.waiting.take().filter(|(hand, until)| self.time <= until.abs() && p.visible_weapon_in(*hand).is_some());
        let hand = if input.attack { Hand::Right } else if input.offhand { Hand::Left }
            else if let Some((hand, _)) = queued { hand } else { return input };
        if p.weapon_hand() == hand {
            if let Some((_, until)) = queued.filter(|(h, _)| *h == hand && !input.attack && !input.offhand)
                && self.time < p.ready_at {
                p.wield.waiting = Some((hand, until));
                return input;
            }
            return Input { attack: true, ..input };
        }
        let Some(next) = p.wield.spare else { return Input { attack: false, ..input } };
        if matches!(p.act, Act::Attack | Act::Kick | Act::Hurt) || p.weapon == Weapon::Bow && p.arms.draw > 0. || self.time < p.wield.spare_ready {
            let buffer = crate::tuning::arms::BUFFER;
            let left = match p.act {
                Act::Attack => p.attack_pose_time() - p.act_t,
                Act::Kick => crate::tuning::kick::LASTS - p.act_t,
                _ => 0.,
            };
            if let Some(press) = queued.filter(|(h, _)| *h == hand) { p.wield.waiting = Some(press); }
            else if !input.kick && (p.weapon != Weapon::Bow || p.arms.draw == 0.) && left <= buffer && p.wield.spare_ready <= self.time + buffer {
                p.wield.waiting = Some((hand, self.time + buffer));
            }
            return Input { attack: false, ..input };
        }

        let needs_draw = p.weapon.needs_both_hands() || next.needs_both_hands();
        let whole = queued.is_some_and(|(h, until)| h == hand && until < 0.);
        // A chain goes on in the other hand, unless a wall has stopped it or the pause was too long.
        let left_off = p.ready_at;
        let goes_on = p.pair_of_blades() && !p.arms.rang && self.time <= left_off + crate::tuning::arms::LINK;
        let beat = if goes_on { p.arms.beat } else { 0 };
        p.change_weapon_hand(hand, next);
        let counter = p.arms.counter;
        p.arms.clear_grip();
        p.arms.pressed = false;
        if needs_draw {
            self.draws(next);
            self.player.wield.waiting = Some((hand, self.player.ready_at + crate::tuning::arms::BUFFER));
            return Input { attack: false, ..input };
        }
        p.arms.counter = counter;
        if beat > 0 {
            // The time to go on in runs from the last blow, whichever hand it was.
            p.arms.beat = beat;
            p.ready_at = p.ready_at.larger(left_off.smaller(self.time));
        }
        if whole {
            // It was drawn beside the first one, and is let go from there unless its button is still down.
            (p.act, p.act_t) = (Act::Charge, p.charge_time());
            p.arms.drawn = crate::arsenal::Drawn { face: input.aim.unwrap_or(p.face), pitch: input.pitch, ..Default::default() };
            return input;
        }
        Input { attack: true, ..input }
    }
}
