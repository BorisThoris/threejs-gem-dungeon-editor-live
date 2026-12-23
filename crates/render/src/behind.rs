//! Light from the other side of a wall. Through one that is cracked it comes thin: how much, and in what colour, goes into the
//! alpha of that tile, where `broken` in `level.wgsl` puts it into the cracks. Through one that has come down it falls into the
//! dust beyond as a shaft. Asked every frame of the few walls near the eye; the tiles are sent when an answer changes.

use crate::{camera::Camera, fx::mark, gpu::Gpu, level::{Level, MAP, solid}, scene::{Glow, Scene}};
use gem_core::{World, map::{DoorKind, Floor}, nav::clear, tuning::building::{WALL_STANDS, WALL_THICK}};

/// Tiles from the eye to a crack that can still be made out, and to a shaft.
const SHOWS: f32 = 14.;
/// Light on the far face for each of the three strengths there are.
const ENOUGH: [f32; 3] = [0.12, 0.6, 1.7];
/// The most shafts drawn at once, how far one reaches, and how many lights there may be with what comes through cracks.
const SHAFTS: usize = 4;
const LONG: f32 = 3.5;
const LIGHTS: usize = 48;

/// A colour with some of the grey taken out and its strongest all there is, so that in four steps a flame stays orange and is not pink.
fn hue(rgb: [f32; 3]) -> [f32; 3] {
    let grey = 0.4 * rgb.iter().fold(f32::MAX, |a, b| a.min(*b)).max(0.);
    let top = rgb.iter().fold(1e-4f32, |a, b| a.max(b - grey));
    rgb.map(|c| ((c - grey) / top).max(0.))
}
/// A light and how much of it there is, 0 to 3, in a byte: two bits of that, and two of each colour's root.
fn packed(rgb: [f32; 3], much: u8) -> u8 { hue(rgb).iter().fold(much.min(3), |a, c| a << 2 | (c.sqrt() * 3.).round() as u8) }
/// The other way, as the shader has it.
fn colour(b: u8) -> [f32; 3] { [4, 2, 0].map(|k| ((b >> k & 3) as f32 / 3.).powi(2)) }

/// What the brightest light that reaches a point leaves there, and which it is. Not what the player holds: that is on this side.
fn brightest<'a>(f: &Floor, glows: &'a [Glow], x: f32, y: f32) -> Option<(f32, &'a Glow)> {
    let mut best: Option<(f32, &Glow)> = None;
    for g in glows.iter().filter(|g| g.color[3] >= 0.) {
        let k = ((g.at[0] - x).powi(2) + (g.at[1] - y).powi(2)) / (g.at[3] * g.at[3]);
        let much = g.color[0].max(g.color[1]).max(g.color[2]) * (1. - k).powi(2) / (1. + 2.5 * k);
        if k < 1. && best.is_none_or(|b| much > b.0) && clear(f, x, y, g.at[0], g.at[1], true) { best = Some((much, g)); }
    }
    best
}

/// A tile of thin wall: where light from beyond it would have to be, just off its far face, and which way that is from the eye.
fn beyond(f: &Floor, thin: &dyn Fn(i32, i32) -> bool, (x, y): (i32, i32), eye: (f32, f32)) -> Option<((f32, f32), (i32, i32))> {
    [(1, 0), (0, 1)].into_iter().find_map(|d| {
        let run = |s: i32| (1..=WALL_THICK).map(|k| (x + d.0 * s * k, y + d.1 * s * k)).find(|p| !thin(p.0, p.1)).filter(|p| !solid(f, p.0, p.1));
        let (a, b) = (run(-1)?, run(1)?);
        let near = (eye.0 - x as f32 - 0.5) * d.0 as f32 + (eye.1 - y as f32 - 0.5) * d.1 as f32;
        let (p, s) = if near < 0. { (b, 1) } else { (a, -1) };
        let d = (d.0 * s, d.1 * s);
        Some(((p.0 as f32 + 0.5 - 0.35 * d.0 as f32, p.1 as f32 + 0.5 - 0.35 * d.1 as f32), d))
    })
}

/// Light in one tile of wall: which tile of the map, its byte, how worn the wall is, and which way is through.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slit { at: usize, byte: u8, worn: f32, way: (i32, i32) }

#[derive(Default)]
pub struct Behind { slits: Vec<Slit>, was: Vec<Slit> }
impl Behind {
    /// After the scene has its lights and before they are sent.
    pub fn frame(&mut self, gpu: &Gpu, world: Option<&World>, cam: &Camera, level: &mut Level, scene: &mut Scene) {
        // Where heights are written wide, that byte is what rays go by.
        let Some(w) = world.filter(|_| level.highs.is_empty()) else { self.slits.clear(); self.was.clear(); return };
        if self.follow(w, (cam.eye[0], cam.eye[1]), &scene.glows, level) { gpu.send_tiles(&level.texels); }
        shafts(w, cam, level, scene);
        // Where much of the wall is gone, a little of it falls on the floor in front.
        for s in self.slits.iter().filter(|s| s.byte >> 6 > 1 && s.worn > 0.3) {
            let (x, y) = ((s.at % MAP) as f32 + 0.5 - 0.75 * s.way.0 as f32, (s.at / MAP) as f32 + 0.5 - 0.75 * s.way.1 as f32);
            let (at, r, k) = ([x, y, level.ground_at(x, y) + 1.], 1.9, 0.35 * s.worn * (s.byte >> 6) as f32);
            if let (true, Some(cover)) = (scene.glows.len() < LIGHTS, cam.cover(at, r)) { let c = colour(s.byte); scene.glows.push(Glow { at: [at[0], at[1], at[2], r], color: [c[0] * k, c[1] * k, c[2] * k, 0.1], cover }); }
        }
    }

    /// Writes what comes through into the level's tiles. Returns whether they have to be sent.
    fn follow(&mut self, w: &World, eye: (f32, f32), glows: &[Glow], level: &mut Level) -> bool {
        let (f, b) = (&w.floor, &w.building);
        std::mem::swap(&mut self.slits, &mut self.was);
        self.slits.clear();
        // Under a sky that byte is the height of the roof.
        if f.is_land() { return false; }
        let near = |x: i32, y: i32| (x as f32 + 0.5 - eye.0).hypot(y as f32 + 0.5 - eye.1) < SHOWS;
        let mut look = |x: i32, y: i32, worn: f32, thin: &dyn Fn(i32, i32) -> bool| {
            let Some(((fx, fy), way)) = beyond(f, thin, (x, y), eye) else { return };
            let Some((much, g)) = brightest(f, glows, fx, fy) else { return };
            let (at, much) = (y as usize * MAP + x as usize, much * (0.2 + 0.8 * worn));
            // Flames waver: what has shown goes on showing until there is a good deal less of it.
            let had = self.was.iter().find(|s| s.at == at).map_or(0, |s| s.byte >> 6);
            let k = (1..=3u8).rev().find(|k| much > ENOUGH[*k as usize - 1] * if had >= *k { 0.6 } else { 1. }).unwrap_or(0);
            if k > 0 { self.slits.push(Slit { at, byte: packed([g.color[0], g.color[1], g.color[2]], k), worn, way }); }
        };
        for k in b.weak.iter().filter(|k| near(k.x, k.y)) { look(k.x, k.y, (1. - k.left / WALL_STANDS).clamp(0., 1.), &|x, y| b.weak_at(x, y).is_some()); }
        // A hidden room gives nothing away, unless it has been found or its wall been struck.
        for d in f.doors.iter().filter(|d| d.kind == DoorKind::Crack && d.open == 0. && near(d.x, d.y)) {
            let tiles = d.tiles();
            let known = d.seen || b.marked.iter().any(|m| !m.chips.is_empty() && tiles.clone().any(|t| t == (m.x, m.y)));
            if known && !w.door_overgrown(d) { for (x, y) in tiles.clone() { look(x, y, 0., &|x, y| tiles.clone().any(|t| t == (x, y))); } }
        }
        let mut moved = false;
        for s in &self.was { if level.texels[s.at][0] >= 128 && level.texels[s.at][3] != 0 && self.slits.iter().all(|n| n.at != s.at) { level.texels[s.at][3] = 0; moved = true; } }
        for s in &self.slits { let t = &mut level.texels[s.at]; if t[0] >= 128 && t[3] != s.byte { t[3] = s.byte; moved = true; } }
        moved
    }
}

/// Light that falls through where a wall was, into the dust on the other side.
fn shafts(w: &World, cam: &Camera, level: &Level, scene: &mut Scene) {
    let f = &w.floor;
    if f.opened.is_empty() { return; }
    let dust = scene.hand_color[1][3];
    let gap = |x: i32, y: i32| f.opened.contains(&((y * f.w + x) as usize));
    let mut n = 0;
    for (k, i) in f.opened.iter().enumerate() {
        let (x, y) = (*i as i32 % f.w, *i as i32 / f.w);
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let g = level.ground_at(cx, cy);
        if n >= SHAFTS { return; }
        if solid(f, x, y) || f.opened[..k].contains(i) || (cx - cam.eye[0]).hypot(cy - cam.eye[1]) > SHOWS || !cam.sees([cx, cy, g + 1.2], LONG) { continue; }
        let Some((much, l)) = brightest(f, &scene.glows, cx, cy) else { continue };
        let (dx, dy) = (cx - l.at[0], cy - l.at[1]);
        let (far, long) = (dx.hypot(dy), LONG.min(l.at[3] - dx.hypot(dy)));
        let out = if dx.abs() > dy.abs() { (dx.signum() as i32, 0) } else { (0, dy.signum() as i32) };
        // Out of the last of the stones, and from far enough off to be a shaft at all.
        if far < 0.9 || long < 0.8 || much < 0.1 || gap(x + out.0, y + out.1) || solid(f, x + out.0, y + out.1) { continue; }
        let (mid, half) = (far + 0.5 + long * 0.5, 0.5 * dx.abs().max(dy.abs()) / far);
        let top = l.color[0].max(l.color[1]).max(l.color[2]);
        let rgb = [0, 1, 2].map(|k| ((l.color[k] / top).max(0.).powf(1. / 2.2) * 255.) as u8);
        let wide = (long * 0.5).hypot(half * (far + long) / far).hypot(1.5);
        scene.marks.push(mark(11, [l.at[0] + dx / far * mid, l.at[1] + dy / far * mid, l.at[2]], [wide; 2], [dy.atan2(dx), far, long, half], rgb, 0.5 * much.min(3.) * dust, 1., 0));
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{building::{Chip, Marked, Weak}, map::Tile};

    const FIRE: [f32; 4] = [5., 2.1, 0.55, 0.2];
    fn lamp(x: f32, y: f32, color: [f32; 4]) -> Glow { Glow { at: [x, y, 1., 6.], color, cover: [0.; 4] } }
    /// The lab with a wall across it: at x 9, from one side to the other, whole but for what the test makes of it.
    fn parted() -> (World, Level) {
        let mut w = World::lab(5);
        w.floor.things.clear();
        for y in 0..w.floor.h { let i = w.floor.idx(9.5, y as f32 + 0.5); if w.floor.tiles[i].open() { w.floor.tiles[i] = Tile::Wall; w.floor.flags[i] = 3; } }
        assert!(!clear(&w.floor, 7.5, 7.5, 11.5, 7.5, false) && w.floor.tile(8.5, 7.5).open() && w.floor.tile(10.5, 7.5).open());
        let mut l = Level::default();
        l.build(&w.floor);
        l.update(&w.floor);
        (w, l)
    }
    const AT: usize = 7 * MAP + 9;

    #[test]
    fn a_byte_says_how_much_and_what_colour() {
        for much in 1..=3 { for c in [[5., 2.1, 0.55], [1.1, 4.25, 4.75], [1.4, 4.5, 3.6], [1., 1., 1.], [0., 0., 2.]] {
            let b = packed(c, much);
            assert_eq!(b >> 6, much);
            // The root is right to half a step of three.
            for (had, was) in colour(b).iter().zip(hue(c)) { assert!((had.sqrt() - was.sqrt()).abs() < 0.17, "{c:?} {:?}", colour(b)); }
        } }
        assert_eq!(packed([0.; 3], 0), 0);
        assert_eq!(colour(packed([1.; 3], 3)), [1.; 3]);
        // Firelight with something pale in it.
        let c = colour(packed([1., 0.52, 0.27], 2));
        assert!(c[1] > c[2] + 0.2, "{c:?}");
    }

    #[test]
    fn light_comes_through_a_cracked_wall_and_never_through_a_whole_one() {
        let (mut w, mut l) = parted();
        let (mut b, near, far) = (Behind::default(), (7.5, 7.5), [lamp(11.5, 7.5, FIRE)]);
        let whole = l.texels.clone();
        assert!(!b.follow(&w, near, &far, &mut l) && l.texels == whole, "a sound wall");
        w.building.weak.push(Weak { x: 9, y: 7, room: 0, ground: 0., left: WALL_STANDS });
        assert!(b.follow(&w, near, &far, &mut l) && !b.follow(&w, near, &far, &mut l), "sent once");
        let little = l.texels[AT][3] >> 6;
        assert!(little > 0 && l.texels[AT][1] == 0 && l.texels.iter().zip(&whole).filter(|(a, b)| a != b).count() == 1);
        w.building.weak[0].left = 1.;
        b.follow(&w, near, &far, &mut l);
        assert!(l.texels[AT][3] >> 6 > little, "more, the more is gone");
        // From where the light is, there is none behind it; nor does the lamp in the hand count, or one out of reach.
        assert!(b.follow(&w, (11.5, 7.5), &far, &mut l) && l.texels[AT][3] == 0);
        assert!(!b.follow(&w, near, &[lamp(11.5, 7.5, [6.5, 4., 2., -0.1]), lamp(17.5, 7.5, FIRE)], &mut l));
        // The tiles are drawn afresh when a door moves: it has to be there again.
        b.follow(&w, near, &far, &mut l);
        l.texels[AT][3] = 0;
        assert!(b.follow(&w, near, &far, &mut l) && l.texels[AT][3] > 0);
    }

    #[test]
    fn a_hidden_room_gives_nothing_away() {
        let (mut w, mut l) = parted();
        let i = w.floor.idx(9.5, 7.5);
        let mut d = (1..60).find_map(|s| World::new(s, gem_core::data::Delver::ALL[0]).floor.doors.iter().find(|d| d.kind == DoorKind::Crack).cloned()).expect("some floor hides a room");
        (d.x, d.y, d.across, d.open, d.seen) = (9, 7, true, 0., false);
        w.floor.doors = vec![d];
        (w.floor.tiles[i], w.floor.door_at[i]) = (Tile::Floor, 0);
        let (mut b, near, far) = (Behind::default(), (7.5, 7.5), [lamp(11.5, 7.5, FIRE)]);
        assert!(!b.follow(&w, near, &far, &mut l) && l.texels[AT][3] == 0, "nobody has found it");
        w.building.marked.push(Marked { x: 9, y: 7, chips: vec![Chip { side: 2, along: 0.5, h: 1., r: 0.1 }] });
        assert!(b.follow(&w, near, &far, &mut l) && l.texels[AT][3] > 0, "struck");
        w.building.marked.clear();
        assert!(b.follow(&w, near, &far, &mut l) && l.texels[AT][3] == 0);
        w.floor.doors[0].seen = true;
        assert!(b.follow(&w, near, &far, &mut l) && l.texels[AT][3] > 0, "found");
    }
}
