//! What burns in the things that have a flame, how much of it, and with how much air; and what every light the rules know is made
//! of. Its colour follows from that by `gem_matter::light`, and so does what whoever draws the flame needs. How far a light goes
//! and who is seen by it stays with whoever puts it there (`World::light_up`).

use crate::map::{Thing, ThingKind, is_hearth, is_kept_fire};
use crate::state::*;
use gem_matter::{Figure, Stuff, light};

/// A fire that stands somewhere: what burns, how much of its bed is alight, 0 to 1, how far from its middle that goes, and whose
/// embers it stands on, if they are anybody's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fuel { pub of: Stuff, pub much: f32, pub wide: f32, pub on: Option<Figure> }
/// What burns in a thing as it stands. None where nothing has a flame. One nobody has seen to burns low.
pub fn fuel(t: &Thing) -> Option<Fuel> {
    let low = |k: f32| if is_kept_fire(t) { 1. } else { k };
    let f = |of, much, wide, on| Some(Fuel { of, much, wide, on });
    match t.kind {
        _ if t.gone => None,
        // A rag steeped in fat, on a stick.
        ThingKind::Torch => f(Stuff::Tallow, 1., 0.1, Some(Figure::Torch)),
        ThingKind::Brazier if t.on => f(Stuff::Wood, low(0.21), 0.24, Some(Figure::Brazier)),
        // Round the foot of it.
        ThingKind::Font if is_hearth(t) => f(Stuff::Wood, 0.08, 0.36, None),
        _ => None,
    }
}

/// What a light of the rules comes from.
enum Of { /// A flame of this, with so much of the air it can use at the best of times; and how large, beside a torch's.
    Flame(Stuff, f32, f32), /// Nothing burns with a flame: it is so hot, and so large.
    Hot(f32, f32), /// The grains of a figure that shine cold, and how strongly.
    Grains(Figure, f32), /// What grows or lies there and shines cold.
    Cold(Stuff, f32), /// The day, from outside.
    Sky }
fn of(k: LightKind) -> Of {
    match k {
        LightKind::Fire => Of::Flame(Stuff::Wood, 0.45, 1.),
        LightKind::Lamp => Of::Flame(Stuff::Oil, 1., 1.),
        LightKind::Brazier => Of::Flame(Stuff::Wood, 0.75, 1.08),
        LightKind::Torch => Of::Flame(Stuff::Tallow, 0.52, 1.),
        LightKind::Glass => Of::Flame(Stuff::Oil, 0.86, 1.05),
        LightKind::Shop => Of::Flame(Stuff::Oil, 0.86, 0.97),
        LightKind::Sentry => Of::Flame(Stuff::Oil, 0.6, 0.72),
        LightKind::Bomb => Of::Flame(Stuff::Cloth, 0.5, 1.08),
        LightKind::Warden => Of::Hot(790., 1.7),
        LightKind::Boss => Of::Hot(900., 0.72),
        LightKind::Wisp => Of::Grains(Figure::Wisp, 5.),
        LightKind::Ward => Of::Grains(Figure::Ward, 4.5),
        LightKind::Moth => Of::Grains(Figure::Moth, 2.),
        LightKind::Font => Of::Grains(Figure::Font, 4.),
        LightKind::Sac => Of::Cold(Stuff::Bile, 3.4),
        LightKind::Heart => Of::Cold(Stuff::Blood, 3.6),
        LightKind::Glim => Of::Grains(Figure::Glim, 4.2),
        LightKind::Glow => Of::Cold(Stuff::Fungus, 2.6),
        LightKind::Day => Of::Sky,
    }
}
/// The colour and strength of a light, linear, with so much of the air it could have, 0 to 1. A flame that gets little burns low in
/// its colour and is dimmer; what shines cold does not ask.
pub fn color(k: LightKind, air: f32) -> [f32; 3] {
    match of(k) {
        Of::Flame(s, best, much) => flame_color(s, best * air).map(|c| c * much * (0.55 + 0.45 * air)),
        Of::Hot(t, much) => light::hot(t).map(|c| c * light::bright(t) * much),
        Of::Grains(f, much) => light::shown(f).map(|c| c * much),
        Of::Cold(s, much) => light::hue(s.row().grows.map(|g| g.rgb).or(s.row().flow.map(|f| f.rgb)).unwrap_or([255; 3])).map(|c| c * much),
        Of::Sky => [3.6, 4.3, 5.],
    }
}
/// The light of a flame of this as large as a torch's, that gets so much of the air it can use.
pub fn flame_color(s: Stuff, air: f32) -> [f32; 3] { light::flame(s).map_or([0.; 3], |f| { let t = f.with(air); f.rgb(t).map(|c| c * light::bright(t)) }) }
/// How wide what gives a light is, from its middle, and so how soft its shadows are.
pub fn wide(k: LightKind) -> f32 {
    match of(k) {
        Of::Flame(_, _, much) => if shut(k) { WICK } else { FLAME * much },
        Of::Hot(_, much) => FLAME * much,
        Of::Grains(f, _) => light::across(f).clamp(0.04, 0.3),
        // It lies on the ground, as far as it goes.
        Of::Cold(..) => 0.25,
        Of::Sky => 0.1,
    }
}
/// A flame as large as a torch's, and one on a wick.
const FLAME: f32 = 0.17;
const WICK: f32 = 0.09;
/// Whether its flame stands behind glass, where no draught comes at it.
pub fn shut(k: LightKind) -> bool { matches!(k, LightKind::Lamp | LightKind::Shop | LightKind::Glass | LightKind::Sentry) }
/// Whether a light is a flame, and moves as one.
pub fn flares(k: LightKind) -> bool { matches!(of(k), Of::Flame(..)) }

impl World {
    /// How much of the air it could use a flame gets here, 0 to 1.
    pub fn air_for(&self, x: f32, y: f32) -> f32 { 1. - self.air_spent(x, y) }
    /// The colour of one of its lights as it is now.
    pub fn light_color(&self, l: &Light) -> [f32; 3] { color(l.kind, self.air_for(l.x, l.y)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it was when it stood in a table: no place may be darker for being lit by what burns there.
    #[test]
    fn nothing_is_darker_for_burning_by_itself() {
        use LightKind::*;
        let was = [(Fire, [5.0, 2.1, 0.55]), (Lamp, [6.5, 4.29, 2.21]), (Brazier, [5.5, 2.53, 0.83]), (Torch, [5.5, 2.75, 0.99]), (Shop, [6.0, 3.72, 1.68]), (Wisp, [1.1, 4.25, 4.75]), (Warden, [6.0, 1.2, 0.36]),
            (Sentry, [4.0, 2.48, 0.64]), (Ward, [1.8, 2.79, 4.5]), (Moth, [1.4, 1.56, 2.0]), (Font, [1.0, 3.0, 3.8]), (Sac, [1.43, 3.23, 0.54]), (Glow, [0.73, 2.34, 1.87]), (Day, [3.6, 4.3, 5.0]),
            (Glim, [1.26, 3.36, 3.99]), (Glass, [6.5, 3.9, 1.76]), (Boss, [3.0, 0.9, 0.3]), (Bomb, [5.5, 2.48, 0.66])];
        let sees = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        let mut dark = vec![];
        for (k, c) in was { let now = color(k, 1.); println!("{k:?} {now:.2?}, was {c:?}"); if sees(now) < sees(c) * 0.95 { dark.push(k); } }
        assert!(dark.is_empty(), "darker: {dark:?}");
        // With little air it is redder and dimmer, and never out by that alone.
        let (full, thin) = (color(Torch, 1.), color(Torch, 0.2));
        assert!(sees(thin) < sees(full) && sees(thin) > sees(full) * 0.3 && thin[1] / thin[0] < full[1] / full[0]);
        assert_eq!(color(Glim, 0.), color(Glim, 1.));
        // And each is as wide as what gives it: no light is a point, and none fills a doorway.
        for (k, _) in was { let w = wide(k); println!("{k:?} {w:.2} wide"); assert!((0.04..=0.3).contains(&w), "{k:?} {w}"); }
        // A moth's is as wide as its wings, and so wider than the stones of a ward.
        assert!(wide(Lamp) < wide(Torch) && wide(Ward) < wide(Moth) && wide(Moth) < wide(Font));
    }
    #[test]
    fn whatever_has_a_flame_has_a_stuff_that_burns() {
        let mut t = World::lab(5).floor.things[0].clone();
        for k in [ThingKind::Torch, ThingKind::Brazier] { (t.kind, t.on, t.gone) = (k, true, false); let f = fuel(&t).unwrap(); assert!(light::flame(f.of).is_some() && !light::bed(f.on.unwrap()).is_empty(), "{k:?}"); }
        (t.kind, t.on) = (ThingKind::Brazier, false);
        assert_eq!(fuel(&t), None);
    }
}
