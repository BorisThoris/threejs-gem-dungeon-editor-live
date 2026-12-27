//! Letters on the room's own wall. Each stroke is lime on a solid face, lit by the room.
use crate::grains::{Dot, LIVE, dot};
use gem_core::{World, map::{Floor, Thing}, places::Which, scrawl::Clue};
use gem_matter::{GRAIN, Stuff, V};
use gem_ui::strokes;

#[derive(Default)]
pub(crate) struct Writing(Vec<(usize, Inscription)>);
#[derive(Default)]
struct Inscription {
    clue: Clue, words: String, grains: Vec<Dot>,
    at: Option<(Which, [f32; 4], u32, usize)>,
}

impl Writing {
    pub fn show(&mut self, f: &Floor, w: Option<&World>, i: usize, g: f32, eye: [f32; 3], out: &mut Vec<Dot>) {
        let t = &f.things[i];
        let (a, b) = t.out();
        if t.gone || (eye[0] - t.x) * a + (eye[1] - t.y) * b <= 0. { return; }
        let k = self.0.iter().position(|q| q.0 == i).unwrap_or_else(|| {
            self.0.push((i, Inscription::default()));
            self.0.len() - 1
        });
        let s = &mut self.0[k].1;
        // A floor preview has no reader or room inventory. Keep the line the floor rolled.
        let words = match w {
            Some(w) => s.clue.words(w, i),
            None => gem_core::data::WRITINGS[t.n.max(0) as usize % gem_core::data::WRITINGS.len()],
        };
        let at = (f.which(), [t.x, t.y, g, t.face], f.walls.rev, f.opened.len());
        if s.at != Some(at) || s.words != words {
            s.words.clear();
            s.words.push_str(words);
            s.at = Some(at);
            s.grains.clear();
            write(f, t, g, words, &mut s.grains);
        }
        // Preserve the clue when a dense spray has already filled the grain buffer.
        out.truncate(LIVE.saturating_sub(s.grains.len()));
        out.extend_from_slice(&s.grains);
    }
}

/// Keep words together. Fit the full line to a single wall tile where an end is open.
fn write(f: &Floor, t: &Thing, g: f32, words: &str, out: &mut Vec<Dot>) {
    let (a, b) = t.out();
    let normal = V(a, b, 0.);
    let right = V(b, -a, 0.);
    let mid = V(t.x, t.y, g + 1.3);
    let whole = [-0.65, 0.65].into_iter().all(|d| {
        let p = mid + right * d - normal * GRAIN;
        !f.tile(p.0, p.1).open()
    });
    let width: f32 = if whole { 1.3 } else { 0.94 };
    let space = strokes(' ').0;
    let mut rows = vec![0usize];
    let mut marks = vec![];
    for word in words.split_whitespace() {
        let len = word.chars().map(|c| strokes(c).0).sum::<usize>();
        if rows.last().is_some_and(|x| *x > 0 && *x + space + len > 100) { rows.push(0); }
        let y = (rows.len() - 1) * 11;
        let x = rows.last_mut().unwrap();
        if *x > 0 { *x += space; }
        for c in word.chars() {
            let (step, parts) = strokes(c);
            marks.extend(parts.iter().map(|&(u, v)| (*x + u as usize, y + v as usize)));
            *x += step;
        }
    }
    let h = rows.len() * 11 - 2;
    let pitch = (width / *rows.iter().max().unwrap() as f32).min(0.72 / h as f32).min(0.022);
    for (x, y) in marks {
        let across = x as f32 + 0.5 - rows[y / 11] as f32 * 0.5;
        let p = mid + right * (across * pitch) + V(0., 0., (h as f32 * 0.5 - y as f32 - 0.5) * pitch);
        let back = p - normal * GRAIN;
        let tile = (back.0.floor() as i32, back.1.floor() as i32);
        if let Some(wall) = crate::masonry::bitten(f, tile.0, tile.1) {
            let grain = [back.0, back.1, back.2].map(|v| (v / GRAIN).floor() as i16);
            if !f.walls.left(wall).any(|s| (0..3).all(|k| (s.from[k]..s.to[k]).contains(&grain[k]))) { continue; }
        } else if f.tile(back.0, back.1).open() { continue; }
        let of = f.shows_at(p.0, p.1, p.2, (a as i32, b as i32));
        // A thin wash lets a little of the underlying material show through.
        let base = gem_core::flakes::colour(of);
        let rgb = std::array::from_fn(|i| (([248u16, 240, 210][i] * 4 + base[i] as u16) / 5) as u8);
        out.push(dot(p + normal * 0.015, pitch * 0.85, ((x + 3 * y) % 4) as u32, rgb, 0, normal, 0, Stuff::Lime.row().gloss));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::map::{Biome, ThingKind};

    fn wall(look: Biome) -> (World, usize) {
        let mut w = World::lab_walls(5, look, 1);
        let t = w.floor.add_thing(ThingKind::Writing, 6.98, 8.5, 0);
        t.face = std::f32::consts::PI;
        let i = t.id;
        (w, i)
    }

    fn ink(s: &mut Writing, w: &World, i: usize, front: bool) -> Vec<u8> {
        let t = &w.floor.things[i];
        let (x, y) = t.out();
        let k = if front { 1. } else { -1. };
        let mut out = vec![];
        s.show(&w.floor, Some(w), i, 0., [t.x + x*k, t.y + y*k, 1.3], &mut out);
        bytemuck::cast_slice(&out).to_vec()
    }

    #[test]
    fn each_room_shows_its_own_words_without_reading_them_for_the_player() {
        let mut seen = 0;
        for seed in 0..8 {
            let mut w = World::lab_on(Floor::generate(seed, 2, Default::default()));
            let mut s = Writing::default();
            for i in 0..w.floor.things.len() {
                if w.floor.things[i].kind != ThingKind::Writing { continue; }
                let before = w.home.read.clone();
                let words = w.scrawl(i);
                let dots = ink(&mut s, &w, i, true);
                assert_eq!(s.0.last().unwrap().1.words, words);
                let n: usize = words.chars().map(|c| strokes(c).1.len()).sum();
                assert!(n > 0);
                assert_eq!(dots.len(), n * size_of::<Dot>(), "seed {seed}, {words}");
                assert!(ink(&mut s, &w, i, false).is_empty());
                assert_eq!(ink(&mut s, &w, i, true), dots);
                assert_eq!(w.home.read, before);
                w.lab_use(i);
                assert!(w.notice.contains(&words));
                assert_eq!(ink(&mut s, &w, i, true), dots);
                w.floor.things[i].gone = true;
                assert!(ink(&mut s, &w, i, true).is_empty());
                seen += 1;
            }
        }
        assert!(seen > 1);
    }

    #[test]
    fn lime_has_the_colour_of_its_backing_and_does_not_float_in_a_hole() {
        let (mut w, i) = wall(Biome::Stone);
        let (wood, j) = wall(Biome::Timber);
        let mut s = Writing::default();
        let before = ink(&mut s, &w, i, true);
        let mut other = vec![];
        write(&wood.floor, &wood.floor.things[j], 0., &w.scrawl(i), &mut other);
        assert_eq!(before.len(), other.len() * size_of::<Dot>());
        assert_ne!(&before[..], bytemuck::cast_slice::<Dot, u8>(&other));
        let mut full = vec![Dot::default(); LIVE];
        s.show(&w.floor, Some(&w), i, 0., [5., 8.5, 1.3], &mut full);
        assert_eq!(full.len(), LIVE);
        assert!(bytemuck::cast_slice::<Dot, u8>(&full).ends_with(&before));
        assert!(!before.is_empty());
        // Remove the stones behind the letters, keeping the same clue and cache.
        for y in 7..=9 { w.lab_blocks_out(7, y, 0., 2.5); }
        for _ in 0..10 { w.step(&Default::default()); }
        assert!(ink(&mut s, &w, i, true).is_empty());
    }
}
