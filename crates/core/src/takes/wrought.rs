//! Weapons that were put together (`gem_matter::wrought`) and not left by anybody. What one of them is good for is `Piece::of` its
//! body, as for whatever else lies about.

use super::{Piece, Wear, lying};
use crate::ether::Body;
use crate::map::Biome;
use crate::place::Purpose;
use crate::rng::Rng;
use crate::state::World;
use crate::tuning::FLOORS;
use crate::tuning::takes::*;
use gem_matter::arms::Force;
use gem_matter::bank::fibrous;
use gem_matter::wrought::{LONG, Recipe, Side, Top};
use gem_matter::{Act, Figure, NONE, R, Stuff, V, plan, pose};

/// What there always is to make one of: an axe, with nothing about it to go wrong.
const PLAIN: Recipe = Recipe { haft: Stuff::Wood, long: 3, top: None, front: Some((Side::Bit, Stuff::Iron)), back: None, pommel: None };

/// What whoever put one together there had to hand for its heads. What there is more of stands there twice.
fn to_hand(of: Biome) -> [Stuff; 3] {
    use Stuff::{Bone, Brick, Iron, Stone};
    match of {
        Biome::Timber => [Iron, Iron, Bone],
        Biome::Stone => [Stone, Stone, Iron],
        Biome::Moss => [Stone, Bone, Iron],
        Biome::Cistern => [Stone, Brick, Iron],
        Biome::Ember => [Brick, Iron, Iron],
        Biome::Bone => [Bone, Bone, Iron],
    }
}

/// What lies on that floor in a place of that kind. The dice are its own. What is no use is thought of anew, and only so often.
pub fn roll(seed: u32, depth: u32, of: Biome) -> Recipe {
    let mut r = Rng::named(seed, &format!("wrought{depth}"));
    let heads = to_hand(of);
    (0..TRIES).map(|_| Recipe {
        haft: Stuff::Wood, long: r.int(0, LONG.len() as i32 - 1) as usize,
        top: head(&mut r, TOPPED, &Top::ALL, &heads), front: head(&mut r, FRONTED, &Side::ALL, &heads), back: head(&mut r, BACKED, &Side::ALL, &heads),
        pommel: r.chance(KNOBBED).then_some(Stuff::Iron),
    }).find(fit).unwrap_or(PLAIN)
}
/// The dice fall alike whether there is a head there or not.
fn head<T: Copy>(r: &mut Rng, often: f32, kinds: &[T], of: &[Stuff]) -> Option<(T, Stuff)> {
    let (there, kind, stuff) = (r.chance(often), *r.pick(kinds), *r.pick(of));
    there.then_some((kind, stuff))
}

/// Whether it is fit to use: all of it hangs together, it is held by its haft with the heads away from the hand, it does some harm,
/// and it can be swung.
pub fn fit(r: &Recipe) -> bool {
    let b = body(r);
    if !whole(&b) { return false; }
    let Some(p) = Piece::of(Figure::Wrought, b) else { return false };
    let mut parts = vec![];
    pose(Figure::Wrought, Act::Idle, 0., &mut parts);
    // The haft goes down from the seat of the heads.
    p.grip.1.2.dot(parts[0].turn.2) < 0. && p.is.damage >= HARMS && p.swings <= HEAVIEST
}
/// Whether every grain that is there hangs on every other.
fn whole(b: &Body) -> bool {
    let near = &plan(Figure::Wrought).near;
    let mut left: Vec<bool> = b.skin.iter().map(|s| s.held).collect();
    let Some(first) = left.iter().position(|h| *h) else { return false };
    left[first] = false;
    let mut todo = vec![first];
    while let Some(i) = todo.pop() { for j in near[i] { if j != NONE && std::mem::take(&mut left[j as usize]) { todo.push(j as usize); } } }
    !left.contains(&true)
}

/// What its heads are made of, if that is not iron, and what each shape is called then.
const MADE_OF: [Stuff; 3] = [Stuff::Stone, Stuff::Bone, Stuff::Brick];
const CALLED: [(&str, [&str; 3]); 5] = [
    ("An axe", ["A stone axe", "A bone axe", "A brick axe"]),
    ("A maul", ["A stone maul", "A bone maul", "A brick maul"]),
    ("A pick", ["A stone pick", "A bone pick", "A brick pick"]),
    ("A spear", ["A stone spear", "A bone spear", "A brick spear"]),
    ("A bill", ["A stone bill", "A bone bill", "A brick bill"]),
];
/// Its name by its shape and by what there is most of in its heads, and what it does best. What is too broken to have a shape keeps
/// the words of whatever else is.
pub(super) fn called((name, blurb): (&'static str, &'static str), k: Force, stuffs: impl Iterator<Item = Stuff>) -> (&'static str, &'static str) {
    let Some((_, names)) = CALLED.iter().find(|c| c.0 == name) else { return (name, blurb) };
    let mut n = [0u32; Stuff::ALL.len()];
    for s in stuffs.filter(|s| !fibrous(*s)) { n[s as usize] += 1; }
    let most = n.iter().copied().max().unwrap_or(0);
    let name = MADE_OF.iter().position(|s| most > 0 && n[*s as usize] == most).map_or(name, |i| names[i]);
    let best = if k.point >= k.edge && k.point >= k.blunt { "Somebody put it together. It goes in deep where it lands." }
        else if k.edge >= k.blunt { "Somebody put it together. What it does best is cut." }
        else { "Somebody put it together. It does not cut, and plate feels it." };
    (name, best)
}

/// Its body: what the recipe names is there, and of its stuff.
pub fn body(r: &Recipe) -> Body {
    let mut b = Body::of(Figure::Wrought, true, 0);
    for (i, slot) in plan(Figure::Wrought).slots.iter().enumerate() {
        let Some(stuff) = r.holds(slot) else { b.drop(slot, i); continue };
        if stuff == slot.stuff { continue; }
        // It keeps some of the light and shade of the iron that was drawn there.
        let rgb = stuff.rgb().map_or(slot.rgb, |c| [0, 1, 2].map(|k| ((slot.rgb[k] as u16 + c[k] as u16 * 2) / 3) as u8));
        b.becomes(i, stuff, rgb);
    }
    b
}

impl World {
    /// Now and then somebody left one on a floor, made of what there is where it lies. Never more than one, and none in the lab or in a
    /// place of a single room: whoever sets something up there has only what they put there.
    pub(crate) fn wrought_lays(&mut self) {
        let f = &self.floor;
        if !(1..=FLOORS).contains(&self.depth) || f.is_land() || self.sim.lab || f.rooms.len() < 2 { return; }
        let mut r = Rng::named(f.seed, &format!("wrought lies{}", f.depth));
        if !r.chance(WROUGHT_ON) { return; }
        let spots: Vec<(i32, i32)> = (0..f.tiles.len()).filter(|i| f.room_at[*i] >= 0).map(|i| (i as i32 % f.w, i as i32 / f.w)).filter(|p| self.pick_fits(p.0, p.1)).collect();
        if spots.is_empty() { return; }
        let (x, y) = *r.pick(&spots);
        let room = f.room_at[(y * f.w + x) as usize] as usize;
        // Whoever digs has stone to hand, whatever the walls are built of.
        let of = if f.site(room).purpose == Purpose::Mine { Biome::Stone } else { f.rooms[room].biome };
        let made = roll(f.seed, f.depth, of);
        self.lies_wrought(&made, x as f32 + 0.5, y as f32 + 0.5);
    }
    /// For the lab: one of them there.
    pub fn lab_wrought(&mut self, r: &Recipe, x: f32, y: f32) -> Option<u32> { self.lies_wrought(r, x, y) }
    /// Lays one there, and says which it is; None if it is too little for a hand to hold.
    fn lies_wrought(&mut self, r: &Recipe, x: f32, y: f32) -> Option<u32> {
        let p = Piece::of(Figure::Wrought, body(r))?;
        let parts = lying(p.figure, p.grip, R(V(1., 0., 0.), V(0., 0., 1.), V(0., -1., 0.)));
        self.falls(p.figure, p.body, &parts, V(x, y, LAYS_FROM), Some(Wear { laid: true, ..Default::default() }));
        self.lost.last().map(|l| l.id)
    }
}
