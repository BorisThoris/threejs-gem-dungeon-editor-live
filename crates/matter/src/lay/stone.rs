//! The wall of dressed stone. The piers are laid first, of tall stones that are long and short by turns; the courses run up to
//! them and are bonded: a stone is one to three times as long as it is high, and no upright joint stands close over another.
//! A joint lies on every border of a course. Along a course a block that falls may break a stone, and what shows is broken stone.

use crate::same::Alike;
use super::*;

/// From one pier to the next, in grains.
const BAY: i32 = 96;
/// Where a pier begins in its bay, how wide its short stones are, and how much further its long ones reach on either side.
const PIER: (i32, i32, i32) = (24, 24, 5);
/// How many courses a storey has, from its foot to its string course. A page holds two: the ground of the yard is one storey up,
/// and a high hall shows the head of the second.
const STOREY: i32 = 6;

/// Which course of its storey a course is, and whether that is the upper one. What is over and under both counts as it lies.
fn storey(c: i32) -> (i32, bool) {
    let c = c.rem_euclid(ROUND / BLOCK);
    if (BAND + 1..=BAND + STOREY).contains(&c) { (c - STOREY, true) } else { (c, false) }
}

/// The stone at a place: which one, where in it from its lower left, how big it is.
#[derive(Clone, Copy)]
pub(super) struct Block { pub stone: u16, pub x: i32, pub y: i32, pub wide: i32, pub tall: i32, pub pier: bool }

/// How far the pier's stones reach out over the courses beside them: they are two courses high.
fn reach(c: i32) -> i32 { if (c - 1).div_euclid(2) & 1 == 0 { PIER.2 } else { 0 } }

/// Where the stones between the piers begin, course by course and bay by bay, the last number being where they end.
fn courses() -> &'static [[Vec<i32>; 2]; 16] {
    static ALL: OnceLock<[[Vec<i32>; 2]; 16]> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: [[Vec<i32>; 2]; 16] = Default::default();
        for c in 0..16 { for bay in 0..2 {
            let r = reach(c as i32);
            let (from, to) = (PIER.0 + PIER.1 + r, BAY + PIER.0 - r);
            let mut best = (i32::MIN, vec![]);
            for t in 0..400 {
                let mut row = vec![from];
                loop {
                    let at = row[row.len() - 1];
                    let long = 12 + (dice(at + t * 97, (c * 2 + bay) as i32, 301) * 25.) as i32;
                    if to - at - long < 12 { row.push(to); break; }
                    row.push(at + long);
                }
                let long: Vec<i32> = row.windows(2).map(|w| w[1] - w[0]).collect();
                // Far from the joints below, and above where the page comes round; and no two alike side by side.
                let near = |o: &Vec<i32>| row[1..row.len() - 1].iter().flat_map(|a| o.iter().map(move |b| (a - b).abs())).min().unwrap_or(9);
                let mut good = if c > 0 { near(&all[c - 1][bay]).min(9) } else { 9 };
                if c == 15 { good = good.smaller(near(&all[0][bay])); }
                good = good * 10 - 5 * long.windows(2).filter(|w| (w[0] - w[1]).abs() < 4).count() as i32;
                if long.iter().any(|l| *l > 36) { good -= 100; }
                if good > best.0 { best = (good, row); }
            }
            all[c][bay] = best.1;
        } }
        all
    })
}

/// Where the stones of a string course begin, that of the upper storey or of the lower. It is laid over piers and wall alike, of
/// long stones of its own, whose joints keep away from those of the course on top of it.
fn string(upper: bool) -> &'static [i32] {
    static ALL: OnceLock<[Vec<i32>; 2]> = OnceLock::new();
    &ALL.get_or_init(|| [0, 1].map(|s| {
        let on = BAND + 1 + s * STOREY;
        let over: Vec<i32> = (0..ROUND).filter(|u| block(*u, on * BLOCK + 1).x == 0).collect();
        let mut best = (i32::MIN, vec![]);
        for t in s * 400..(s + 1) * 400 {
            let mut row = vec![(dice(t, 0, 310) * 30.) as i32];
            while row[0] + ROUND - row[row.len() - 1] > 58 { row.push(row[row.len() - 1] + 26 + (dice(t, row.len() as i32, 311) * 31.) as i32); }
            if row[0] + ROUND - row[row.len() - 1] < 26 { continue; }
            let far = |a: &i32| over.iter().map(|b| { let d = (a - b).rem_euclid(ROUND); d.smaller(ROUND - d) }).min().unwrap_or(0);
            let good = row.iter().map(far).min().unwrap_or(0);
            if good > best.0 { best = (good, row); }
        }
        best.1
    }))[upper as usize]
}

pub(super) fn block(u: i32, v: i32) -> Block {
    let v = v.rem_euclid(ROUND);
    let (c, y) = (v / BLOCK, v % BLOCK);
    let u = u.rem_euclid(ROUND);
    let (own, upper) = storey(c);
    if own == BAND {
        let row = string(upper);
        let k = row.iter().rposition(|f| u >= *f);
        let (from, k) = k.map_or((row[row.len() - 1] - ROUND, row.len() - 1), |k| (row[k], k));
        let to = if k + 1 < row.len() { if from < 0 { row[0] } else { row[k + 1] } } else if from < 0 { row[0] } else { row[0] + ROUND };
        return Block { stone: (c * 32 + k as i32 + 1) as u16 * 2 + 1, x: u - from, y, wide: to - from, tall: BLOCK, pier: false };
    }
    // A bay is counted from its pier.
    let (at, r) = (u - PIER.0 + PIER.2, reach(c));
    let bay = at.div_euclid(BAY).rem_euclid(2);
    let x = at.rem_euclid(BAY) - PIER.2 + PIER.0;
    let number = |k: usize| (c * 32 + bay * 16 + k as i32) as u16 * 2 + 1;
    if x >= PIER.0 - r && x < PIER.0 + PIER.1 + r {
        // From an odd course to the one over it; but the first over the string course is by itself.
        let (up, tall) = if storey(c - 1).0 == BAND { (0, BLOCK) } else { ((c - 1).rem_euclid(2), 2 * BLOCK) };
        return Block { stone: number(0) - up as u16 * 64, x: x - PIER.0 + r, y: y + up * BLOCK, wide: PIER.1 + 2 * r, tall, pier: true };
    }
    let (x, bay) = if x < PIER.0 { (x + BAY, 1 - bay) } else { (x, bay) };
    let row = &courses()[c as usize][bay as usize];
    let k = row.iter().rposition(|f| x >= *f).unwrap_or(0).smaller(row.len() - 2);
    let b = Block { stone: (c * 32 + bay * 16 + k as i32 + 1) as u16 * 2 + 1, x: x - row[k], y, wide: row[k + 1] - row[k], tall: BLOCK, pier: false };
    // Now and then two thin ones lie where one would.
    if b.wide > 17 && b.wide < 30 && own != PLINTH && dice(b.stone as i32, 0, 302) > 0.92 {
        let up = (y >= BLOCK / 2) as i32;
        return Block { stone: b.stone + up as u16, y: y - up * BLOCK / 2, tall: BLOCK / 2, ..b };
    }
    b
}
impl Block {
    /// How far in from its edges; 0 is the joint, which is its first grain on the left and below.
    fn edge(&self) -> i32 {
        let (r, t) = (self.wide - self.x, self.tall - self.y);
        let edge = self.x.smaller(self.y).smaller(r).smaller(t);
        // Worn off at some of its corners: one grain, or three.
        let nick = dice(self.stone as i32, (self.x > r) as i32 + 2 * (self.y > t) as i32, 303);
        let gone = if nick > 0.8 { 3 } else if nick > 0.45 { 2 } else { 0 };
        if edge > 0 && self.x.smaller(r) + self.y.smaller(t) <= gone { 0 } else { edge }
    }
    /// How far the whole of it stands out, and how much lighter it is than others.
    fn stands(&self, c: i32) -> (f32, f32) {
        let own = |k: i32| dice(self.stone as i32, k, 304);
        let (out, up) = if self.pier { (1.6, 0.4) } else if c == PLINTH { (1.2, 0.05) } else { (0., 0.) };
        (out + 2.2 + own(0) * 1.5, up + (own(1) - 0.5) * 1.1)
    }
}

/// The joint: mortar nearly flush, and a dark gap where it has fallen out.
fn joint(u: i32, v: i32) -> Bit {
    let left = noise(u, v, 34, 34, 305) - 0.35 * (noise(u, v, 11, 11, 306) - 0.5);
    let grit = dice(u.rem_euclid(ROUND), v.rem_euclid(ROUND), 8) - 0.5;
    if left > 0.7 { Bit { of: Of::Mortar, stone: 0, high: -0.8, tone: -0.5 } } else { Bit { of: Of::Mortar, stone: 0, high: 1.3 + grit * 0.3, tone: 0.3 + grit * 0.5 } }
}

pub(super) fn face(u: i32, v: i32) -> Bit {
    let b = block(u, v);
    let c = storey(v.div_euclid(BLOCK)).0;
    if let Some(b) = carved(u, v, &b) { return b; }
    let edge = b.edge();
    if edge <= 0 { return joint(u, v); }
    let (stands, own) = b.stands(c);
    let rnd = |k: i32| dice(b.stone as i32, k, 307) - 0.5;
    // Its edge is worn round, and chips are off it here and there.
    let chip = noise(u, v, 30, 30, 308);
    let worn = match edge { 1 if chip > 0.72 => 2.1, 1 => 1., 2 if chip > 0.8 => 1.5, 2 => 0.15, _ => 0. };
    // Dressed with a pick, so in broad hollows; and tilted a little.
    let hollow = (noise(u, v, 16, 22, 309) * 3.).floor() * 0.4;
    let tilt = ((b.x as f32 / b.wide as f32 - 0.5) * rnd(1) + (b.y as f32 / b.tall as f32 - 0.5) * rnd(2)) * 1.6;
    let crack = (noise(u, v, 13, 17, 21) + 0.35 * noise(u, v, 40, 46, 22) - 0.67).abs() < 0.016 && noise(u, v, 7, 9, 23) < 0.2;
    let down = if crack { 1.2 } else if noise(u, v, 48, 48, 24) > 0.92 { 1. } else { 0. };
    // Dirt climbs the foot.
    let foot = if c == PLINTH { (v.rem_euclid(BLOCK) as f32 * 0.12 - 0.9).smaller(0.2) } else { 0. };
    let wear = noise(u, v, 14, 14, 9) - 0.5;
    Bit { of: Of::Stone, stone: b.stone, high: stands + tilt + hollow - worn - down, tone: own + wear * 0.8 + (hollow - 0.5) * 0.7 + foot - down * 0.4 }
}

/// Behind its face each is broken along facets, and the mortar between them is as rough and pale as they are.
pub(super) fn body(u: i32, v: i32) -> Bit {
    let b = block(u, v);
    if b.edge() <= 0 { return Bit { of: Of::Mortar, stone: 0, high: 0.9, tone: noise(u, v, 60, 60, 31) * 1.2 - 0.3 }; }
    let facet = (noise(u, v, 38, 44, 32) * 5.).floor() / 5.;
    Bit { of: Of::Stone, stone: b.stone, high: facet * 2.6, tone: (dice(b.stone as i32, 0, 43) - 0.5) * 0.7 + (facet - 0.4) * 1.4 }
}

/// What a mason did to the face beyond dressing it: a string course on teeth, and slots down the piers. It is as deep as the
/// face, and the stones it is cut in are those behind it.
fn carved(u: i32, v: i32, b: &Block) -> Option<Bit> {
    let ((c, upper), y) = (storey(v.div_euclid(BLOCK)), v.rem_euclid(BLOCK));
    // How high in its storey.
    let h = c * BLOCK + y;
    let tooth = |k: i32| dice(u.rem_euclid(ROUND) / 6, k, 71);
    let wear = noise(u, v, 30, 60, 72) - 0.5;
    let cut = |high: f32, tone: f32| Some(Bit { of: Of::Stone, stone: b.stone, high, tone });
    if c == BAND && y > 0 {
        let gap = b.x == 0 && y >= 8;
        let (out, t) = (0.8, u.rem_euclid(6));
        let chip = if noise(u, v, 40, 40, 74) > 0.78 { 1.2 } else { 0. };
        if gap { return Some(Bit { of: Of::Mortar, stone: 0, high: out + 5.8, tone: 0.1 }); }
        return match y { 11 => cut(out + 7.2 - chip, 1.2 + wear * 0.8 - chip * 0.6), 9..=10 => cut(out + 7. - chip * 0.5, 0.5 + wear * 0.8), 8 => cut(out + 3., -0.9),
            2..=7 if (1..=4).contains(&t) && tooth(0) > 0.025 => cut(out + if t == 1 || t == 4 || y == 2 { 4.2 } else { 5. } - chip, (tooth(1) - 0.5) * 0.9 + 0.2),
            2..=7 => cut(out + 0.6, -1.4), _ => cut(out + 0.4, -0.6 + wear) };
    }
    // Down one pier runs a slot, from over its foot to under the teeth. That of the next was shorter, and has been walled up;
    // upstairs it is the other way round.
    let (across, shut) = (u.rem_euclid(BAY) - PIER.0, (u.rem_euclid(ROUND) >= BAY) != upper);
    if !(8..=16).contains(&across) { return None; }
    let (from, to) = if shut { (4 * BLOCK - 3, 6 * BLOCK + 5) } else { ((PLINTH + 1) * BLOCK + 5, BAND * BLOCK - 5) };
    if !(from..to).contains(&h) { return None; }
    if shut {
        // Whatever stones were at hand, set in much mortar; one of them has dropped out.
        let (row, y, a) = ((h - from) / 7, (h - from) % 7, across - 8);
        let seed = 77 + upper as u32;
        let split = 3 + (dice(row, 0, seed) * 4.) as i32;
        let right = a > split;
        let gone = row == 3 && right;
        if gone { return cut(-1.5, -1.6); }
        if y == 0 || a == split && row != 1 { return Some(Bit { of: Of::Mortar, stone: 0, high: 0.6, tone: 0.1 + wear * 0.6 }); }
        let own = dice(row * 2 + right as i32, 1, seed);
        return cut(1.4 + own - if y == 1 || y == 6 || a == 0 || a == 8 { 0.7 } else { 0. }, (own - 0.5) * 1.3 - 0.35 + wear * 0.8);
    }
    // Hacked out with a pick, slantwise, and sooted from whatever once burnt in it: the most under its head.
    let row = v + across / 2;
    let hit = dice(row.div_euclid(5), across / 5, 75) > 0.45;
    let mark = if !hit { 0. } else { match row.rem_euclid(5) { 0 => -0.8, 1 => 0.5, _ => 0. } };
    let soot = ((h - from) as f32 / (to - from) as f32 * 1.5 - 0.6).clamp(0., 1.) * (0.6 + noise(u, v, 40, 24, 76));
    cut(if mark < 0. { 0. } else { 0.6 }, -0.7 + wear * 0.8 + mark - soot)
}

/// Coffers between moulded ribs, a boss where the ribs cross. A rib is one long stone from boss to boss; a coffer is closed by
/// one slab, and some of them have broken, each in its own way.
pub(super) fn ceiling(u: i32, v: i32) -> Bit {
    use super::flats::rung;
    let ((a, _), (b, _)) = (rung(u, 48, 0), rung(v, 48, 0));
    let wear = noise(u, v, 20, 20, 372) - 0.5;
    let rib = |stone: u16, high: f32, tone: f32| Bit { of: Of::Stone, stone, high, tone: tone + wear * 0.7 };
    let knob = long(a, b);
    if knob < 7.6 {
        // A bud in a broad ring: few shapes, so that it can be read from below.
        return if knob < 2.3 { rib(3940, 11., 1.) } else if knob < 4. { rib(3941, 9.6, -1.) } else { rib(3942, 10.6, 0.8) };
    }
    let (d, far) = if a.abs() < b.abs() { (a.abs(), b.abs()) } else { (b.abs(), a.abs()) };
    if d < 6. {
        // It fits to the boss with a joint on either side.
        if (9.5..10.5).contains(&far) { return Bit { of: Of::Mortar, stone: 0, high: 5.6, tone: 0. }; }
        let (high, tone) = if d < 3. { (8., 0.6) } else if d < 4. { (6.6, -0.1) } else { (7., 0.2) };
        return rib(3950, high, tone);
    }
    if d < 8. { return rib(3945, 3.6, -0.1); }
    if d < 9. { return rib(3945, 2.4, -0.4); }
    let ((x, i), (y, j)) = (rung(u, 48, 24), rung(v, 48, 24));
    let own = |k: i32| dice(i * 4 + j, k, 373);
    let turn = [(1., 0.35), (0.3, 1.), (0.8, -0.6), (0.6, 0.8), (-0.35, 1.), (1., -0.2)][(own(0) * 6.) as usize];
    let stray = (noise(u, v, 24, 24, 374) - 0.5) * 5.;
    let (s, t) = (x * turn.0 + y * turn.1 + (own(1) - 0.5) * 12. + stray, y * turn.0 - x * turn.1 + (own(2) - 0.5) * 8. + stray);
    let (once, twice) = (own(3) < 0.62, own(3) < 0.3);
    if once && (s.abs() < 0.55 || twice && s > 0. && t.abs() < 0.55) { return Bit { of: Of::Stone, stone: 0, high: 0.6, tone: -0.8 }; }
    // Its pieces have sunk a little, each by itself.
    let piece = if !once || s < 0. { 0 } else if twice && t > 0. { 2 } else { 1 };
    let broad = (noise(u, v, 18, 18, 375) * 3.).floor() * 0.3;
    let pit = noise(u, v, 48, 48, 376) > 0.9;
    Bit { of: Of::Stone, stone: 3000 + (i * 4 + j) as u16 * 3 + piece as u16, high: 1.6 + own(5 + piece) * 0.8 + broad - if pit { 0.8 } else { 0. }, tone: -0.75 + (own(8 + piece) - 0.5) * 0.7 + broad * 0.6 + wear * 0.5 - if pit { 0.4 } else { 0. } }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How near an upright joint may come to one in the course below.
    const BOND: i32 = 6;

    #[test]
    fn courses_are_bonded() {
        // Where each stone begins, course by course, of what stands between the piers.
        let row = |c: i32| -> Vec<i32> { (0..ROUND).filter(|u| { let b = block(*u, c * BLOCK + 1); b.x == 0 && !b.pier }).collect() };
        let mut long = std::collections::HashSet::new();
        for c in (0..16).filter(|c| storey(*c).0 != BAND) {
            for u in 0..ROUND { let b = block(u, c * BLOCK + 1); if !b.pier { assert!((12..=36).contains(&b.wide), "{} long", b.wide); long.insert(b.wide); } }
            let inner = |c: i32| -> Vec<i32> { row(c).into_iter().filter(|u| !block(u - 1, c * BLOCK + 1).pier).collect() };
            // What is under the string course is behind its teeth.
            if storey(c + 1).0 != BAND { for a in inner(c) { for b in inner((c + 1) % 16) { assert!((a - b).abs() >= BOND, "courses {c}: {a} over {b}"); } } }
        }
        for c in [BAND, BAND + STOREY] {
            let string = row(c);
            for a in &string { for b in row(c + 1) { assert!((a - b).abs() >= BOND, "string course {c}: {a} under {b}"); } }
            assert!((3..=7).contains(&string.len()), "{string:?}");
        }
        assert!(long.len() > 10, "{long:?}");
    }
    #[test]
    fn the_yard_has_a_foot_and_a_string_course_of_its_own() {
        let ground = ((3. - LOWEST) / GRAIN) as i32 / BLOCK;
        assert_eq!((storey(ground), storey(ground + STOREY - 1)), ((PLINTH, true), (BAND, true)));
    }
    #[test]
    fn no_joint_runs_through_a_slot() {
        // Below it is the first pier that has an open one, above it the next.
        for (up, bay) in [(0, 0), (STOREY * BLOCK, 1)] {
            let of = |bay: i32, v: i32, a: i32| page(1, Deep::Face).at(bay * BAY + PIER.0 + a, v + up);
            for v in 45..75 { for a in 8..=16 { let g = of(bay, v, a); assert!(g.of == Of::Stone && g.out < 0.02, "{a} {v}"); } }
            // The other has none that is open: nearly all of it is filled again.
            let filled = (45..75).flat_map(|v| (8..=16).map(move |a| (v, a))).filter(|(v, a)| of(1 - bay, *v, *a).out > 0.).count();
            assert!(filled > 200 && filled < 270, "{filled}");
        }
    }
}
