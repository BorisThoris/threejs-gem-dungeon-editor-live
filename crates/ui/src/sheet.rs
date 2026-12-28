//! Cuts the hand-drawn faces, icons and frames into one texture, once, and remembers where everything landed.

use crate::icons::{self, Icon, ink};
use crate::portraits::{self, MOODS, Mood, SIDE};
use crate::{font_body, font_title};
use std::sync::OnceLock;

/// Where something is on the sheet, in texels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cut { pub x: u16, pub y: u16, pub w: u16, pub h: u16 }
impl Cut { pub fn src(self) -> [f32; 4] { [self.x as f32, self.y as f32, self.w as f32, self.h as f32] } }

/// A glyph's face, and the same swollen by a pixel all round to sit behind it.
#[derive(Clone, Copy, Default)]
pub struct Glyph { pub face: Cut, pub edge: Cut, pub w: u8 }
pub struct Face { glyphs: Vec<Glyph>, kern: Vec<((char, char), i8)>, pub space: u8, pub gap: i8, /// Pixels from the top of a capital to the baseline.
    pub cap: u8 }

/// Frames that stretch: the middle row and column repeat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Nine { Panel, Well, Slot, Belt, Button, ButtonOn, Focus, Paper, Key, Bar, Tag, Pad, Trigger }
const NINES: usize = 13;

pub struct Sheet {
    pub w: u32, pub h: u32, pub px: Vec<u8>,
    pub body: Face, pub title: Face, /// The reading face a row lower, for a whisper and for names, and a good deal larger, for a shout.
    pub small: Face, pub big: Face, icons: Vec<Cut>, nines: Vec<(Cut, u16)>,
    pub logo: Cut, /// Soft round light, 96 across.
    pub glow: Cut, /// Fades downwards, one texel wide; and rightwards, one texel tall.
    pub fade_v: Cut, pub fade_h: Cut, /// The same, the other way.
    pub fade_v_back: Cut, pub fade_h_back: Cut,
    /// Filled discs and rings for the touch controls.
    pub disc: Cut, pub ring: Cut, pub disc_big: Cut, pub ring_big: Cut,
    faces: Vec<Cut>, pub blood: Cut,
}

/// Extended characters live after ASCII.
const EXTRA: &str = "—–’‘“”·×…♥←→↑↓é";
fn slot(c: char) -> usize {
    match c {
        ' '..='~' => c as usize - 32,
        _ => EXTRA.chars().position(|e| e == c).map_or('?' as usize - 32, |i| 95 + i),
    }
}
impl Face {
    pub fn glyph(&self, c: char) -> &Glyph { &self.glyphs[slot(c)] }
    #[cfg(test)]
    pub fn has(&self, c: char) -> bool { c == ' ' || self.glyph(c).w > 0 }
    /// How far to move on after `c` when `next` follows.
    pub fn advance(&self, c: char, next: Option<char>) -> f32 {
        if c == ' ' { return (self.space as i8 + self.gap) as f32; }
        let k = next.and_then(|n| self.kern.iter().find(|k| k.0 == (c, n))).map_or(0, |k| k.1);
        (self.glyph(c).w as i8 + self.gap + k) as f32
    }
}

impl Sheet {
    pub fn get() -> &'static Sheet { static S: OnceLock<Sheet> = OnceLock::new(); S.get_or_init(build) }
    pub fn icon(&self, i: Icon) -> Cut { self.icons[i as usize] }
    pub fn portrait(&self, who: usize, m: Mood) -> Cut { self.faces[who * MOODS.len() + m as usize] }
    /// The frame and the width of its corners.
    pub fn nine(&self, n: Nine) -> (Cut, f32) { let (c, k) = self.nines[n as usize]; (c, k as f32) }
}

/// A picture on its way to the sheet.
#[derive(Clone)]
struct Pic { w: usize, h: usize, px: Vec<[u8; 4]> }
impl Pic {
    fn new(w: usize, h: usize) -> Pic { Pic { w, h, px: vec![[0; 4]; w * h] } }
    fn from(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Pic { Pic { w, h, px: (0..w * h).map(|i| f(i % w, i / w)).collect() } }
    fn at(&self, x: i32, y: i32) -> [u8; 4] { if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { [0; 4] } else { self.px[y as usize * self.w + x as usize] } }
    fn on(&self, x: i32, y: i32) -> bool { self.at(x, y)[3] > 0 }
    /// Grown by a pixel all round, in one colour; `corners` fills diagonals too.
    fn swell(&self, c: [u8; 4], corners: bool) -> Pic {
        Pic::from(self.w + 2, self.h + 2, |x, y| {
            let (x, y) = (x as i32 - 1, y as i32 - 1);
            let near = (-1..=1).any(|dy: i32| (-1..=1).any(|dx: i32| (corners || dx == 0 || dy == 0) && self.on(x + dx, y + dy)));
            if near { c } else { [0; 4] }
        })
    }
    fn over(mut self, top: &Pic, ox: i32, oy: i32) -> Pic {
        for y in 0..self.h { for x in 0..self.w {
            let t = top.at(x as i32 - ox, y as i32 - oy);
            if t[3] > 0 { self.px[y * self.w + x] = t; }
        } }
        self
    }
    /// Twice the size with the stairs smoothed out (EPX).
    fn double(&self) -> Pic {
        let mut out = Pic::new(self.w * 2, self.h * 2);
        for y in 0..self.h as i32 { for x in 0..self.w as i32 {
            let (p, a, b, c, d) = (self.on(x, y), self.on(x, y - 1), self.on(x + 1, y), self.on(x - 1, y), self.on(x, y + 1));
            let q = [
                if c == a && c != d && a != b { a } else { p }, if a == b && a != c && b != d { b } else { p },
                if d == c && d != b && c != a { c } else { p }, if b == d && b != a && d != c { d } else { p },
            ];
            for (i, v) in q.into_iter().enumerate() { if v { out.px[(y as usize * 2 + i / 2) * self.w * 2 + x as usize * 2 + i % 2] = [255; 4]; } }
        } }
        out
    }
}

struct Packer { w: usize, x: usize, y: usize, row: usize, px: Vec<u8> }
impl Packer {
    fn add(&mut self, p: &Pic) -> Cut {
        if self.x + p.w + 1 > self.w { self.x = 0; self.y += self.row + 1; self.row = 0; }
        self.row = self.row.max(p.h);
        let need = (self.y + p.h + 1) * self.w * 4;
        if self.px.len() < need { self.px.resize(need, 0); }
        for y in 0..p.h { for x in 0..p.w { let i = ((self.y + y) * self.w + self.x + x) * 4; self.px[i..i + 4].copy_from_slice(&p.px[y * p.w + x]); } }
        let c = Cut { x: self.x as u16, y: self.y as u16, w: p.w as u16, h: p.h as u16 };
        self.x += p.w + 1;
        c
    }
}

type Blocks = &'static [(&'static str, usize, &'static str)];
fn glyph_pics(blocks: Blocks, height: usize) -> Vec<(char, Pic)> {
    let mut out = vec![];
    for (chars, top, art) in blocks {
        let rows: Vec<Vec<&str>> = art.trim().lines().map(|l| l.split_whitespace().collect()).collect();
        for (i, c) in chars.chars().enumerate() {
            let w = rows[0][i].len();
            out.push((c, Pic::from(w, height, |x, y| if y >= *top && rows.get(y - top).is_some_and(|r| r[i].as_bytes()[x] == b'#') { [255; 4] } else { [0; 4] })));
        }
    }
    out
}
/// The reading face before it is packed, for lettering made of grains in the world.
/// Advance in columns, then the occupied columns and rows measured from the top left.
pub fn strokes(c: char) -> (usize, &'static [(u8, u8)]) {
    type Letter = (usize, Vec<(u8, u8)>);
    static LETTERS: OnceLock<Vec<Letter>> = OnceLock::new();
    let letters = LETTERS.get_or_init(|| {
        let mut all = vec![Letter::default(); 95 + EXTRA.chars().count()];
        for (c, p) in glyph_pics(font_body::GLYPHS, font_body::ROWS) {
            let ink = p.px.iter().enumerate().filter(|(_, px)| px[3] != 0)
                .map(|(i, _)| ((i % p.w) as u8, (i / p.w) as u8)).collect();
            all[slot(c)] = (p.w + 1, ink);
        }
        all[0] = (font_body::SPACE as usize + 1, vec![]);
        all
    });
    let glyph = &letters[slot(c)];
    let (advance, ink) = if glyph.0 == 0 { &letters[slot('?')] } else { glyph };
    (*advance, ink)
}

/// Letters that no row can be taken out of, a row lower by hand: from the top of the small letters down to the line.
const LOW: &[(char, &str)] = &[('a', ".### #..# #..# .###"), ('s', ".### ##.. ..## ###."), ('x', "#..# .##. .##. #..#"), ('z', "#### ..#. .#.. ####")];
/// The row that says least, where no two rows beside each other are the same.
const SPARE: &[(char, usize)] = &[('K', 0), ('Z', 1), ('2', 2), ('3', 2), ('?', 2), ('e', 3), ('é', 3)];
/// Rows of a capital, and the first of a small letter.
const CAP: usize = 7;
const SMALL: usize = 2;
fn lowered(c: char, p: &Pic) -> Pic {
    if let Some((_, art)) = LOW.iter().find(|l| l.0 == c) {
        let rows: Vec<&[u8]> = art.split(' ').map(str::as_bytes).collect();
        return Pic::from(rows[0].len(), p.h - 1, |x, y| if y >= SMALL && rows.get(y - SMALL).is_some_and(|r| r[x] == b'#') { [255; 4] } else { [0; 4] });
    }
    let same = |y: usize| (0..p.w).all(|x| p.on(x as i32, y as i32) == p.on(x as i32, y as i32 + 1));
    let gone = SPARE.iter().find(|s| s.0 == c).map(|s| s.1).or_else(|| (0..CAP - 1).rev().find(|y| same(*y))).unwrap_or(CAP / 2);
    Pic::from(p.w, p.h - 1, |x, y| p.at(x as i32, (y + (y >= gone) as usize) as i32))
}
/// Two rows higher, and a column wider where two columns in the middle of a letter are alike.
fn raised(p: &Pic) -> Pic {
    let row = |y: usize| (0..p.w).map(move |x| p.on(x as i32, y as i32));
    let col = |x: usize| (0..p.h).map(move |y| p.on(x as i32, y as i32));
    let twice = (SMALL..CAP - 1).find(|y| row(*y).eq(row(y + 1))).unwrap_or(SMALL + 1);
    let wide = (1..p.w.saturating_sub(2)).find(|x| col(*x).eq(col(x + 1)));
    Pic::from(p.w + wide.is_some() as usize, p.h + 2, |x, y| {
        let y = y - (y > 1) as usize;
        p.at((x - wide.is_some_and(|w| x > w) as usize) as i32, (y - (y > twice) as usize) as i32)
    })
}

fn face(pack: &mut Packer, blocks: Blocks, rows: usize, kern: &[(&str, i8)], space: u8, gap: i8, cap: u8, carve: bool) -> Face { cast(pack, glyph_pics(blocks, rows), kern, space, gap, cap, carve) }
fn cast(pack: &mut Packer, pics: Vec<(char, Pic)>, kern: &[(&str, i8)], space: u8, gap: i8, cap: u8, carve: bool) -> Face {
    let mut glyphs = vec![Glyph::default(); 95 + EXTRA.chars().count()];
    for (c, p) in pics {
        let edge = pack.add(&p.swell([255; 4], true));
        let lit = if carve { bevel(&p) } else { p };
        glyphs[slot(c)] = Glyph { w: lit.w as u8, face: pack.add(&lit), edge };
    }
    let kern = kern.iter().map(|(p, k)| { let mut c = p.chars(); ((c.next().unwrap(), c.next().unwrap()), *k) }).collect();
    Face { glyphs, kern, space, gap, cap }
}
/// Light falls from the upper left.
fn bevel(p: &Pic) -> Pic {
    Pic::from(p.w, p.h, |x, y| {
        let (x, y) = (x as i32, y as i32);
        if !p.on(x, y) { return [0; 4]; }
        let lit = !p.on(x, y - 1) || !p.on(x - 1, y);
        let dark = !p.on(x, y + 1) || !p.on(x + 1, y);
        let v = match (lit, dark) { (true, false) => 255, (false, true) => 158, _ => 214 };
        [v, v, v, 255]
    })
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.)) }
const BAYER: [[f32; 4]; 4] = [[0., 8., 2., 10.], [12., 4., 14., 6.], [3., 11., 1., 9.], [15., 7., 13., 5.]];
fn dither(x: usize, y: usize) -> f32 { (BAYER[y % 4][x % 4] + 0.5) / 16. - 0.5 }

/// The name of the game, in old gold: twice the size of the carved face, cut deeper, and cracked.
fn logo() -> Pic {
    let glyphs = glyph_pics(font_title::GLYPHS, font_title::ROWS);
    let mut flat = Pic::new(140, font_title::ROWS);
    let mut x = 0;
    for c in "Gem Dungeon".chars() {
        if c == ' ' { x += 6; continue; }
        let g = &glyphs.iter().find(|g| g.0 == c).unwrap().1;
        flat = flat.over(g, x, 0);
        x += g.w as i32 + 1;
    }
    let flat = Pic::from(x as usize, font_title::ROWS, |a, b| flat.at(a as i32, b as i32));
    let m = flat.double();
    let solid = |x: i32, y: i32| m.on(x, y);
    let cut = Pic::from(m.w, m.h, |x, y| {
        let (ix, iy) = (x as i32, y as i32);
        if !solid(ix, iy) { return [0; 4]; }
        // Cracks run down through the letters at a slant.
        let crack = [38, 131, 190].iter().any(|&c| { let k = (iy * 5 / 7 + [0, 1, 1, 0, -1, 0, 2, 1][(iy / 3) as usize % 8] + c) - ix; k == 0 && iy > 4 && iy < 27 });
        if crack { return [62, 34, 24, 255]; }
        let t = y as f32 / 28. + dither(x, y) * 0.22;
        let face = if t < 0.42 { mix([255., 226., 150.], [236., 178., 78.], t / 0.42) } else { mix([214., 138., 52.], [138., 74., 36.], (t - 0.42) / 0.58) };
        let up = !solid(ix, iy - 1) || !solid(ix - 1, iy);
        let down = !solid(ix, iy + 1) || !solid(ix + 1, iy);
        let c = if up { mix(face, [255., 248., 214.], 0.62) } else if down { mix(face, [66., 28., 26.], 0.62) } else { face };
        [c[0] as u8, c[1] as u8, c[2] as u8, 255]
    });
    let rim = m.swell(ink(b'k'), true);
    let shadow = rim.swell([11, 9, 13, 255], false);
    let base = Pic::new(shadow.w, shadow.h + 2).over(&shadow, 0, 2).over(&shadow, 0, 1);
    base.over(&rim, 1, 1).over(&cut, 2, 2)
}

/// A frame described by its bands from the outside in (lit side, shaded side), its cut corner and its middle.
fn frame(size: usize, chamfer: i32, bands: &[(&str, &str)], fill: [u8; 4]) -> Pic {
    let n = size as i32 - 1;
    Pic::from(size, size, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let (l, t, r, b) = (x, y, n - x, n - y);
        let edge = l.min(t).min(r).min(b);
        let corner = l.min(r) + t.min(b) - chamfer;
        let d = edge.min(corner);
        if d < 0 { return [0; 4]; }
        let lit = l.min(t) < r.min(b) || (l.min(t) == r.min(b) && t < b);
        bands.get(d as usize).map_or(fill, |k| if lit { ink(k.0.as_bytes()[0]) } else { ink(k.1.as_bytes()[0]) })
    })
}
fn stamp(p: &mut Pic, art: &str, mirror: bool) {
    let rows: Vec<&[u8]> = art.trim().lines().map(str::as_bytes).collect();
    for (y, r) in rows.iter().enumerate() { for (x, &c) in r.iter().enumerate() {
        let c = ink(c);
        if c[3] == 0 { continue; }
        let (w, h) = (p.w, p.h);
        for (mx, my) in if mirror { vec![(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] } else { vec![(x, y)] } { p.px[my * w + mx] = c; }
    } }
}

fn nines() -> Vec<(Pic, u16)> {
    let night = [19, 16, 23, 246];
    let mut panel = frame(25, 3, &[("k", "k"), ("3", "2"), ("2", "1"), ("k", "k"), ("1", "1")], night);
    stamp(&mut panel, "
...kkkkkkk.
..kghhhhhk.
.kghggggdk.
kghgdkkkkk.
khggdk.....
khgdkk.....
khgk.......
khgk.......
khdk.......
kkkk.......", true);
    let mut paper = frame(21, 3, &[("k", "k"), ("r", "r"), ("q", "q")], [206, 184, 140, 255]);
    stamp(&mut paper, "
...k.
..kr.
.kr..
k....", true);
    let pad = Pic::from(15, 13, |x, y| {
        let p = frame(15, 4, &[("3", "1"), ("2", "2")], ink(b'2'));
        p.at(x as i32, if y > 6 { y as i32 + 2 } else { y as i32 })
    });
    vec![
        (panel, 11),
        (frame(9, 1, &[("2", "3"), ("k", "1")], [12, 10, 15, 235]), 3),
        (frame(11, 2, &[("2", "3"), ("k", "1")], [23, 19, 28, 245]), 4),
        (frame(13, 3, &[("k", "k"), ("3", "2"), ("k", "1")], [16, 13, 19, 205]), 5),
        (frame(13, 3, &[("k", "k"), ("3", "1")], [40, 34, 46, 250]), 5),
        (frame(13, 3, &[("k", "k"), ("h", "d")], [84, 56, 34, 255]), 5),
        (frame(13, 3, &[("h", "g")], [0; 4]), 5),
        (paper, 6),
        (Pic::from(9, 13, |x, y| {
            let (x, y) = (x as i32, y as i32);
            let top = frame(9, 1, &[("k", "k"), ("w", "5")], [214, 208, 212, 255]);
            if y >= 11 { if (x == 0 || x == 8) && y == 12 { [0; 4] } else if x == 0 || x == 8 || y == 12 { ink(b'k') } else { ink(b'3') } } else if y == 10 { if x == 0 || x == 8 { ink(b'k') } else { ink(b'4') } } else { top.at(x, y.min(7)) }
        }), 4),
        (frame(7, 1, &[("k", "k")], [28, 24, 32, 255]), 2),
        (frame(9, 2, &[], [11, 9, 13, 200]), 3),
        (pad, 6),
        (Pic::from(15, 13, |x, y| {
            let p = frame(15, 1, &[("3", "1"), ("2", "2")], ink(b'2'));
            let slant = (4 - y as i32).max(0);
            if (x as i32) < slant || x as i32 > 14 - slant { [0; 4] } else if x as i32 == slant || x as i32 == 14 - slant { ink(b'3') } else { p.at(x as i32, if y > 6 { y as i32 + 2 } else { y as i32 }) }
        }), 6),
    ]
}

fn round(d: usize, ring: bool) -> Pic {
    let c = (d as f32 - 1.) / 2.;
    Pic::from(d, d, |x, y| {
        let r = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
        let hit = if ring { r <= c + 0.3 && r > c - 1.2 } else { r <= c + 0.3 };
        if hit { [255; 4] } else { [0; 4] }
    })
}

fn build() -> Sheet {
    let mut p = Packer { w: 512, x: 0, y: 0, row: 0, px: vec![] };
    p.add(&Pic::from(3, 3, |_, _| [255; 4]));
    let body = face(&mut p, font_body::GLYPHS, font_body::ROWS, font_body::KERN, font_body::SPACE, 1, 7, false);
    let title = face(&mut p, font_title::GLYPHS, font_title::ROWS, font_title::KERN, font_title::SPACE, 1, 14, true);
    let letters = glyph_pics(font_body::GLYPHS, font_body::ROWS);
    let small = cast(&mut p, letters.iter().map(|(c, q)| (*c, lowered(*c, q))).collect(), font_body::KERN, font_body::SPACE, 1, CAP as u8 - 1, false);
    let big = cast(&mut p, letters.iter().map(|(c, q)| (*c, raised(q))).collect(), font_body::KERN, font_body::SPACE + 1, 1, CAP as u8 + 2, false);
    let icons = icons::ART.iter().map(|art| {
        let rows: Vec<&[u8]> = art.trim().lines().map(str::as_bytes).collect();
        let pic = Pic::from(rows[0].len(), rows.len(), |x, y| ink(rows[y][x]));
        p.add(&pic.swell(ink(b'k'), false).over(&pic, 1, 1))
    }).collect();
    let nines: Vec<(Cut, u16)> = nines().iter().map(|(n, k)| (p.add(n), *k)).collect();
    debug_assert_eq!(nines.len(), NINES);
    let logo = p.add(&logo());
    let glow = p.add(&Pic::from(96, 96, |x, y| {
        let r = ((x as f32 - 47.5).powi(2) + (y as f32 - 47.5).powi(2)).sqrt() / 48.;
        let a = (1. - r).max(0.).powf(1.6);
        // Eight steps, dithered between, so light falls off in the game's own grain.
        let a = ((a * 8. + dither(x, y)).round() / 8.).clamp(0., 1.);
        [255, 255, 255, (a * 255.) as u8]
    }));
    let fall = |t: f32| [255, 255, 255, ((1. - t) * (1. - t) * 255.) as u8];
    let fade_v = p.add(&Pic::from(1, 24, |_, y| fall(y as f32 / 24.)));
    let fade_h = p.add(&Pic::from(24, 1, |x, _| fall(x as f32 / 24.)));
    let fade_v_back = p.add(&Pic::from(1, 24, |_, y| fall((23 - y) as f32 / 24.)));
    let fade_h_back = p.add(&Pic::from(24, 1, |x, _| fall((23 - x) as f32 / 24.)));
    let (disc, ring) = (p.add(&round(38, false)), p.add(&round(38, true)));
    let (disc_big, ring_big) = (p.add(&round(76, false)), p.add(&round(76, true)));
    let faces = (0..5).flat_map(|who| MOODS.map(|m| (who, m))).map(|(who, m)| p.add(&Pic { w: SIDE, h: SIDE, px: portraits::paint(who, m) })).collect();
    let blood = p.add(&Pic { w: SIDE, h: SIDE, px: portraits::blood() });
    let h = (p.px.len() / 4 / p.w).next_power_of_two();
    p.px.resize(p.w * h * 4, 0);
    Sheet { w: p.w as u32, h: h as u32, px: p.px, body, title, small, big, icons, nines, logo, glow, fade_v, fade_h, fade_v_back, fade_h_back, disc, ring, disc_big, ring_big, faces, blood }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn art_is_square() {
        for (chars, _, art) in font_body::GLYPHS.iter().chain(font_title::GLYPHS) {
            let rows: Vec<Vec<&str>> = art.trim().lines().map(|l| l.split_whitespace().collect()).collect();
            for r in &rows { assert_eq!(r.len(), chars.chars().count(), "{chars}: a row has the wrong number of glyphs"); }
            for (i, c) in chars.chars().enumerate() { assert!(rows.iter().all(|r| r[i].len() == rows[0][i].len()), "{c} is ragged"); }
        }
        for (i, art) in icons::ART.iter().enumerate() {
            let w = art.trim().lines().next().unwrap().len();
            for l in art.trim().lines() { assert_eq!(l.len(), w, "icon {i} is ragged: {l}"); assert!(l.bytes().all(|c| c == b'.' || ink(c)[3] > 0), "icon {i} uses a colour nobody mixed: {l}"); }
        }
    }
    #[test]
    fn the_reading_face_covers_what_we_write() {
        let f = &Sheet::get().body;
        for c in (' '..='~').chain(EXTRA.chars()) {
            assert!(f.has(c), "no {c:?}");
            let (step, parts) = strokes(c);
            if c == ' ' { assert!(parts.is_empty()); continue; }
            assert_eq!(step, f.glyph(c).w as usize + 1);
            assert!(!parts.is_empty() && parts.iter().all(|&(x, y)| x < f.glyph(c).w && (y as usize) < font_body::ROWS), "{c:?}");
        }
        assert_eq!(&Sheet::get().px[..4], &[255; 4]);
    }
    /// No two letters may come out alike, or a whisper would say something else.
    #[test]
    fn a_whisper_and_a_shout_have_every_letter() {
        let sheet = Sheet::get();
        let look = |f: &Face, c: char| { let g = f.glyph(c).face; (0..g.h).map(|y| (0..g.w).map(|x| sheet.px[((g.y + y) as usize * sheet.w as usize + (g.x + x) as usize) * 4 + 3] > 0).collect::<Vec<_>>()).collect::<Vec<_>>() };
        for (f, rows) in [(&sheet.small, font_body::ROWS - 1), (&sheet.big, font_body::ROWS + 2)] {
            assert_eq!(f.cap as usize, rows - 2);
            for (i, a) in ('!'..='~').enumerate() {
                assert!(f.has(a) && f.glyph(a).face.h as usize == rows, "{a:?}");
                for b in ('!'..='~').skip(i + 1) { assert!(look(f, a) != look(f, b) || look(&sheet.body, a) == look(&sheet.body, b), "{a:?} and {b:?}"); }
            }
        }
    }
}
