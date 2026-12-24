//! A creature or a dab of stuff as a little picture, plotted from the blueprint itself: whoever has one has a portrait.

use gem_core::ether::figure;
use gem_core::map::MobKind;
use gem_core::tries::{MOBS, listed};
use gem_matter::{Act, Figure, Stuff, plan, pose, yaw};
use std::sync::OnceLock;

/// How many pixels a portrait has, across and down.
pub const W: usize = 48;
pub const H: usize = 60;
/// A run of one colour: where it starts, how long it is, and the colour.
pub type Run = (u8, u8, u8, [u8; 3]);

/// It stands turned a little aside, lit from over the shoulder. Drawn once and kept.
pub fn portrait(k: MobKind) -> &'static [Run] {
    static ALL: [OnceLock<Vec<Run>>; MOBS.len()] = [const { OnceLock::new() }; MOBS.len()];
    ALL[listed(k)].get_or_init(|| plot(figure(k)))
}
fn plot(f: Figure) -> Vec<Run> {
    let p = plan(f);
    let mut parts = vec![];
    pose(f, Act::Idle, 0., &mut parts);
    let turn = yaw(-0.55);
    // Across, up, and towards whoever looks; and how the light falls on it.
    let dots: Vec<(f32, f32, f32, f32, [u8; 3])> = p.slots.iter().map(|s| {
        let q = &parts[s.part as usize];
        let (at, n) = (turn.go(q.put(s.at)), turn.go(q.turn.go(s.normal)));
        (at.1, at.2, at.0, 0.62 + 0.5 * (n.0 * 0.55 + n.2 * 0.6 + n.1 * 0.3).max(0.) + s.glow as f32 / 400., s.rgb)
    }).collect();
    let span = |of: fn(&(f32, f32, f32, f32, [u8; 3])) -> f32| dots.iter().map(of).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
    let ((x0, x1), (y0, y1)) = (span(|d| d.0), span(|d| d.1));
    let scale = ((W - 2) as f32 / (x1 - x0 + p.grain)).min((H - 2) as f32 / (y1 - y0 + p.grain)).min(1.4 / p.grain);
    let mut px = vec![(f32::MIN, [0u8; 3]); W * H];
    // A grain covers what it covers, so that nothing shows through between two of them.
    let wide = (p.grain * scale).ceil().max(1.) as i32;
    for (x, y, near, light, rgb) in dots {
        let (cx, cy) = (W as f32 / 2. + (x - (x0 + x1) / 2.) * scale, (H - 1) as f32 - (y - y0) * scale);
        for j in 0..wide { for i in 0..wide {
            let (a, b) = (cx as i32 + i - wide / 2, cy as i32 - j);
            if a < 0 || b < 0 || a >= W as i32 || b >= H as i32 { continue; }
            let o = &mut px[b as usize * W + a as usize];
            // A few shades are enough at this size, and make longer runs.
            if near > o.0 { *o = (near, rgb.map(|c| ((c as f32 * light * 1.15) as i32).min(255) as u8 & 0xf0 | 8)); }
        } }
    }
    let mut out: Vec<Run> = vec![];
    for y in 0..H { for x in 0..W {
        let (near, c) = px[y * W + x];
        if near == f32::MIN { continue; }
        match out.last_mut() { Some(r) if r.1 as usize == y && (r.0 + r.2) as usize == x && r.3 == c => r.2 += 1, _ => out.push((x as u8, y as u8, 1, c)) }
    } }
    out
}

/// What a stuff looks like: its colour where it lies or grows, or else where it is part of somebody.
pub fn colour(s: Stuff) -> [u8; 3] {
    static ALL: [OnceLock<[u8; 3]>; Stuff::ALL.len()] = [const { OnceLock::new() }; Stuff::ALL.len()];
    *ALL[s as usize].get_or_init(|| {
        if let Some(c) = s.row().flow.map(|f| f.rgb).or(s.row().grows.map(|g| g.rgb)) { return c; }
        // Everybody counts for one, however big: the Warden's is not the colour of all iron.
        let (mut sum, mut n) = ([0f32; 3], 0f32);
        for f in Figure::ALL {
            let (mut own, mut k) = ([0u32; 3], 0);
            for p in plan(*f).slots.iter().filter(|p| p.stuff == s) { for i in 0..3 { own[i] += p.rgb[i] as u32; } k += 1; }
            if k > 0 { for i in 0..3 { sum[i] += own[i] as f32 / k as f32; } n += 1.; }
        }
        if n == 0. { [150; 3] } else { sum.map(|c| (c / n) as u8) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_picture_and_no_two_the_same() {
        for (i, k) in MOBS.into_iter().enumerate() {
            let p = portrait(k);
            let n: usize = p.iter().map(|r| r.2 as usize).sum();
            assert!(n > 60 && p.len() < 1600, "{k:?}: {n} pixels in {} runs", p.len());
            assert!(p.iter().all(|r| (r.0 + r.2) as usize <= W && (r.1 as usize) < H));
            // Whoever still goes about in the body of another looks like it.
            for o in MOBS[..i].iter().filter(|o| plan(figure(**o)).slots != plan(figure(k)).slots) { assert_ne!(p, portrait(*o), "{k:?} {o:?}"); }
        }
    }
}
