//! What a stuff looks like when something has been done to it: burnt, eaten, rusted, frozen, brittle, or broken so that its
//! inside shows. What can happen to it is worked out from its row and its meetings, so a stuff nobody has heard of yet has a
//! look too; only the colour of an inside has to be said, and even that has a stand-in.
//!
//! Each state is told by its pattern as well as by its colour: brittle is pale and crazed with dark lines, char is black and
//! crazed with pale ones, frost lies in white leaves, rust in warm blotches, and what was eaten is full of dark pits.

use crate::same::Same;
use crate::same::Alike;
use crate::bank::MEETINGS;
use crate::breaks::Breaks;
use crate::{Meet, Stuff, V};
use std::sync::OnceLock;

/// What a stuff can come to look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looks {
    /// Fresh from the break, and how that shines. None: its own colour, lighter.
    pub inside: Option<([u8; 3], u8)>,
    /// It is a metal that water does something to.
    pub rusts: bool,
    /// Fire leaves it as coal, and not only sooty.
    pub chars: bool,
    /// It goes brittle.
    pub snaps: bool,
    /// The colour of what eats it.
    pub eaten: Option<[u8; 3]>,
    /// It keeps its shape, so that it can break at all.
    pub breaks: bool,
}
/// What stays on one grain of a body after it was done, 0 to 255 each.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Stain { pub char: u8, pub eaten: u8, pub rust: u8, pub rime: u8 }
impl Stain { pub const NONE: Stain = Stain { char: 0, eaten: 0, rust: 0, rime: 0 }; }
/// What there is to see of how damp one is, 0 to 255 each: how far it is from rest to full and to dry, how frozen, and what it is
/// full of if that is not water. `Damp::seen` says it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Wet { pub wet: u8, pub dry: u8, pub cold: u8, pub of: Option<Stuff> }
/// All there is to see about one: `frail` as it counts down from 100, `raw` how much of its inside is open, 0 to 255.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct State { pub stain: Stain, pub frail: u8, pub raw: u8, pub damp: Wet }

/// How a stuff is made within a grain, for an eye that is nearer than a grain is wide.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lies {
    /// The same all through.
    #[default] Even,
    /// Threads, over and under one another.
    Threads,
    /// Rings round a heart, that run the length of it.
    Fibres,
    /// Layers, thin and flat, as the hammer drew them out.
    Drawn,
    /// A skin with creases in it.
    Creased,
}

const COAL: [f32; 3] = [22., 18., 17.];
const ASHES: [f32; 3] = [124., 116., 112.];
/// From its shadow to its light. Duller and darker than `palette::RUST`: beside a lamp that one glows like hot iron.
const RUSTS: [[f32; 3]; 3] = [[40., 25., 21.], [64., 43., 33.], [84., 58., 42.]];
const PALE: [f32; 3] = [190., 186., 200.];
const CRACK: [f32; 3] = [14., 11., 16.];
const RIME: [f32; 3] = [176., 226., 255.];
/// Ice in what was full when it froze, along the splits.
const GLAZE: [f32; 3] = [204., 238., 255.];

impl Stuff {
    /// The colour of a fresh break, where it is not simply a lighter one.
    const fn inside(self) -> Option<([u8; 3], u8)> {
        match self {
            // Marrow.
            Stuff::Bone => Some(([158, 74, 56], 4)),
            Stuff::Iron => Some(([222, 230, 238], 13)),
            Stuff::Flesh => Some(([196, 40, 46], 9)),
            Stuff::Wood => Some(([232, 192, 126], 0)),
            Stuff::Stone => Some(([192, 180, 160], 1)),
            Stuff::Brick => Some(([186, 108, 82], 0)),
            _ => None,
        }
    }
    /// By what it bears: what splits along its length has fibres, what rings was drawn out, and what gives and holds better when it is
    /// pulled than when it is pressed is made of threads.
    pub fn lies(self) -> Lies {
        let b = self.bears();
        match b.breaks {
            Breaks::Splinters => Lies::Fibres,
            Breaks::Rings => Lies::Drawn,
            Breaks::Gives if b.pulled > b.pressed => Lies::Threads,
            Breaks::Gives if self.goes().gives > 0. => Lies::Creased,
            _ => Lies::Even,
        }
    }
    pub fn looks(self) -> &'static Looks {
        static ALL: OnceLock<Vec<Looks>> = OnceLock::new();
        &ALL.get_or_init(|| Stuff::ALL.into_iter().map(|s| {
            let r = s.written();
            let of = |m: Meet| MEETINGS.iter().any(|k| k.0 == s && k.2 == m);
            let snaps = of(Meet::Temper);
            // Coal and limestone keep a fracture face even when their fragments can heap in a cell.
            let breaks = r.flow.is_none() || crate::bank::brittle(s);
            Looks {
                inside: s.inside(), snaps,
                // Warmth runs through a metal faster than it goes in.
                rusts: snaps && r.warmth.passes >= 1.,
                chars: r.tinder > 0. && breaks,
                eaten: MEETINGS.iter().find(|k| k.1 == s && k.2 == Meet::Eat).and_then(|k| k.0.written().flow).map(|f| f.rgb),
                breaks,
            }
        }).collect())[self as usize]
    }
}

/// The same for a grain every time, different for each, and in no rows: 0..1.
fn whim(i: usize) -> f32 { let h = (i as u32).wrapping_mul(0x9e37_79b1); let h = (h ^ h >> 15).wrapping_mul(0x85eb_ca6b); ((h ^ h >> 13) & 0xffff) as f32 / 65536. }
fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] { std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k) }
/// How far from the nearest of a net of crooked lines, 0 on one; they are some eight grains apart.
fn net(p: V) -> f32 {
    let a = (9.5 * (p.0 + 0.45 * p.2) + 1.9 * (5.3 * p.1 + 6.1 * p.2 + 0.7).sine()).sine().abs();
    let b = (8.6 * (p.2 - 0.5 * p.1) + 2.1 * (5.7 * p.0 + 3.1 * p.1 + 2.).sine()).sine().abs();
    a.smaller(b)
}
/// Blotches a few grains across, 0 to 1.
fn blot(p: V) -> f32 { 0.5 + 0.25 * ((11. * p.0 + 2. * (7. * p.2 + 4. * p.1).sine()).sine() + (13. * p.2 + 2.3 * (8. * p.1 + 6. * p.0 + 1.).sine()).sine()) }
/// Leaves a hand across, thicker here and there, and never in rows: 0 to 1.
fn leaf(at: V) -> f32 {
    let (x, y) = (at.0 + at.1 * 0.6, at.2);
    (((x * 8. + 2.6 * (y * 4.7 + 1.).sine()).sine() + 0.7 * (y * 11. + 2.2 * (x * 6.1).sine()).sine()) / 1.7).clamp(-1., 1.) * 0.5 + 0.5
}

/// The colour a grain of `s` is seen in, and its gloss, 0 to 15, if it is `rgb` by itself and all this is so. `at`: where it
/// is on its part; `i`: which one it is.
pub fn shown(s: Stuff, rgb: [u8; 3], is: &State, at: V, i: usize) -> ([u8; 3], u8) {
    let own = s.row().gloss;
    if *is == State::default() { return (rgb, own); }
    let (k, looks) = (is.stain, s.looks());
    let of = |v: u8| v as f32 / 255.;
    let was = rgb.map(|c| c as f32);
    // Its own light and dark still show in whatever is laid over it.
    let lit = (0.45 + 1.1 * (was[0] + was[1] + was[2]) / 765.).smaller(1.12);
    let dye = |c: [f32; 3]| c.map(|v| v * lit);
    let (mut c, mut gloss) = (was, own as f32);
    if is.raw > 0 && looks.breaks {
        // A break is not fresh for long: soot, rust and bile cover it like the rest.
        let raw = of(is.raw) * (1. - of(k.char.larger(k.eaten).larger(k.rust)) * 1.6).larger(0.);
        let (to, shine) = looks.inside.map_or((was.map(|v| v * 1.35 + 38.), own), |(c, g)| (dye(c.map(|v| v as f32)), g));
        c = mix(c, to, raw);
        gloss += (shine as f32 - gloss) * raw;
    }
    if k.rust > 0 && looks.rusts {
        // It starts in places, dark at the edge and light in the middle; bare iron is left between them, however long it goes on.
        let much = of(k.rust);
        let there = (blot(at) + 0.22 * (whim(i) - 0.5) - (1. - 0.7 * much)) * 6.6;
        if there > 0. { c = mix(c, RUSTS[(there as usize).min(2)].map(|v| v * (0.55 + 0.45 * lit)), 0.92); gloss = 0.; } else { c = mix(c, RUSTS[0], 0.25 * much); }
    }
    if k.eaten > 0 && let Some(by) = looks.eaten {
        // Pits, with what is left of what ate them round the rim.
        let much = of(k.eaten);
        let there = blot(at * 1.5) + 0.25 * (whim(i) - 0.5) - (1. - 0.75 * much);
        let by = by.map(|v| v as f32 * 0.85);
        c = if there > 0.12 { mix(c, CRACK, 0.88) } else if there > -0.06 { mix(c, dye(by), 0.8) } else { mix(c, by.map(|v| v * 0.4), 0.45 * much) };
        gloss *= 1. - 0.8 * much;
    }
    if is.damp.dry > 0 && looks.breaks && s.soaks().rest > 0. {
        // It goes grey and pale, and then it cracks.
        let much = of(is.damp.dry);
        let grey = 0.3 * c[0] + 0.5 * c[1] + 0.2 * c[2];
        c = mix(c, [grey * 1.3 + 40., grey * 1.24 + 34., grey * 1.12 + 26.], 0.72 * much);
        if much > 0.4 && net(at) < 0.075 * much { c = mix(c, CRACK, 0.6); }
        gloss *= 1. - much;
    }
    if is.damp.wet > 0 {
        // Dark and glossy. The edge of a wet place is ragged: some grains drink before others.
        let much = ((of(is.damp.wet) * 1.35 - 0.35 * whim(i)) * 1.2).clamp(0., 1.);
        c = c.map(|v| v * (1. - 0.5 * much));
        if let Some(f) = is.damp.of.and_then(|s| s.row().flow) { c = mix(c, dye(f.rgb.map(|v| v as f32)), 0.55 * much); }
        gloss = gloss.larger(12. * much);
    }
    if k.char > 0 {
        let much = of(k.char);
        c = mix(c, COAL, much);
        // Burnt through, it splits, and there is ash in the splits.
        if looks.chars && much > 0.45 && net(at * 1.2) < 0.17 { c = mix(c, ASHES, ((much - 0.45) * 2.4).smaller(0.8)); }
        gloss *= 1. - much;
    }
    if is.frail > 0 && looks.snaps {
        // The lines close as it recovers.
        let much = (is.frail as f32 / 100.).smaller(1.);
        c = if net(at) < 0.06 + 0.08 * much { CRACK } else { mix(c, dye(PALE), 0.35 + 0.3 * much) };
        gloss = gloss.smaller(2.);
    }
    if is.damp.cold > 0 || k.rime > 0 {
        // Frost over all of it, once, wherever it comes from; and what was wet is glazed, with white splits.
        let (cold, wet, edge) = (of(is.damp.cold), of(is.damp.wet), (leaf(at) * 2. - 1.).larger(0.));
        let thick = ((0.18 + 0.5 * edge + 0.22 * wet) * cold).larger((0.22 + 0.55 * edge) * of(k.rime));
        c = mix(c, RIME, thick);
        if wet > 0.3 && net(at) < 0.05 + 0.12 * wet { c = mix(c, GLAZE, 0.85 * cold); }
        gloss = gloss.larger(12. * thick).larger((5. + 8. * wet) * cold);
    }
    (c.map(|v| v.clamp(0., 255.) as u8), gloss.round().clamp(0., 15.) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: u8 = 255;
    fn states() -> [(&'static str, State); 10] {
        let s = |stain| State { stain, ..Default::default() };
        let d = |wet, dry, cold| State { damp: Wet { wet, dry, cold, of: None }, ..Default::default() };
        [("brittle", State { frail: 100, ..Default::default() }), ("frosted", s(Stain { rime: ALL, ..Stain::NONE })), ("burnt", s(Stain { char: 204, ..Stain::NONE })), ("eaten", s(Stain { eaten: 200, ..Stain::NONE })),
            ("rusted", s(Stain { rust: 200, ..Stain::NONE })), ("broken", State { raw: ALL, ..Default::default() }),
            ("soaked", d(248, 0, 0)), ("dry", d(0, 248, 0)), ("frozen", d(0, 0, 248)), ("frozen wet", d(248, 0, 248))]
    }
    fn can(s: Stuff, what: &str) -> bool { let l = s.looks(); match what { "brittle" => l.snaps, "burnt" => l.chars, "eaten" => l.eaten.is_some(), "rusted" => l.rusts, "broken" => l.breaks, "dry" => s.soaks().rest > 0. && l.breaks, _ => true } }
    /// A flat piece of it, as wide as a chest.
    fn piece(s: Stuff, rgb: [u8; 3], is: &State) -> Vec<[u8; 3]> { (0..256).map(|i| shown(s, rgb, is, V((i % 16) as f32 / 24., 0.1, (i / 16) as f32 / 24.), i).0).collect() }
    /// How far apart two pieces are, grain by grain, in all colours; and how much of that is light and dark, for whoever sees no more.
    fn apart(a: &[[u8; 3]], b: &[[u8; 3]]) -> (f32, f32) {
        let luma = |c: &[u8; 3]| 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
        let n = a.len() as f32;
        (a.iter().zip(b).map(|(a, b)| (0..3).map(|k| (a[k] as f32 - b[k] as f32).abs()).sum::<f32>()).sum::<f32>() / n, a.iter().zip(b).map(|(a, b)| (luma(a) - luma(b)).abs()).sum::<f32>() / n)
    }

    #[test]
    fn every_state_is_told_from_plain_and_from_the_others() {
        for (s, rgb) in [(Stuff::Iron, [104, 116, 129]), (Stuff::Iron, [60, 66, 80]), (Stuff::Stone, [99, 91, 94]), (Stuff::Wood, [110, 80, 57]), (Stuff::Bone, [187, 166, 127]), (Stuff::Flesh, [176, 109, 76]), (Stuff::Cloth, [92, 68, 61])] {
            let mut seen = vec![("plain", piece(s, rgb, &State::default()))];
            for (name, is) in states().iter().filter(|k| can(s, k.0)) {
                let now = piece(s, rgb, is);
                // Frost is frost, whether it lies on something or goes through it.
                for (other, was) in seen.iter().filter(|o| (o.0, name) != ("frosted", &"frozen")) {
                    let (all, light) = apart(&now, was);
                    assert!(all > 48. && light > 11., "{s:?} {rgb:?}: {name} and {other} are {all:.0} apart, {light:.0} of it in light");
                }
                seen.push((name, now));
            }
            assert!(seen.len() > 3, "{s:?}");
        }
    }
    #[test]
    fn a_stuff_without_a_line_of_its_own_has_a_look() {
        let mut n = 0;
        for s in Stuff::ALL.into_iter().filter(|s| s.inside().is_none() && s.looks().breaks) {
            let plain = piece(s, [90, 80, 100], &State::default());
            for (name, is) in states().iter().filter(|k| can(s, k.0)) { let d = apart(&piece(s, [90, 80, 100], is), &plain); assert!(d.0 > 48., "{s:?} {name} {d:?}"); }
            n += 1;
        }
        assert!(n > 3);
    }
    #[test]
    fn what_can_happen_to_a_stuff_is_in_its_row() {
        use Stuff::*;
        let list = |f: fn(&Looks) -> bool| Stuff::ALL.into_iter().filter(|s| f(s.looks())).collect::<Vec<_>>();
        assert_eq!(list(|l| l.rusts), [Iron]);
        assert_eq!(list(|l| l.snaps), [Iron, Stone, Lightstone, Brick, Lime, Flint, Sandstone, Slate, Granite, Fireglass]);
        assert_eq!(list(|l| l.eaten.is_some()), [Iron, Gold, Creeper, Fungus, Lime, Limestone]);
        assert_eq!(Limestone.looks().eaten, Some(Bile.written().flow.unwrap().rgb));
        assert!(Limestone.looks().breaks && Coal.looks().breaks);
        // Foul air burns and does not run, so by its row it chars as well; nothing is made of it.
        assert_eq!(list(|l| l.chars), [Bone, Flesh, Cloth, Wood, Creeper, Fungus, Leaf, Damp, Glimmer, Bark, Coal, Petal]);
        // And what cannot, does not show.
        for (name, is) in states() { if !can(Gold, name) && name != "burnt" { assert_eq!(shown(Gold, [200, 160, 60], &is, V(0.1, 0.1, 0.1), 5).0, [200, 160, 60], "{name}"); } }
    }
    #[test]
    fn what_a_stuff_is_made_of_is_in_what_it_bears() {
        use Stuff::*;
        let list = |l: Lies| Stuff::ALL.into_iter().filter(|s| s.lies() == l).collect::<Vec<_>>();
        assert_eq!(list(Lies::Fibres), [Wood, Bark]);
        assert_eq!(list(Lies::Drawn), [Iron, Gold, Wilful]);
        assert_eq!(list(Lies::Threads), [Cloth, Creeper, Leaf, Petal]);
        assert_eq!(list(Lies::Creased), [Flesh, Fungus]);
    }
    #[test]
    fn nothing_done_is_nothing_seen() { for s in Stuff::ALL { assert_eq!(shown(s, [1, 200, 77], &State::default(), V(0.3, 0.2, 0.1), 9), ([1, 200, 77], s.row().gloss)); } }
}
