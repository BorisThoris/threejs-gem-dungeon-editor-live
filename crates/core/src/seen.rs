//! What somebody who goes down looks like to whoever goes along: read off the player they are, and never written back. The
//! rules do not know this file.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::{Delver, Weapon};
use crate::ether::Body;
use crate::state::*;
use crate::tuning::seen::*;
use crate::wounds::Ail;
use crate::wield::Hand;
use gem_matter::looks::Stain;
use gem_matter::moves::Does;
use gem_matter::{Figure, R, Stuff, V, Zone, plan};

pub fn figure(d: Delver) -> Figure { Figure::Vagrant.look(d as usize) }
/// The weapon that would lie on the floor if it were dropped is the one in the hand.
pub fn weapon(w: Weapon) -> Figure { w.figure() }
fn lantern_in_hand(p: &Player) -> bool {
    if p.climbing() || p.motion.swim { return false; }
    let h = p.lamp_hand();
    p.lamp_hand_free() && p.gear.shield_in(h).is_none_or(|_| !p.shield_free(h) && !p.shield_selected(h))
}
/// Whether there is a flame in their lantern.
pub fn alight(p: &Player) -> bool { p.lamp_up && p.oil > 0. && lantern_in_hand(p) }

/// What there is to go by: while this is the same, so are the bodies.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shows { who: Delver, weapons: [Option<Weapon>; 2], edge: [(u32, u32); 2], lantern: bool, piece: (u32, u32), limbs: u64, plates: u32, cracked: bool, alight: bool, /// Eighths of the worst there is: blood, soot, rime, lost hearts and poison.
    marks: [u8; 5] }
impl Shows {
    pub fn of(who: Delver, p: &Player) -> Shows { Shows { who, weapons: Hand::ALL.map(|h| p.visible_weapon_in(h)), edge: Hand::ALL.map(|h| p.visible_weapon_in(h).map_or((0, 0), |w| (p.gear.nicked(w), p.gear.look_of(w)))), lantern: lantern_in_hand(p), piece: p.gear.piece.as_ref().filter(|_| Hand::ALL.into_iter().any(|h| p.visible_weapon_in(h) == Some(Weapon::Found))).map_or((0, 0), |k| (k.figure as u32 + 1, k.body.skin.iter().filter(|s| s.held).count() as u32)), limbs: p.limbs.look(), plates: p.gear.plates.as_ref().map_or(0, |b| b.1.rev), cracked: p.gear.cracked, alight: alight(p), marks: { let [bled, burnt, cold] = [Ail::Bleed, Ail::Burn, Ail::Chill].map(|a| (p.wounds.of(a) * 8.).ceil() as u8); [bled, burnt, cold, crate::battered::lost(p), crate::battered::ill(p)] } } }
    /// What there is to go by for a limb alone, as `limb_of` has it: whose it is, what it is made of and what lies on it.
    pub fn limb(&self) -> (Delver, u64, [u8; 5]) { (self.who, self.limbs, self.marks) }
    /// Whether no heart is lost.
    pub fn whole(&self) -> bool { self.marks[3] == 0 }
    /// And for what is worn on it.
    pub fn worn(&self) -> u32 { self.plates }
}

/// Somebody's body, lantern and all. `rev`: newer than this.
pub fn body(who: Delver, p: &Player, rev: u32) -> Body {
    let f = figure(who);
    let (plan, mut b) = (plan(f), Body::of(f, true, rev));
    if !lantern_in_hand(p) { for (i, s) in plan.slots.iter().enumerate().filter(|(_, s)| s.zone == Zone::Held) { b.drop(s, i); } }
    let glass = |s: &gem_matter::Slot| s.zone == Zone::Held && s.stuff == Stuff::Ember;
    for (i, s) in plan.slots.iter().enumerate().filter(|(_, s)| glass(s)) {
        if !b.skin[i].held { continue; }
        // A crack runs once round the glass, and what was in its way is out.
        let round = s.at.1.arctangent2(s.at.0);
        if p.gear.cracked && (s.at.2 - 0.04 * (round * 3.).sine()).abs() < plan.grain * 0.5 { b.drop(s, i); continue; }
        if !alight(p) { (b.skin[i].glow, b.skin[i].rgb) = (0, SOOT); }
    }
    marked(who, p, f, &mut b);
    crate::gloves::put_on(&mut b, f, &p.gear);
    b
}
/// What they are made of, and what lies on that: blood, soot and rime, the same on somebody else as on one's own limb; and
/// what lost hearts leave, which the mesh of one's own arm has by itself (`battered::hurts`).
fn marked(who: Delver, p: &Player, f: Figure, b: &mut Body) {
    let [bled, burnt, cold, lost, _] = Shows::of(who, p).marks;
    crate::limbs::dress(b, f, &p.limbs);
    crate::gear::bloody(b, bled as u32, p.limbs.bleeds());
    if f != Figure::OwnLimbs { crate::battered::batters(b, f, lost, p.limbs.bleeds()); }
    for i in 0..b.skin.len() {
        if !b.skin[i].held || !matches!(b.skin[i].stuff, Stuff::Flesh | Stuff::Cloth) { continue; }
        let on = |eighths: u8, k: u32| patched(i, k, eighths as u32 * 14);
        if on(burnt, 7) || on(cold, 90) { b.stain_with(i, Stain { char: if on(burnt, 7) { 200 } else { 0 }, rime: if on(cold, 90) { 255 } else { 0 }, ..Stain::NONE }); }
    }
}
/// Whether a grain is one of so many of 256. In patches: what is beside a burnt place is mostly burnt too. `k`: which patches.
pub(crate) fn patched(i: usize, k: u32, of: u32) -> bool {
    let h = |n: usize| (n as u32 + k).wrapping_mul(0x9e37_79b1) >> 24;
    (h(i / 11) * 3 + h(i)) / 4 < of
}
/// The parts of their own body below the eyes. The arms are drawn with what they hold.
pub fn body_below_eyes(who: Delver, p: &Player, rev: u32) -> Body {
    visible_body(who, p, rev, |zone| matches!(zone, Zone::Torso | Zone::Heart | Zone::LegL | Zone::LegR))
}

/// A spectator's body under the separate sleeve meshes.
pub fn body_under_sleeves(who: Delver, p: &Player, rev: u32, removed: [bool; 2]) -> Body {
    visible_body(who, p, rev, |zone| match zone {
        Zone::ArmL => !removed[0],
        Zone::ArmR => !removed[1],
        _ => true,
    })
}

/// One limb from the same dressed figure used in the world.
pub fn limb_of(who: Delver, p: &Player, rev: u32, zone: Zone) -> Body {
    let _view = gem_matter::moves::near_view(figure(who));
    let f = Figure::OwnLimbs;
    let mut b = Body::of(f, true, rev);
    for (i, slot) in plan(f).slots.iter().enumerate() {
        if slot.zone != zone { b.drop(slot, i); }
    }
    marked(who, p, f, &mut b);
    crate::battered::sickens(&mut b, crate::battered::ill(p));
    b
}

fn visible_body(who: Delver, p: &Player, rev: u32, shows: impl Fn(Zone) -> bool) -> Body {
    let mut b = body(who, p, rev);
    for (i, slot) in plan(figure(who)).slots.iter().enumerate() {
        if !shows(slot.zone) { b.drop(slot, i); }
    }
    b
}

/// Leave what the hand holds. The arm and what is worn on it are drawn round the class figure's own.
pub fn clear_grip_limbs(f: Figure, b: &mut Body) {
    let arms = gem_matter::hands::limb_anchors(f);
    for (i, slot) in plan(f).slots.iter().enumerate() {
        // Pieces of the same glove can belong to the figure's heart for damage.
        // Their authored limb still tells the view which surface it is replacing.
        let side = match slot.over { Zone::ArmL => 0, Zone::ArmR => 1, _ => continue };
        if arms[side].is_some() { b.drop(slot, i); }
    }
}

/// What is held there, as a body of its own.
pub fn blade_in(p: &Player, hand: Hand, rev: u32) -> Option<(Figure, Body, Option<(V, R)>)> {
    p.visible_weapon_in(hand).map(|w| blade_of(p, w, rev))
}

pub fn blade(p: &Player, rev: u32) -> (Figure, Body, Option<(V, R)>) { blade_of(p, p.weapon, rev) }

pub fn blade_of(p: &Player, w: Weapon, rev: u32) -> (Figure, Body, Option<(V, R)>) {
    if let (Weapon::Found, Some(k), Some((f, b))) = (w, &p.gear.piece, crate::takes::in_hand(&p.gear, rev)) { return (f, b, Some(k.grip)); }
    let f = weapon(p.gear.like(w));
    // Plates and glass are no business of a blade's.
    let mut g = p.gear.clone();
    (g.plates, g.cracked) = (None, false);
    (f, crate::gear::hand(f, (p.gear.info(w).balls == 0).then_some(w), &g, rev), None)
}

/// What the arms are at, and how far through it, 0 to 1. `since`: seconds since the last blow or shot began, which goes on
/// after the rules have done with it.
pub fn does(p: &Player, since: f32) -> (Does, f32) {
    match p.act {
        Act::Dead => return (Does::Falls, (p.act_t / FALLS).smaller(1.)),
        // It lands when the rules say it does, halfway to the eye.
        Act::Kick => return (Does::Kick, crate::kick::pose_with(p.act_t, p.kick_windup())),
        Act::Hurt => return (Does::Hurt, (p.act_t / 0.28).smaller(1.)),
        Act::Parry => return (Does::Guard, p.parry_raise_at(p.act_t)),
        Act::Charge => return (Does::Wind, gem_matter::smooth(0., p.charge_time(), p.act_t)),
        _ => {}
    }
    // Crossbow arms follow the rail and string, outside the melee swing poses.
    if p.weapon == Weapon::Crossbow { return (Does::Nothing, 0.); }
    let (i, (windup, recovery)) = (p.gear.info(p.weapon), p.swing_times());
    if since >= windup + recovery { return (Does::Nothing, 0.); }
    if i.balls > 0 {
        let shot = since - windup;
        return if shot < 0. { (Does::Shoot, 0.) } else if shot < KICKS { (Does::Shoot, shot / KICKS) } else { (Does::Load, (shot - KICKS) / (recovery - KICKS).larger(crate::tuning::DT)) };
    }
    use gem_matter::Act as Motion;
    let how = match (p.gear.like(p.weapon), p.blow_motion(p.weapon)) {
        (_, Motion::Dive) => Does::Turn,
        (_, Motion::Stir) => Does::Return,
        (_, Motion::Fell) => Does::Chop,
        (Weapon::Greatsword, Motion::Attack) | (Weapon::Spear | Weapon::Bill | Weapon::Knife, _) => Does::Thrust,
        (Weapon::Axe | Weapon::Maul | Weapon::Pick | Weapon::Flail, _) => Does::Chop,
        _ => Does::Slash,
    };
    (how, edge_phase(since, (windup, recovery), &p.swing))
}

/// The body pose meets the target at the midpoint and returns from the actual contact on a rebound.
pub fn edge_phase(since: f32, (windup, recovery): (f32, f32), swing: &crate::contact::Swing) -> f32 {
    swing.rebound(since, windup, recovery, 0.5).unwrap_or_else(||
        if since < windup { since / windup * 0.5 } else { 0.5 + (since - windup) / recovery * 0.5 })
}

/// Whether what happens to somebody else is heard by whoever goes along. What only their own hands, head and purse tell them is not.
pub fn heard(kind: Ev) -> bool {
    use Ev::*;
    !matches!(kind, Hurt | Die | Notice | Deny | EnterRoom | Mend | Plated | Crack | Whet | Nick | Bound | EdgeGoes | Worked | PowerTurns | Tried | Unravel | Grain | Gem | Heal | RelicGet | WeaponGet | ItemGet | DeedDone | Pull | EtherShot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_courtyard_crossing_can_be_heard_by_everybody() {
        let e = crate::Event::crossed(122, 2, 59.5, 53.5);
        assert!(heard(e.kind));
        assert_eq!(e.crossing(), Some((122, 2)));
    }

    fn player() -> Player { crate::World::lab(5).player.clone() }

    #[test]
    fn a_wound_is_seen_on_whoever_has_it() {
        let mut w = crate::World::lab(5);
        let whole = body(Delver::ALL[0], &w.player, 1);
        for a in [Ail::Bleed, Ail::Burn, Ail::Chill] {
            let was = Shows::of(Delver::ALL[0], &w.player);
            w.lab_wound(a, 1.);
            assert_ne!(Shows::of(Delver::ALL[0], &w.player), was, "{a:?}");
        }
        let hurt = body(Delver::ALL[0], &w.player, 1);
        let slots = &plan(figure(Delver::ALL[0])).slots;
        let other = (0..slots.len()).filter(|i| whole.seen(&slots[*i], *i) != hurt.seen(&slots[*i], *i)).count();
        assert!(other * 4 > slots.len() && other < slots.len(), "{other} of {}", slots.len());
    }
    /// One's own arm is made of finer grains than the same arm on a friend, so it is the share of them that is the same.
    #[test]
    fn the_arm_before_the_eye_has_the_marks_that_others_see_on_it() {
        for who in [Delver::Vagrant, Delver::Courier] { for (k, a) in [Ail::Bleed, Ail::Burn, Ail::Chill].into_iter().enumerate() { for eighths in [0, 2, 5, 8] {
            let mut w = crate::World::lab(5);
            w.lab_wound(a, eighths as f32 / 8.);
            let _view = gem_matter::moves::near_view(figure(who));
            let shares = |b: &Body, f: Figure, zone: Zone| {
                let of: Vec<usize> = (0..b.skin.len()).filter(|&i| plan(f).slots[i].zone == zone && b.skin[i].held).collect();
                let on = |is: &dyn Fn(usize) -> bool| of.iter().filter(|i| is(**i)).count() as f32 / of.len() as f32;
                [on(&|i| b.skin[i].rgb != plan(f).slots[i].rgb), on(&|i| b.stain(i).char > 0), on(&|i| b.stain(i).rime > 0)]
            };
            for zone in [Zone::ArmL, Zone::ArmR] {
                let other = shares(&body(who, &w.player, 0), figure(who), zone);
                let own = shares(&limb_of(who, &w.player, 0, zone), Figure::OwnLimbs, zone);
                for n in 0..3 { assert!((own[n] - other[n]).abs() < 0.12 && (own[n] > 0.) == (n == k && eighths > 0), "{who:?} {a:?} {eighths} {zone:?}: {own:?} beside {other:?}"); }
            }
        } } }
    }
    #[test]
    fn everybody_has_a_figure_of_their_own() {
        let all: Vec<Figure> = Delver::ALL.iter().map(|d| figure(*d)).collect();
        assert_eq!(all, [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim]);
        assert_eq!([weapon(Weapon::Sword), weapon(Weapon::Blunderbuss)], [Figure::WSword, Figure::WBlunderbuss]);
    }
    #[test]
    fn a_lantern_that_is_down_gives_no_light_and_a_cracked_one_has_less_glass() {
        let mut p = player();
        let shine = |b: &Body| b.skin.iter().filter(|s| s.held).map(|s| s.glow as u32).sum::<u32>();
        let (lit, all) = { let b = body(Delver::Courier, &p, 0); (shine(&b), b.left) };
        let was = Shows::of(Delver::Courier, &p);
        p.gear.cracked = true;
        assert!(body(Delver::Courier, &p, 0).left < all);
        p.lamp_up = false;
        assert!(shine(&body(Delver::Courier, &p, 0)) < lit / 4, "{lit}");
        assert_ne!(was, Shows::of(Delver::Courier, &p));
    }
    #[test]
    fn a_notch_in_a_blade_is_seen_from_outside() {
        let mut p = player();
        for w in [Weapon::Sword, Weapon::Spear, Weapon::Axe] {
            p.weapon = w;
            let new = blade(&p, 0).1.left;
            p.gear.dull[w as usize] = 1.;
            let old = blade(&p, 0).1.left;
            assert!(old < new && old > new / 2, "{w:?}: {old} of {new}");
        }
    }
    #[test]
    fn a_blow_is_seen_to_land_when_it_lands() {
        let mut p = player();
        for w in [Weapon::Sword, Weapon::Spear, Weapon::Axe] {
            p.weapon = w;
            let (d, u) = does(&p, w.info().windup);
            assert!(d != Does::Nothing && (u - 0.5).abs() < 1e-3, "{w:?} {d:?} {u}");
            assert_eq!(does(&p, 9.).0, Does::Nothing);
        }
    }
}
