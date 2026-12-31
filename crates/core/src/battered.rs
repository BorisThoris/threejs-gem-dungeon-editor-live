//! What lost hearts leave on the hands and the arms of whoever goes down: scrapes, cuts and bruises. Each has a place of its own and
//! is there from so many lost hearts on, so more of them come and they get worse, and they go again as the hearts come back. And
//! what poison leaves on one's own limbs. It is read off the player and decides nothing.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::{ether::Body, gloves};
use crate::state::Player;
use crate::tuning::seen::*;
use gem_matter::looks::{State, shown};
use gem_matter::{Figure, Stuff, Zone, along::{self, Where}, lerp, plan, smooth};
use std::f32::consts::TAU;

/// How much of their hearts somebody has lost, in eighths.
pub(crate) fn lost(p: &Player) -> u8 {
    let most = p.max_lives.larger(1);
    ((most - p.lives.clamp(0, most)) as f32 / most as f32 * EIGHTHS).ceil() as u8
}
/// And how ill they are.
pub(crate) fn ill(p: &Player) -> u8 { (p.ill / crate::tuning::poison::MOST * EIGHTHS).ceil().clamp(0., EIGHTHS) as u8 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How { Open, Cut, Scrape, Bruise }
/// One of them, and what is open of a cut comes by itself. `half`: half as long and half as wide, in tiles, and `leans` in turns. `rgb` and `much`: its color, and how much of that is
/// seen; a scrape has none, for it shows the inside of what it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hurt { pub how: How, pub at: Where, pub half: [f32; 2], pub leans: f32, pub rgb: Option<[u8; 3]>, pub much: f32 }
impl Hurt {
    /// Whether what is so far down the arm from its middle, and so far round, in tiles, is in it. `least`: it is no thinner than twice that.
    pub fn covers(&self, down: f32, across: f32, least: f32) -> bool {
        let (s, c) = (self.leans * TAU).sine_cosine();
        let [long, wide] = self.half.map(|v| v.larger(least));
        let (u, v) = ((down * c + across * s) / long, (across * c - down * s) / wide);
        u * u + v * v <= 1.
    }
}

/// All that somebody has on that arm, `right` or left. What comes first lies over what comes after it. Through a glove as hard as a
/// blade nobody sees a bruise or into a cut, only what has run out of it.
pub fn hurts(p: &Player, right: bool) -> Vec<Hurt> {
    let mut all = of(lost(p), p.limbs.bleeds(), right);
    if !all.is_empty() && gloves::glove(&p.gear, usize::from(right)).is_some_and(|g| g.hard()) { all.retain(|h| !matches!(h.how, How::Open | How::Bruise)); }
    all
}

fn of(eighths: u8, blood: Stuff, right: bool) -> Vec<Hurt> {
    let gone = eighths as f32 / EIGHTHS;
    let blood = blood.row().flow.or(Stuff::Blood.row().flow).map_or([0; 3], |f| f.rgb);
    let red = Stuff::Blood.row().flow.map_or([0; 3], |f| f.rgb);
    [(How::Open, CUTS), (How::Cut, CUTS), (How::Scrape, SCRAPES), (How::Bruise, BRUISES)].into_iter().flat_map(|(how, all)| all.iter().map(move |a| (how, a)))
        .filter(|(_, a)| a.0 == right && gone >= a.1)
        .map(|(how, &(_, from, at, half, leans))| {
            let size = if how == How::Open { OPEN } else { [1.; 2] };
            let (rgb, much) = match how {
                // Under any sleeve there is flesh, and it is red if blood runs in it.
                How::Open => (Some(if blood == red { Stuff::Flesh.looks().inside.map_or(blood, |l| l.0.map(|c| (c as f32 * DEEP) as u8)) } else { blood }), 1.),
                How::Cut => (Some(blood), BLOODY),
                // It is under the skin, and dark.
                How::Bruise => (Some(blood.map(|c| (c as f32 * UNDER) as u8)), BRUISED),
                How::Scrape => (None, SCRAPED),
            };
            Hurt { how, at, half: [0, 1].map(|i| half[i] * size[i] * lerp(BEGINS, 1., smooth(0., GROWS, gone - from))), leans, rgb, much }
        }).collect()
}

/// Puts them on a body of grains. They are on skin and sleeve alone: an arm of iron has none, and what has run over a place already
/// covers it. One's own arm has them on its mesh, where a finger is thinner than a grain.
pub(crate) fn batters(b: &mut Body, f: Figure, eighths: u8, blood: Stuff) {
    if eighths == 0 { return; }
    let p = plan(f);
    for right in [false, true] { for hurt in of(eighths, blood, right) {
        let (far, round) = hurt.at.spot(right);
        let part = &along::arm(f, if right { Zone::ArmR } else { Zone::ArmL })[(far as usize).smaller(2)];
        for g in &part.grains {
            // The short way round, and the way over the arm in tiles.
            let by = g.round - round;
            if !hurt.covers((g.along - far) * part.long, (by - (by + 0.5).floor()) * part.girth, p.grain * THIN) { continue; }
            let (slot, is) = (&p.slots[g.i], &mut b.skin[g.i]);
            if !is.held || !takes(is.stuff) || is.stuff != slot.stuff || is.rgb != slot.rgb { continue; }
            let to = hurt.rgb.unwrap_or_else(|| shown(is.stuff, slot.rgb, &State { raw: u8::MAX, ..State::default() }, slot.at, g.i).0);
            is.rgb = std::array::from_fn(|k| lerp(slot.rgb[k] as f32, to[k] as f32, hurt.much) as u8);
        }
    } }
}

/// One's own limb with so many eighths of the worst poison in it. Whoever else sees it has it from the body's own grains, which show
/// violet by how ill they are.
pub(crate) fn sickens(b: &mut Body, eighths: u8) {
    if eighths == 0 { return; }
    let Some(violet) = Stuff::Venom.row().flow.map(|f| f.rgb) else { return };
    for (i, s) in b.skin.iter_mut().enumerate().filter(|(_, s)| s.held && takes(s.stuff)) {
        if crate::seen::patched(i, VIOLET_FROM, eighths as u32 * SICKENS) { s.rgb = std::array::from_fn(|k| lerp(s.rgb[k] as f32, violet[k] as f32, VIOLET) as u8); }
    }
}

/// Skin and sleeve.
fn takes(s: Stuff) -> bool { matches!(s, Stuff::Flesh | Stuff::Cloth) }

#[cfg(test)]
mod tests {
    use gem_matter::same::Same;
    use gem_matter::same::Alike;
    use crate::World;
    use crate::data::Delver;
    use crate::ether::Body;
    use crate::seen::{Shows, body, figure, limb_of};
    use gem_matter::{Figure, Zone, along, plan};

    const ARMS: [Zone; 2] = [Zone::ArmL, Zone::ArmR];
    fn hurt(lives: i32) -> World { let mut w = World::lab(5); w.player.lives = lives; w }
    /// Every place on an arm that is not seen in its own color, as how far down the arm it is and how far round.
    fn on(b: &Body, f: Figure, zone: Zone) -> Vec<(usize, f32, f32)> {
        along::arm(f, zone).iter().flat_map(|part| &part.grains).filter(|g| b.skin[g.i].held && b.skin[g.i].rgb != plan(f).slots[g.i].rgb).map(|g| (g.i, g.along, g.round)).collect()
    }

    #[test]
    fn each_lost_heart_leaves_more_on_both_arms_and_takes_it_along_when_it_comes_back() {
        for &who in Delver::ALL { for zone in ARMS {
            let (f, right) = (figure(who), zone == Zone::ArmR);
            let mut was: (Vec<usize>, Vec<super::Hurt>) = Default::default();
            for lives in (0..=9).rev() {
                let w = hurt(lives);
                let now = (on(&body(who, &w.player, 0), f, zone).iter().map(|p| p.0).collect::<Vec<_>>(), super::hurts(&w.player, right));
                assert!(was.0.iter().all(|i| now.0.contains(i)), "{who:?} {zone:?}: a mark goes at {lives} hearts");
                assert!(was.1.iter().all(|h| now.1.iter().any(|n| (n.how, n.at) == (h.how, h.at) && n.half[0] >= h.half[0])), "{who:?} {zone:?} at {lives} hearts");
                assert_eq!((now.0.is_empty(), now.1.is_empty()), (lives == 9, lives == 9), "{who:?} {zone:?} at {lives} hearts");
                if (1..9).contains(&lives) { assert!(now.1 != was.1, "{who:?} {zone:?}: {lives} hearts look like one more"); }
                let all: usize = along::arm(f, zone)[..2].iter().map(|p| p.grains.len()).sum();
                assert!(now.0.len() * 2 < all, "{who:?} {zone:?}: {} of {all} at {lives} hearts", now.0.len());
                was = now;
            }
        } }
    }

    /// One's own arm has them by place and a friend sees them on grains, so it is where they are that is the same.
    #[test]
    fn a_friend_sees_the_cuts_where_one_sees_them_oneself() {
        for &who in Delver::ALL { for lives in [8, 6, 3, 1] { for zone in ARMS {
            let (w, right) = (hurt(lives), zone == Zone::ArmR);
            let (parts, seen) = (along::arm(figure(who), zone), on(&body(who, &w.player, 0), figure(who), zone));
            for h in super::hurts(&w.player, right) {
                let (far, round) = h.at.spot(right);
                let part = &parts[far as usize];
                let near = seen.iter().filter(|g| g.1 as usize == far as usize)
                    .map(|g| { let by = g.2 - round; ((g.1 - far) * part.long).hypotenuse((by - by.round()) * part.girth) }).fold(f32::INFINITY, Alike::smaller);
                assert!(near < 0.06, "{who:?} {zone:?} at {lives}: {h:?} is {near} from any that a friend sees");
            }
        } } }
    }

    #[test]
    fn a_hard_glove_shows_the_blood_and_no_bruise() {
        use super::How::*;
        let has = |w: &World| [Open, Cut, Scrape, Bruise].map(|how| super::hurts(&w.player, true).iter().any(|h| h.how == how));
        let mut w = hurt(1);
        assert_eq!(has(&w), [true; 4]);
        w.lab_cut(2, 1.);
        assert_eq!(has(&w), [false, true, true, false]);
        // A jack of cloth is soft, and a suit that has mostly come off covers nothing.
        for (cut, left) in [(1, 1.), (2, 0.1)] { w.lab_cut(cut, left); assert_eq!(has(&w), [true; 4], "cut {cut} with {left} left"); }
    }

    #[test]
    fn poison_shows_on_ones_own_arm_and_is_gone_with_it() {
        let mut w = World::lab(5);
        let _view = gem_matter::moves::near_view(figure(w.delver));
        let share = |w: &World| on(&limb_of(w.delver, &w.player, 0, Zone::ArmR), Figure::OwnLimbs, Zone::ArmR).len();
        assert_eq!(share(&w), 0);
        let clean = Shows::of(w.delver, &w.player);
        let mut was = 0;
        for ill in [0.2, 0.5, 0.9] {
            w.player.ill = ill;
            let now = share(&w);
            assert!(now > was, "{now} at {ill} after {was}");
            assert_ne!(Shows::of(w.delver, &w.player).limb(), clean.limb());
            was = now;
        }
        // A friend has it from how ill the body is, and not a second time.
        let f = figure(w.delver);
        assert!(on(&body(w.delver, &w.player, 0), f, Zone::ArmR).is_empty());
        w.player.ill = 0.;
        assert_eq!((share(&w), Shows::of(w.delver, &w.player)), (0, clean));
    }
}
