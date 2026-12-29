//! Portable fire, with a separate body and remaining fuel for each torch.

use crate::ether::Body;
use crate::gear::Gear;
use crate::map::{ThingKind, is_alight};
use crate::takes::{Piece, Wear, in_grip};
use crate::tuning::{DT, torches::*};
use crate::wield::Hand;
use crate::{Act, Ev, Light, LightKind, Player, World};
use gem_matter::{Figure, R, V, same::{Alike, Same}};

#[derive(Clone, Debug)]
pub struct Torch {
    pub piece: Piece,
    pub lit: bool,
    pub(crate) left: f32,
}
crate::pack::pack!(Torch { piece, lit, left });

impl Torch {
    fn new(body: Body, left: f32, lit: bool) -> Option<Self> {
        Some(Self { piece: Piece::of(Figure::Torch, body)?, lit, left })
    }

    pub(crate) fn to_text(&self) -> String { format!("{}/{}/{}", self.left, self.lit as u8, self.piece.to_text()) }

    pub(crate) fn from_text(s: &str) -> Option<Self> {
        let (left, rest) = s.split_once('/')?;
        let (lit, piece) = rest.split_once('/')?;
        let lit = match lit { "0" => false, "1" => true, _ => return None };
        let left = left.parse().ok().filter(|n| (0. ..=FUEL).contains(n))?;
        let piece = Piece::from_text(piece, |f, _| f == Figure::Torch)?;
        Some(Self { piece, lit: lit && left > 0., left })
    }
}

impl Gear {
    pub fn torch_in(&self, hand: Hand) -> Option<&Torch> { self.torches[hand.index()].as_ref() }
}

impl Player {
    pub fn torch_held(&self, hand: Hand) -> Option<&Torch> {
        let busy = self.has_two_handed_weapon() && !self.rests_two_handed_weapon();
        (!busy && self.act != Act::Dead && self.torch_selected(hand)).then(|| self.gear.torch_in(hand)).flatten()
    }

    fn torch_space(&self) -> Option<Hand> {
        [Hand::Left, Hand::Right].into_iter().find(|h| self.gear.torch_in(*h).is_none())
    }

    pub(crate) fn torch_lights(&self, out: &mut Vec<Light>) {
        out.extend(Hand::ALL.into_iter().filter_map(|hand| self.torch_light(hand)));
    }

    /// The light used by the rules. The picture puts it at the wick in the posed hand.
    pub fn torch_light(&self, hand: Hand) -> Option<Light> {
        if !self.torch_held(hand)?.lit { return None; }
        let (c, s) = (self.face.cosine(), self.face.sine());
        let side = if hand == Hand::Right { SIDE } else { -SIDE };
        Some(Light { x: self.x + c * AHEAD - s * side, y: self.y + s * AHEAD + c * side, h: self.z + HIGH, radius: LIGHT, kind: LightKind::Torch })
    }
}

impl World {
    pub(crate) fn torch_offer(&self) -> (String, bool) {
        if self.player.torch_space().is_some() { ("Take the torch".into(), true) }
        else { ("Already carrying two torches".into(), false) }
    }

    pub(crate) fn take_wall_torch(&mut self, i: usize) {
        let Some(hand) = self.player.torch_space() else { return };
        let body = self.prop(i).map_or_else(|| Body::of(Figure::Torch, true, 0), |p| p.body.clone());
        let Some(torch) = Torch::new(body, FUEL, true) else { return };
        self.unprop(i);
        self.floor.things[i].gone = true;
        self.take_torch(hand, torch);
    }

    fn take_torch(&mut self, hand: Hand, torch: Torch) {
        self.player.gear.torches[hand.index()] = Some(torch);
        let reason = self.ready_torch_in(hand);
        self.say(if reason.is_empty() { "The button of the hand that holds it tends the torch." } else { "Torch carried. Choose its hand in the satchel." });
    }

    pub(crate) fn take_loose_torch(&mut self, i: usize) {
        let Some(hand) = self.player.torch_space() else { return };
        let l = &self.lost[i];
        let left = l.wear.as_ref().map_or(FUEL, |w| FUEL * (1. - w.blade.char));
        let Some(torch) = Torch::new(l.body.clone(), left, false) else { return };
        self.lost.swap_remove(i);
        self.take_torch(hand, torch);
    }

    pub(crate) fn lays_torch(&mut self) -> bool {
        let Some(hand) = Hand::ALL.into_iter().find(|&h| self.player.torch_selected(h)) else { return false };
        let torch = self.player.gear.torches[hand.index()].take().expect("a selected torch");
        self.clear_support(hand);
        let (x, y) = self.free_near(self.player.x, self.player.y);
        let lie = R(V(0., 1., 0.), V(0., 0., 1.), V(1., 0., 0.));
        let p = torch.piece;
        let parts = in_grip(p.figure, p.grip, V::default(), lie, 1.);
        let mut wear = Wear { laid: true, ..Default::default() };
        wear.blade.char = 1. - torch.left / FUEL;
        self.falls(p.figure, p.body, &parts, V(x, y, SET_DOWN), Some(wear));
        true
    }

    pub(crate) fn toggle_torch(&mut self, hand: Hand) {
        let Some(t) = self.player.torch_held(hand) else { return };
        let (x, y) = (self.player.x, self.player.y);
        if t.left <= 0. { return self.say("The torch has burned out."); }
        let flame = self.player.lamp_up
            || self.player.torch_held(hand.other()).is_some_and(|t| t.lit)
            || self.hot(x, y)
            || self.floor.things.iter().any(|t| !t.gone && (is_alight(t) || t.on && t.kind == ThingKind::Forge)
                && (t.x - x).hypotenuse(t.y - y) < KINDLE && crate::nav::clear(&self.floor, x, y, t.x, t.y, true));
        if !t.lit && !flame { return self.say("Bring the torch to a flame."); }
        let t = self.player.gear.torches[hand.index()].as_mut().expect("held torch");
        t.lit ^= true;
        if t.lit { self.emit(Ev::LampUp, x, y, 0.); }
        else { self.goes_out(x, y, 0.); }
    }

    pub(crate) fn torches_step(&mut self) {
        let mut spent = false;
        for side in Hand::ALL {
            // Borrowing the torch hand for a blow does not put the torch away.
            let carried = self.player.act != Act::Dead && self.player.torch_selected(side);
            let Some(t) = &mut self.player.gear.torches[side.index()] else { continue };
            if !carried { t.lit = false; }
            if !t.lit { continue; }
            t.left = (t.left - DT).larger(0.);
            if t.left == 0. { t.lit = false; spent = true; }
        }
        if spent { self.goes_out(self.player.x, self.player.y, 0.); self.say("A torch burns out."); }
    }
}
