//! The player's own glove over the open satchel. It goes to the pocket that the interface has it at, and what is taken up goes with it:
//! until that is put down somewhere, its pocket is drawn empty. The world still owns the thing and only its picture is moved here.
use crate::{camera::Camera, grains::Grains, hands::Hands, weapon_mesh::grip::{Hold, HoldAt}};
use gem_core::{Item, World, lying, tuning::bags::BOTTOM};
use gem_matter::{Figure, R, V, aim, moves::Grip};
use gem_ui::Reach;

/// How high over the leather the middle of a find is drawn that lies in its pocket.
pub(crate) const LIES: f32 = BOTTOM + 0.09;
/// How much higher it is held. What is let go of begins to settle from there.
pub(crate) const LIFTS: f32 = 0.2;
/// How far on this side of a pocket the fist is: with something in it, and empty, when it must not hide what lies there.
const GRIPS: f32 = 0.10;
const POINTS: f32 = 0.24;
/// How far its fingers are open over nothing, 0 to 1. Closed on something they are 0, and as it is let go of 1.
const RESTS: f32 = 0.7;
/// How much smaller than before the eye an arm over the satchel is, and how it slopes: so much higher for each step back.
const SIZE: f32 = 0.73;
const SLOPES: f32 = 0.27;
/// From the hand back to the elbow and on from there to the shoulder, in tiles before the eye.
const FOREARM: f32 = 1.;
const UPPER: f32 = 0.5;
/// Of what is left of its way, how much the hand makes in a second, as a power of e.
const QUICK: f32 = 16.;
/// In a party a move takes effect a little later. So many seconds the open hand waits for it, and then the find goes back.
const WAITS: f32 = 0.35;

/// What the fist is closed on: a thing out of the satchel, or one of the belt that has no body yet. `open`: seconds since it was let go.
#[derive(Clone, Copy)]
struct Held { item: Item, from: Option<usize>, body: Option<usize>, open: Option<f32> }

#[derive(Default)]
pub(crate) struct PackHand { over: Option<usize>, at: V, out: f32, open: f32, held: Option<Held> }

impl PackHand {
    /// Brings it on its way. If it opens over what then stays where it was, says which that is and where the hand had it.
    pub fn follow(&mut self, w: &World, bag: usize, reach: Option<Reach>, calm: bool, dt: f32) -> Option<(usize, V)> {
        let all = w.satchel_holds(bag);
        let body = |place: usize| all.iter().find(|h| h.1 == place).map(|h| h.0);
        let reach = reach.unwrap_or_default();
        self.over = reach.over;
        let to = self.over.and_then(|place| w.satchel_spot(bag, place)).map(|(x, y)| V(x, y, LIES));
        let k = if calm { 1. } else { 1. - (-dt * QUICK).exp() };
        if let Some(to) = to { self.at = if self.out <= 0. { to } else { self.at.lerp(to, k) }; }
        self.out += (if to.is_some() { 1. } else { 0. } - self.out) * k;
        if to.is_none() && self.out < 0.01 { self.out = 0.; }
        let opens = if reach.holds.is_some() { 0. } else if self.held.is_some() { 1. } else { RESTS };
        self.open += (opens - self.open) * k;

        if let Some((item, from)) = reach.holds {
            if self.held.is_none_or(|h| h.open.is_some() || (h.item, h.from) != (item, from)) {
                self.held = Some(Held { item, from, body: from.and_then(body), open: None });
            }
            return None;
        }
        let h = self.held.as_mut()?;
        let open = h.open.map_or(0., |t| t + dt);
        h.open = Some(open);
        let h = *h;
        let stays = match h.from {
            Some(from) => h.body.is_some() && body(from) == h.body,
            // From the belt it is on its way until it stands in the pocket under the hand.
            None => self.over.is_some_and(|place| !body(place).is_some_and(|k| w.floor.things[k].n == h.item as i32)),
        };
        if stays && open < WAITS && (self.over != h.from || h.from.is_none()) { return None; }
        self.held = None;
        h.body.filter(|_| stays).map(|k| (k, self.at))
    }
    /// The thing that is in the hand, and so not drawn where the world has it.
    pub fn has(&self) -> Option<usize> { self.held?.body }
    /// Where the hand had something that now stands in that pocket, if it is what it put there.
    pub fn put(&self, body: usize, place: usize) -> Option<V> {
        let h = self.held?;
        (h.body == Some(body) || h.body.is_none() && self.over == Some(place)).then_some(self.at)
    }
    /// `g`: how high the ground is there. `turn` takes something that is so tall and wide to how it lies in a pocket.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, w: &World, bag: usize, cam: &Camera, g: f32, turn: impl Fn(Figure) -> R, hands: &mut Hands, out: &mut Grains) {
        if self.out <= 0. { return; }
        let Some((_, _, stands)) = w.goods_lie(bag) else { return };
        let (forward, right) = (-stands.go(V(1., 0., 0.)), V(cam.right[0], cam.right[1], cam.right[2]));
        // It comes from below the picture, as the hands do that set the satchel down.
        let away = (-forward * 0.68 + right * 0.25 + V(0., 0., -0.12)) * (1. - self.out);
        let at = self.at + V(0., 0., g + LIFTS) + away;
        let held = self.held.filter(|_| self.over.is_some());
        if let Some(h) = held {
            let what = lying::look(h.item as usize, &w.lore.tint);
            crate::pack_motion::prop(out, what, at, turn(what));
        }
        // The arm comes from the right, so that it lies across as few pockets as may be.
        glove(Figure::ArmSatchelRight, at - forward * if held.is_some() { GRIPS } else { POINTS }, forward - right * 0.6, self.open, w, cam, hands, out);
    }
}

/// A hand that is closed on something upright there, its knuckles that way and the arm behind it. `open`: how far its fingers are open.
#[allow(clippy::too_many_arguments)]
pub(crate) fn glove(what: Figure, at: V, ahead: V, open: f32, w: &World, cam: &Camera, hands: &mut Hands, out: &mut Grains) {
    let turn = aim(V(0., 0., 1.), ahead);
    let back = V(0., 0., SLOPES) - turn.0;
    let elbow = at + back * (FOREARM * SIZE);
    let side = usize::from(what == Figure::ArmSatchelRight);
    // What is worn over the arm as grains goes round it.
    out.reach(HoldAt { hold: Hold::Fist, grip: Grip { at, turn }, side, open }, [elbow + back * (UPPER * SIZE), elbow], SIZE, cam);
    let turn = R((turn.0 - V(0., 0., SLOPES)) * SIZE, turn.1 * SIZE, turn.2 * SIZE);
    let body = hands.arm(what, None, &w.player, 0);
    out.body(0xff00_0000 | what as u32, what, body, 0., 0., 0., |parts, _| {
        gem_matter::pose(what, gem_matter::Act::Idle, 0., parts);
        for part in parts { part.at = at + turn.go(part.at); part.turn = turn.then(part.turn); }
    });
}
