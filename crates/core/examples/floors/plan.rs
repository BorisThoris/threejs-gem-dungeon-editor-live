//! A floor from above with everything on it, for `examples/floors.rs` and its test. `Plan::of` goes through an opened `World` once
//! and makes one list of what is there; the picture, its legend, the line of text and the search all read that list, so none
//! of them can know less than another. A kind that has no row in `THINGS` or `MOBS` is drawn as a loud mark with its name.
//! Not on it: smoke, footprints, chips in walls, and how badly furniture or bodies are hurt.
use gem_core::building::Weak;
use gem_core::delve::lit;
use gem_core::map::*;
use gem_core::tuning::wet::CELLS;
use gem_core::{Item, Mode, World};
use gem_matter::{Stuff, palette::*};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The game's own reading face, which is nothing but letters.
#[path = "../../../ui/src/font_body.rs"]
#[allow(dead_code)]
mod font;

pub type Rgb = [u8; 3];
pub const fn rgb(c: u32) -> Rgb { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb { std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k) as u8) }
const WHITE: Rgb = [255, 255, 255];
const PAPER: Rgb = [8, 8, 12];
const DARK: Rgb = rgb(INK);
const FAINT: Rgb = [150, 146, 160];
const FOUND: Rgb = [255, 240, 60];
const GREEN: Rgb = [70, 255, 90];
/// Nothing in the game is this colour.
pub const LOUD: Rgb = [255, 0, 255];

// ---------------------------------------------------------------- a page
pub struct Page { pub w: i32, pub h: i32, pub px: Vec<u8> }
impl Page {
    pub fn new(w: i32, h: i32, c: Rgb) -> Page { Page { w, h, px: c.repeat((w * h) as usize) } }
    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) { if x >= 0 && y >= 0 && x < self.w && y < self.h { let i = ((y * self.w + x) * 3) as usize; self.px[i..i + 3].copy_from_slice(&c); } }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) { for y in y..y + h { for x in x..x + w { self.dot(x, y, c); } } }
    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: Rgb) { self.rect(x, y, w, t, c); self.rect(x, y + h - t, w, t, c); self.rect(x, y, t, h, c); self.rect(x + w - t, y, t, h, c); }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), t: i32, c: Rgb) {
        let n = (a.0 - b.0).abs().max((a.1 - b.1).abs()).ceil().max(1.);
        for k in 0..=n as i32 { let k = k as f32 / n; self.rect((a.0 + (b.0 - a.0) * k) as i32 - t / 2, (a.1 + (b.1 - a.1) * k) as i32 - t / 2, t, t, c); }
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, t: f32, c: Rgb) {
        for py in (y - r - t) as i32..=(y + r + t) as i32 { for px in (x - r - t) as i32..=(x + r + t) as i32 { if ((px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y) - r).abs() <= t / 2. { self.dot(px, py, c); } } }
    }
    /// Writes from the left end of a line whose top is at `y`, `k` pixels to a pixel, and says where it stopped.
    pub fn text(&mut self, x: i32, y: i32, k: i32, c: Rgb, s: &str) -> i32 {
        let mut x = x;
        for ch in s.chars() {
            let Some((top, rows)) = letter(ch) else { x += (font::SPACE as i32 + 1) * k; continue };
            for (j, r) in rows.iter().enumerate() { for (i, b) in r.bytes().enumerate() { if b == b'#' { self.rect(x + i as i32 * k, y + (top + j) as i32 * k, k, k, c); } } }
            x += (rows[0].len() as i32 + 1) * k;
        }
        x
    }
    /// A mark with its middle there, in ink all round, `k` pixels to a pixel.
    pub fn mark(&mut self, l: &Look, x: i32, y: i32, k: i32) {
        let (x, y) = (x - 7 * k / 2, y - 7 * k / 2);
        let on = |i: i32, j: i32| if !(0..7).contains(&i) || !(0..7).contains(&j) { b'.' } else { l.art.as_bytes()[(j * 8 + i) as usize] };
        for j in -1..8 { for i in -1..8 {
            let c = match on(i, j) {
                b'.' if [(0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|d| on(i + d.0, j + d.1) != b'.') => DARK,
                b'.' => continue,
                b'o' => mix(l.rgb, DARK, 0.5), b'+' => mix(l.rgb, WHITE, 0.65), _ => l.rgb,
            };
            // Ink is one pixel wide whatever the size.
            let (ax, bx) = (if i < 0 { x - 1 } else { x + i * k }, if (0..7).contains(&i) { k } else { 1 });
            let (ay, by) = (if j < 0 { y - 1 } else { y + j * k }, if (0..7).contains(&j) { k } else { 1 });
            self.rect(ax, ay, bx, by, c);
        } }
        if let Some((_, art)) = l.letter.and_then(|n| BROAD.iter().find(|b| b.0 == n)) {
            for (i, b) in art.bytes().filter(|b| *b != b'/').enumerate() { if b == b'#' { self.rect(x + (1 + i as i32 % 5) * k, y + (1 + i as i32 / 5) * k, k, k, DARK); } }
        } else if let Some(n) = l.letter {
            for b in 0..15 { if LETTERS[(n as u8 - b'A') as usize] >> (14 - b) & 1 == 1 { self.rect(x + (2 + b % 3) * k, y + (1 + b / 3) * k, k, k, DARK); } }
        }
    }
    pub fn save(&self, path: &str) {
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap_or_else(|e| panic!("{path}: {e}"))), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&self.px).unwrap();
    }
}
fn letter(c: char) -> Option<&'static (usize, Vec<&'static str>)> {
    static FACE: OnceLock<BTreeMap<char, (usize, Vec<&'static str>)>> = OnceLock::new();
    FACE.get_or_init(|| font::GLYPHS.iter().flat_map(|(chars, top, art)| {
        let rows: Vec<Vec<&str>> = art.trim().lines().map(|r| r.split_whitespace().collect()).collect();
        chars.chars().enumerate().map(move |(k, c)| (c, (*top, rows.iter().map(|r| r[k]).collect())))
    }).collect()).get(&c)
}
pub fn wide(s: &str, k: i32) -> i32 { s.chars().map(|c| letter(c).map_or(font::SPACE as i32, |g| g.1[0].len() as i32) + 1).sum::<i32>() * k }

/// Three by five, a row to an octal digit: what fits in a creature's mark.
const LETTERS: [u16; 26] = [0o25755, 0o65656, 0o34443, 0o65556, 0o74647, 0o74644, 0o34553, 0o55755, 0o72227, 0o11153, 0o55655, 0o44447, 0o57755, 0o65555, 0o75557, 0o65644, 0o75573, 0o65655, 0o34216, 0o72222, 0o55557, 0o55552, 0o55775, 0o55255, 0o55222, 0o71247];
/// These three cannot be told from one another, or from H, in three.
const BROAD: [(char, &str); 13] = [('W', "#...#/#...#/#.#.#/#.#.#/.#.#."), ('M', "#...#/##.##/#.#.#/#...#/#...#"), ('N', "#...#/##..#/#.#.#/#..##/#...#"),
    // The alphabet is used up, and whoever comes now gets a digit.
    ('0', "#####/#...#/#...#/#...#/#####"), ('1', "..#../.##../..#../..#../.###."), ('2', "####./....#/.###./#..../#####"), ('3', "####./....#/.###./....#/####."), ('4', "#..#./#..#./#####/...#./...#."),
    ('5', "#####/#..../####./....#/####."), ('6', ".###./#..../####./#...#/.###."), ('7', "#####/....#/...#./..#../..#.."), ('8', ".###./#...#/.###./#...#/.###."), ('9', ".###./#...#/.####/....#/.###.")];

// ---------------------------------------------------------------- what things look like
/// Seven rows of seven, with `|` between them (`check.mjs` takes two dots and a slash for a path): `x` its colour, `o` darker, `+` lighter. `small`: furniture and the like, only a spot of colour on a sheet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub art: &'static str, pub rgb: Rgb, pub letter: Option<char>, pub small: bool }
const fn big(art: &'static str, c: u32) -> Look { Look { art, rgb: rgb(c), letter: None, small: false } }
const fn small(art: &'static str, c: u32) -> Look { Look { art, rgb: rgb(c), letter: None, small: true } }
pub const UNKNOWN: Look = big("xxxxxxx|xxx+xxx|xxx+xxx|xxx+xxx|xxxxxxx|xxx+xxx|xxxxxxx", 0xff00ff);
const ROUND_ART: &str = ".xxxxx.|xxxxxxx|xxxxxxx|xxxxxxx|xxxxxxx|xxxxxxx|.xxxxx.";
const PERSON: Look = Look { rgb: GREEN, ..big("..xxx..|..x+x..|..xxx..|.xxxxx.|x.xxx.x|..x.x..|.x...x.", 0) };
const START: Look = Look { rgb: GREEN, ..big("xxxxxxx|x.....x|x..x..x|x.xxx.x|x..x..x|x.....x|xxxxxxx", 0) };
const FLAMES: Look = big("..x....|..xx..x|.xxx.xx|.x+xxx.|xx++xx.|x+++xx.|.xxxx..", FIRE[2]);
const INSIDE: Look = big("....xxx|....x+x|....xxx|.......|.......|.......|.......", GOLD[4]);
const FROZEN: Look = Look { rgb: rgb(BLUE[5]), ..INSIDE };
const HOLLOW: Look = big("xx.x.xx|x.....x|.......|x..+..x|.......|x.....x|xx.x.xx", GOLD[4]);
const TALE: Look = big("..xxx..|.x...x.|.....x.|...xx..|...x...|.......|...x...", VIOLET[5]);
const LOST: Look = small("x......|xx.....|.xx....|..xx..x|...xxx.|...xx..|..x..x.", IRON[5]);

/// Every kind of thing. A new one wants a row here; without it, it is `UNKNOWN`.
pub const THINGS: &[(ThingKind, Look)] = { use ThingKind::*; &[
    (Gem, big("...x...|..xxx..|.x++xx.|xx+xxxx|.xxxxx.|..xxx..|...x...", GEM[2])),
    (Vein, big("x.....x|.x...x.|..x.x..|...+...|..x.x..|.x...x.|x.....x", GEM[3])),
    (Chest, big(".......|.xxxxx.|xxxxxxx|ooo+ooo|xxx+xxx|xxxxxxx|.......", GOLD[3])),
    (Key, big(".xxx...|xx.xx..|x...x..|xx.xx..|.xxx...|..xxx..|..xx...", GOLD[4])),
    (Brazier, big("...x...|..xx...|..x+x..|.xx+xx.|.xx+xx.|ooooooo|.o...o.", FIRE[2])),
    (Torch, small("..x....|..xx...|.x+x...|.xxx...|..o....|..o....|..o....", FIRE[3])),
    (Pillar, small(".xxxxx.|xxxxxxx|xxoooxx|xxoooxx|xxoooxx|xxxxxxx|.xxxxx.", STONE[5])),
    (Barrel, small("..xxx..|.xxxxx.|ooooooo|xxxxxxx|ooooooo|.xxxxx.|..xxx..", WOOD[4])),
    (Crate, small("xxxxxxx|xoxxxox|xxoxoxx|xxxoxxx|xxoxoxx|xoxxxox|xxxxxxx", WOOD[5])),
    (Urn, small("..xxx..|...x...|..xxx..|.xxxxx.|.xxxxx.|..xxx..|..xxx..", RUST[4])),
    (Statue, small("..xxx..|..xxx..|...x...|.xxxxx.|.x.x.x.|...x...|.ooooo.", LINEN[3])),
    (Table, small(".......|xxxxxxx|xxxxxxx|xxxxxxx|.o...o.|.o...o.|.......", WOOD[3])),
    (Shelf, small("xxxxxxx|x+o+o+x|xxxxxxx|xo+o+ox|xxxxxxx|x.....x|.......", WOOD[3])),
    (Bones, small(".......|xx...xx|.xxxxx.|xx...xx|.......|.......|.......", BONE[4])),
    (Rubble, small(".......|.xx....|.xx..x.|....xxx|.x..xx.|xxx....|.......", STONE[4])),
    (Web, small("x..x..x|.x.x.x.|..xxx..|xxx.xxx|..xxx..|.x.x.x.|x..x..x", LINEN[3])),
    (Mushroom, small("..xxx..|.xxxxx.|xxxxxxx|...o...|...o...|..ooo..|.......", VIOLET[4])),
    (Banner, small(".xxxxx.|.xxxxx.|.xx+xx.|.xxxxx.|.xxxxx.|.xx.xx.|.x...x.", RED[3])),
    (Spikes, small("x..x..x|x..x..x|.......|x..x..x|x..x..x|.......|x..x..x", IRON[5])),
    (Dart, small(".......|....x..|xxxxxx.|xxxxxxx|xxxxxx.|....x..|.......", RED[4])),
    (Flag, small("xxxxxxx|xxx.xxx|xx..xxx|xxx..xx|xx..xxx|xxx.xxx|xxxxxxx", STONE[3])),
    (Stand, small("xxxxxxx|x.....x|x.+++.x|x.+++.x|x.....x|xxxxxxx|.o...o.", VIOLET[5])),
    (Shopkeeper, big("..xxx..|..xxx..|.xxxxx.|xxxxxxx|xxxxxxx|.xxxxx.|.xx.xx.", VIOLET[5])),
    (Font, big(".......|xxxxxxx|x+++++x|.xxxxx.|..xxx..|..xxx..|.xxxxx.", BLUE[4])),
    (Lectern, big("x.....x|xxxxxxx|.x+++x.|..xxx..|...x...|...x...|..xxx..", DRAB[5])),
    (Plate, small(".......|.xxxxx.|.xooox.|.xooox.|.xooox.|.xxxxx.|.......", MOSS[4])),
    (Plinth, big("...+...|..+++..|...+...|.xxxxx.|..xxx..|..xxx..|xxxxxxx", LINEN[4])),
    (Stairs, big("xx.....|xx.....|xxxx...|xxxx...|xxxxxx.|xxxxxx.|xxxxxxx", LINEN[5])),
    (Nest, big(".......|..x.x..|.x+x+x.|x+x+x+x|xx+x+xx|.xxxxx.|.......", DRAB[4])),
    (Writing, small(".......|xx.xxx.|.......|xxxx.xx|.......|x.xxxx.|.......", LINEN[5])),
    (Snare, big(".xxxxx.|x.....x|x.xxx.x|x.x.x.x|x.xxx.x|x.....x|.xxxxx.", IRON[4])),
    (Bomb, big(".....+.|....x..|..xxx..|.xxxxx.|.xxxxx.|.xxxxx.|..xxx..", RED[3])),
    (Rattle, big("xxx.xxx|x.xxx.x|xxx.xxx|.x...x.|xxx.xxx|x.xxx.x|xxx.xxx", RUST[4])),
    (Ward, big("...x...|.xxxxx.|.x+++x.|.x+++x.|.xx+xx.|..xxx..|...x...", TEAL[5])),
    (Drop, big(".xxxxx.|xx...xx|....xx.|...xx..|...x...|.......|...x...", GOLD[5])),
    (Charges, big(".......|.xx.xx.|.xx.xx.|.......|...xx..|...xx..|.......", IRON[5])),
    (Forge, big("xxxxxxx|xoooox+|xo+o+ox|xo+++ox|x+++++x|xxxxxxx|xxxxxxx", RED[4])),
    (Anvil, big(".......|xxxxxxx|.xxxxx.|...x...|..xxx..|.xxxxx.|.......", IRON[4])),
    (Tub, big(".......|x+++++x|x+++++x|xxxxxxx|.xxxxx.|.......|.......", BLUE[3])),
    (Cask, big(".xxxxx.|xoxxxox|xoxxxox|xoxx+ox|xoxxxox|.xxxxx.|....+..", RUST[5])),
    (Cauldron, big("..+.+..|xxxxxxx|.xxxxx.|.xxxxx.|.xxxxx.|..xxx..|.x...x.", IRON[3])),
    (Sac, big("...x...|..xxx..|.xx+xx.|.x+xxx.|.xxxxx.|..xxx..|.......", MOSS[5])),
    (Sporecap, big("..xxx..|.x+x+x.|xxxxxxx|x+xxx+x|...o...|...o...|..ooo..", RED[4])),
    (Ore, big("xx.....|xx..xx.|....xx.|.xx....|.xx..xx|.....xx|.......", GOLD[4])),
    (Glim, big("...+...|..+x+..|.+xxx+.|+xxxxx+|.+xxx+.|..+x+..|...+...", BLUE[5])),
    (Slip, big(".xxxxx.|.xooox.|.xxxxx.|.xooox.|.xxxxx.|.xooxx.|.xxxxx.", LINEN[5])),
    (Satchel, big("..xxx..|.x...x.|xxxxxxx|xooooox|xooooox|xxxxxxx|.......", LEATHER[4])),
    (Sluice, big("xxxxxxx|x..x..x|xxxxxxx|x..x..x|xxxxxxx|.+.+.+.|+.+.+.+", BLUE[4])),
    (Post, small(".xxxxx.|...x...|...x...|...x...|...x...|...x...|..xxx..", WOOD[5])),
    (Lamp, big("...x...|...x...|..xxx..|.x+++x.|.x+++x.|..xxx..|.......", FIRE[4])),
    (Lamppost, small("xxxx...|x..x...|x.+++..|x.+++..|x......|x......|xxx....", FIRE[4])),
    (Cleat, small(".......|x..x..x|.xxxxx.|...x...|..xxx..|.......|.......", IRON[4])),
    (Boards, small("xxxxxxx|.......|xxxxxxx|.......|xxxxxxx|.......|xxxxxxx", WOOD[4])),
    (Bench, big(".......|xx.x.xx|xx.x.xx|xxxxxxx|.x...x.|.x...x.|.......", STONE[5])),
    (Oak, small("..xxx..|.xxxxx.|xxxxxxx|xxxoxxx|.xxoxx.|...o...|..ooo..", MOSS[4])),
    (Pine, small("...x...|..xxx..|.xxxxx.|..xxx..|.xxxxx.|xxxxxxx|...o...", MOSS[3])),
    (Birch, small("...x...|..xxx..|..xxx..|..xxx..|...o...|...o...|...o...", MOSS[5])),
    (Bush, small(".......|.......|..xxx..|.xxxxx.|xxxxxxx|xxxxxxx|.xxxxx.", MOSS[4])),
    (Stump, small(".......|.......|.......|..ooo..|.oxxxo.|.ooooo.|.ooooo.", WOOD[4])),
    (Log, small(".......|.......|xxxxxx.|xxxxxoo|xxxxxoo|xxxxxx.|.......", WOOD[4])),
    (Elder, big("..xxx..|.xxxxx.|xxx+xxx|xx+o+xx|.xxoxx.|...o...|.ooooo.", BLUE[5])),
    (Slab, small("x.xxxxx|xx.xxxx|xx.x.xx|xxx..xx|xx.xx.x|x.xxxxx|xxxxxxx", STONE[4])),
    (Bars, big("x.x.x.x|xxxxxxx|x.x.x.x|x.x.x.x|xxxxxxx|x.x.x.x|x.x.x.x", IRON[4])),
    (Scale, small("xxxxxxx|x.....x|x.ooo.x|x.ooo.x|x.ooo.x|x.....x|xxxxxxx", IRON[5])),
    (Jar, small("..ooo..|...x...|..xxx..|.xx+xx.|.x+xxx.|.xxxxx.|..xxx..", VIOLET[5])),
    (Lodestone, small("..xx.o.|.xxxx..|oxxxxx.|.xx+xxo|xxxxxx.|.xxxxo.|..x.x..", STONE[2])),
    (Coffer, big(".......|xxxxxxx|x.....x|xxx+xxx|xxx+xxx|xxxxxxx|.......", GOLD[3])),
    (Wonder, big("x.....x|.x...x.|..x+x..|...+...|..x+x..|.x...x.|x.....x", BONE[5])),
    (Keepsake, small("...o...|...o...|.xxxxx.|.x...x.|.x.+.x.|.x...x.|.xxxxx.", GOLD[4])),
    (Scuttle, small(".......|..xxx..|.xoxox.|.xxoxx.|.xoxox.|..xxx..|.......", IRON[3])),
    (Ledge, small(".......|.......|xxxxxxx|xxxxxxx|.o...o.|.......|.......", WOOD[4])),
    (Hook, small("..xxx..|..xxx..|...x...|...x...|.x.x...|.xxx...|.......", IRON[4])),
    (Bed, small(".xxxxx.|.xoooxx|.xxxxxx|.xxxxxx|.xxxxxx|.xxxxxx|.xxxxx.", LINEN[2])),
    (Cabbage, small(".......|..xxx..|.x.x.x.|.xxxxx.|.x.x.x.|..xxx..|.......", MOSS[5])),
    (Herbs, small("x..x..x|x..x..x|.x.x.x.|..xxx..|..ooo..|.ooooo.|.......", VIOLET[4])),
    (Sunflower, small(".x.x.x.|..xxx..|.xxoxx.|..xxx..|.x.x.x.|...o...|...o...", GOLD[4])),
    (Beans, small("...x...|..xxx..|..x.x..|.xx.xx.|.x...x.|xx...xx|x.....x", MOSS[4])),
    (Trellis, small("x.x.x.x|xxxxxxx|x.x+x.x|xxxxxxx|x+x.x.x|xxxxxxx|x.x.x.x", RED[5])),
    (Well, big("..xxx..|.xxxxx.|xxxxxxx|.x...x.|.x.+.x.|.xxxxx.|.xxxxx.", BLUE[4])),
    (Wicket, small("x.x.x.x|xxxxxxx|x.x.x.x|x.x.x.x|x.x.x.x|xxxxxxx|x.....x", WOOD[5])),
    (Wallbow, big("...x...|..xxx..|.x.x.x.|x..x..x|xxxxxxx|...x...|...x...", RED[4])),
    (Sinker, small("...x...|...x...|...x...|..xxx..|..xxx..|..xxx..|.......", IRON[4])),
    (Line, small(".......|.......|.......|x.x.x.x|.......|.......|.......", IRON[4])),
    (Rope, small("...x...|....x..|...x...|..x....|...x...|....x..|...x...", IRON[4])),
    (Pendulum, small("...x...|...x...|...x...|...x...|.xxxxx.|..xxx..|.......", IRON[4])),
    (Grate, small("x.x.x.x|xxxxxxx|x.x.x.x|xxxxxxx|x.x.x.x|x.x.x.x|.......", IRON[4])),
    (Hatch, small("xxxxxxx|x.x.x.x|x.x.x.x|x.xxx.x|x.x.x.x|x.x.x.x|xxxxxxx", WOOD[4])),
    (Cart, small(".......|xxxxxxx|x.....x|x.....x|xxxxxxx|.x...x.|.......", WOOD[4])),
    (Pipe, small("xx.....|xxxxx..|xxxxx..|....x..|....x..|.......|.......", IRON[4])),
    (Chime, small("...x...|..xxx..|..xxx..|..xxx..|.xxxxx.|...x...|.......", IRON[4])),
    (Lever, small(".....xx|....xx.|...x...|...x...|..x....|.xxxxx.|.xxxxx.", RED[4])),
    (Vent, small(".x...x.|..x.x..|.x...x.|..xxx..|.xoooxx|.xoooxx|..xxx..", STONE[4])),
    (Bulge, small("..xxx..|.xx+xx.|xx+o+xx|x+ooo+x|xx+o+xx|.xx+xx.|..xxx..", FIRE[1])),
    (Shard, small(".....x.|....xx.|...x+x.|..x+x..|.x+x...|.xx....|.......", FIRE[0])),
    (Icefast, big("..xxxx.|.x+..xx|x+....x|x..o..x|x..o..x|xx...xx|.xxxxx.", BLUE[4])),
    (Sunk, small("xxxxxxx|x.....x|.......|..xxx..|..x+x..|..xxx..|.......", BLUE[2])),
    (Gland, big("..x.x..|.xxxxx.|xx+xxxx|xxxxoxx|.xxxox.|..xxx..|...x...", RED[4])),
    (Rind, small("xx.xx.x|x.xx.xx|xx.xx.x|x.xx.xx|xx.xx.x|x.xx.xx|xx.xx.x", RED[2])),
    (Lode, big("...x...|..xxx..|.xxoxx.|.xooox.|xxxoxxx|.xxoxx.|..xxx..", VIOLET[4])),
    (Cage, big("..xxx..|.x.x.x.|x..x..x|x..x..x|x..x..x|x..x..x|xxxxxxx", IRON[5])),
] };
const fn mob(k: MobKind, l: char, c: u32) -> (MobKind, Look) { (k, Look { letter: Some(l), ..big(ROUND_ART, c) }) }
/// Every kind of creature, each with a letter of its own.
pub const MOBS: &[(MobKind, Look)] = { use MobKind::*; &[
    mob(Warden, 'W', 0xff2a20),
    mob(Harrier, 'H', RUST[4]),
    mob(Bonehand, 'B', BONE[5]),
    mob(Rat, 'R', DRAB[4]),
    mob(Moth, 'M', GOLD[5]),
    mob(Bats, 'V', VIOLET[4]),
    mob(Toad, 'D', MOSS[4]),
    mob(Cutpurse, 'C', LEATHER[4]),
    mob(Sentry, 'S', FIRE[2]),
    mob(Keeper, 'K', RED[5]),
    mob(Reaper, 'P', LINEN[3]),
    mob(Crown, 'N', GOLD[4]),
    mob(Wisp, 'I', BLUE[5]),
    mob(Husk, 'U', BONE[3]),
    mob(Louse, 'L', TEAL[4]),
    mob(Stoat, 'T', SKIN[3]),
    mob(Golem, 'G', STONE[5]),
    mob(Clockwork, 'F', GOLD[3]),
    mob(Slime, 'E', TEAL[5]),
    mob(Gob, 'O', TEAL[5]),
    mob(Olm, 'A', LINEN[5]),
    mob(Chiton, 'J', STONE[5]),
    mob(Smith, 'X', LEATHER[3]),
    mob(Lamplighter, 'Y', FIRE[4]),
    mob(Watcher, 'Z', LINEN[4]),
    mob(Cinder, '2', FIRE[4]),
    mob(Prism, '3', TEAL[5]),
    mob(Briar, '4', MOSS[3]),
    mob(Mimic, '1', WOOD[5]),
    mob(Draft, 'Q', LINEN[4]),
    mob(Wick, '0', FIRE[4]),
    mob(Outfitter, '5', LEATHER[5]),
] };
const DOORS: &[(DoorKind, Rgb)] = &[(DoorKind::Door, [190, 124, 56]), (DoorKind::Vault, [240, 210, 60]), (DoorKind::Crack, [170, 110, 255]), (DoorKind::Arch, [150, 146, 160])];
const WEAK: Rgb = [255, 120, 30];
fn look<K: PartialEq + Copy>(of: &[(K, Look)], k: K) -> Option<Look> { of.iter().find(|r| r.0 == k).map(|r| r.1) }

// ---------------------------------------------------------------- what is there
/// One thing, creature, room, pool or whatever else there is, and where.
#[derive(Clone, Debug)]
pub struct Seen {
    /// What sort of thing the name is a name of: these are what may stand before the colon in a search.
    pub sort: &'static str, pub name: String, /// What else there is to say of it.
    pub more: String, pub x: f32, pub y: f32,
    /// How it is drawn, if it is by a mark; nothing for rooms, doors and what covers tiles, which have their own ways.
    pub look: Option<Look>, /// The colour of what covers tiles.
    pub rgb: Rgb,
    /// How many it stands for: cells of a pool, tiles of a wall.
    pub n: usize, /// Not on the floor: away, or gone.
    pub away: bool, /// Nobody has given it a look.
    pub strange: bool, /// Where a mark may not be moved to make room.
    fixed: bool, room: Option<usize>,
}
fn low(k: impl std::fmt::Debug) -> String { format!("{k:?}").to_lowercase() }

pub struct Plan {
    pub floor: Floor, pub seed: u32, pub depth: u32, pub rate: Option<f32>, pub walk: i32, pub seen: Vec<Seen>, /// Steps played, and how many were asked for.
    pub played: (usize, usize), pub player: (f32, f32), pub trail: Vec<(f32, f32)>,
    lit: Vec<bool>, weak: Vec<Weak>, cells: Vec<(u32, Rgb)>, grown: Vec<(u32, Rgb)>, path: Vec<usize>, burnt: Vec<(i32, i32)>, hollows: Vec<(i32, i32)>, grains: Vec<(f32, f32, Rgb)>, arena: Option<(f32, f32, f32, f32)>, opts: String,
}

impl Plan {
    pub fn of(w: &World, trail: Vec<(f32, f32)>, played: (usize, usize)) -> Plan {
        let f = &w.floor;
        let mut seen: Vec<Seen> = vec![];
        let base = Seen { sort: "", name: String::new(), more: String::new(), x: 0., y: 0., look: None, rgb: WHITE, n: 1, away: false, strange: false, fixed: false, room: None };
        for r in &f.rooms {
            let (x, y) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
            seen.push(Seen { sort: "room", name: low(r.kind), more: r.name.into(), x, y, room: Some(r.id), ..base.clone() });
        }
        for m in &f.made {
            let r = &f.rooms[m.room];
            seen.push(Seen { sort: "made", name: low(m.what), x: r.x as f32 + r.w as f32 / 2., y: r.y as f32 + r.h as f32 / 2., room: Some(m.room), ..base.clone() });
        }
        for t in &f.things {
            use ThingKind::*;
            let has = look(THINGS, t.kind);
            let mut l = has.unwrap_or(UNKNOWN);
            let out = matches!(t.kind, Brazier | Forge | Cauldron) && !t.on;
            if out { l.rgb = mix(l.rgb, rgb(STONE[2]), 0.75); }
            if t.kind == Barrel && let Some(s) = gem_core::props::holds(t) { l.rgb = mix(l.rgb, if s == Stuff::Oil { rgb(GOLD[4]) } else { rgb(BLUE[3]) }, 0.5); }
            let more = if t.kind == Stand { w.goods(t).map_or("bare".into(), |g| format!("{}, {} gem{}", g.0.split(['.', ',']).next().unwrap_or("").to_lowercase(), g.1, if g.1 == 1 { "" } else { "s" })) }
                else if t.kind == Drop { Item::from_index(t.n.max(0) as usize).map_or("?".into(), |i| i.info().name.to_lowercase()) }
                else if t.kind == Ore { low(gem_core::secrets::Ore::of(t)) }
                else if t.kind == Barrel { gem_core::props::holds(t).map_or("empty".into(), |s| s.row().name.into()) }
                else if t.kind == Sluice { gem_core::store::behind(t).map_or(String::new(), |s| format!("{}{}", s.row().name, if t.on { ", open" } else { "" })) }
                else if matches!(t.kind, Charges | Nest) { format!("{} in it", t.n) }
                else if out { "out".into() } else if t.kind == Chest && t.on { "open".into() } else if matches!(t.kind, Font | Plinth) && t.on { "used".into() } else { String::new() };
            // What hangs on a wall is drawn on the wall.
            let k = if is_hung(t.kind) { 0.35 } else { 0. };
            seen.push(Seen { sort: "thing", name: low(t.kind), more, x: t.x - t.out().0 * k, y: t.y - t.out().1 * k, look: Some(l), away: t.gone, strange: has.is_none(), fixed: is_hung(t.kind) || is_trap(t.kind), ..base.clone() });
        }
        for m in &w.mobs {
            let has = look(MOBS, m.kind);
            let mut l = has.unwrap_or(UNKNOWN);
            if m.mode == Mode::Dead { l.rgb = mix(l.rgb, DARK, 0.5); }
            let how = [(m.clad, "in armour"), (m.mode == Mode::Sleep, "asleep"), (m.mode == Mode::Dead, "dead"), (m.mode == Mode::Kneel, "kneeling")];
            let more = how.iter().filter(|h| h.0).map(|h| h.1).collect::<Vec<_>>().join(", ");
            seen.push(Seen { sort: "mob", name: low(m.kind), more, x: m.x, y: m.y, look: Some(l), away: m.gone, strange: has.is_none(), ..base.clone() });
        }
        for d in &f.doors {
            let c = DOORS.iter().find(|k| k.0 == d.kind).map(|k| k.1);
            let how = [(d.locked, "locked"), (d.barred, "barred"), (d.jammed, "jammed"), (d.grate_until > w.time, "grate down"), (d.broken, "broken"), (d.open > 0., "open")];
            let more = how.iter().filter(|h| h.0).map(|h| h.1).collect::<Vec<_>>().join(", ");
            let at = d.center();
            seen.push(Seen { sort: "door", name: low(d.kind), more, x: at.0, y: at.1, rgb: c.unwrap_or(LOUD), strange: c.is_none(), ..base.clone() });
        }
        for k in &w.building.weak { seen.push(Seen { sort: "wall", name: "cracked wall".into(), x: k.x as f32 + 0.5, y: k.y as f32 + 0.5, rgb: WEAK, ..base.clone() }); }
        for q in &w.fires { seen.push(Seen { sort: "fire", name: "fire".into(), x: q.x as f32 + 0.5, y: q.y as f32 + 0.5, look: Some(FLAMES), fixed: true, ..base.clone() }); }
        let still = f.tiles.iter().filter(|t| **t == Tile::Water).count();
        if let Some(i) = f.tiles.iter().position(|t| *t == Tile::Water) { seen.push(Seen { sort: "stuff", name: "standing water".into(), more: "tiles".into(), x: (i as i32 % f.w) as f32 + 0.5, y: (i as i32 / f.w) as f32 + 0.5, rgb: STILL, n: still, ..base.clone() }); }
        // What lies or grows, one for each stuff in each room, at the cell of it nearest to its middle.
        let colour = |s: Stuff| s.row().flow.map(|r| r.rgb).or(s.row().grows.map(|r| r.rgb));
        for p in [&w.pools, &w.growth] {
            let mut of: BTreeMap<(usize, i32), Vec<(f32, f32)>> = BTreeMap::new();
            for c in &p.cells { let at = p.spot(c.at); of.entry((c.stuff as usize, f.room_of(at.0, at.1))).or_default().push(at); }
            for ((s, _), all) in of {
                let s = Stuff::ALL[s];
                let n = all.len() as f32;
                let mid = (all.iter().map(|a| a.0).sum::<f32>() / n, all.iter().map(|a| a.1).sum::<f32>() / n);
                let far = |a: &(f32, f32)| (a.0 - mid.0).hypot(a.1 - mid.1);
                let at = *all.iter().min_by(|a, b| far(a).total_cmp(&far(b))).expect("no pool is empty");
                seen.push(Seen { sort: "stuff", name: s.row().name.into(), more: "cells".into(), x: at.0, y: at.1, rgb: colour(s).unwrap_or(LOUD), n: all.len(), strange: colour(s).is_none(), ..base.clone() });
            }
        }
        for h in w.secrets.hollows.iter().filter(|h| !h.open) { seen.push(Seen { sort: "secret", name: "hollow".into(), more: held(h.holds), x: h.seam.0 as f32 + 0.5, y: h.seam.1 as f32 + 0.5, look: Some(HOLLOW), fixed: true, ..base.clone() }); }
        for s in &w.secrets.stowed { let t = &f.things[s.thing]; seen.push(Seen { sort: "secret", name: "stowed".into(), more: format!("{} in a {}", held(s.what), low(t.kind)), x: t.x, y: t.y, look: Some(INSIDE), away: t.gone, fixed: true, ..base.clone() }); }
        for s in &w.secrets.frozen { seen.push(Seen { sort: "secret", name: "frozen".into(), more: held(s.what), x: s.at.0, y: s.at.1, look: Some(FROZEN), fixed: true, ..base.clone() }); }
        for s in &w.secrets.scenes { seen.push(Seen { sort: "tale", name: low(s.tale), x: s.at.0, y: s.at.1, look: Some(TALE), ..base.clone() }); }
        for l in &w.lost { seen.push(Seen { sort: "lost", name: format!("off a {}", low(l.figure)), x: l.at.0, y: l.at.1, look: Some(LOST), ..base.clone() }); }
        if !w.grains.is_empty() { seen.push(Seen { sort: "grains", name: "loose grains".into(), x: w.grains[0].x, y: w.grains[0].y, rgb: rgb(ETHER[3]), n: w.grains.len(), ..base.clone() }); }
        // Where they start, and where they are now.
        seen.push(Seen { sort: "way", name: "start".into(), x: f.start.0, y: f.start.1, look: Some(START), ..base.clone() });
        if played.1 > 0 { seen.push(Seen { sort: "way", name: "player".into(), x: w.player.x, y: w.player.y, look: Some(PERSON), fixed: true, ..base.clone() }); }

        let steps = f.steps(f.start);
        let mut path = vec![f.idx(f.exit.0, f.exit.1)];
        if steps[path[0]] < u16::MAX { while let Some(n) = [1, -1, f.w, -f.w].map(|d| (path[path.len() - 1] as i32 + d) as usize).into_iter().find(|n| steps[*n] != u16::MAX && steps[*n] + 1 == steps[path[path.len() - 1]]) { path.push(n); } } else { path.clear(); }
        let of = |p: &gem_core::wet::Pools| p.cells.iter().map(|c| (c.at, colour(c.stuff).unwrap_or(LOUD))).collect();
        let whole = f.depth <= gem_core::tuning::FLOORS;
        Plan {
            seed: f.seed, depth: f.depth, rate: whole.then(|| gem_core::delve::rate(f, &gem_core::delve::measure(f))), walk: path.len() as i32 - 1, seen, played, player: (w.player.x, w.player.y), trail,
            lit: lit(f), weak: w.building.weak.clone(), cells: of(&w.pools), grown: of(&w.growth), path, burnt: w.secrets.scenes.iter().flat_map(|s| s.char.clone()).collect(),
            hollows: w.secrets.hollows.iter().filter(|h| !h.open).flat_map(|h| h.cells.clone()).collect(), grains: w.grains.iter().map(|g| (g.x, g.y, g.rgb)).collect(), arena: w.arena.as_ref().map(|a| (a.x, a.y, a.inner, a.outer)),
            opts: format!("gems={} lives={} time={:.0}", w.player.gems, w.player.lives, w.time), floor: f.clone(),
        }
    }
    pub fn strangers(&self) -> Vec<String> { let mut s: Vec<String> = self.seen.iter().filter(|s| s.strange).map(|s| format!("{}:{}", s.sort, s.name)).collect(); s.sort(); s.dedup(); s }
    /// How many of each there are, as they were met: sort, name, what else, whether away, and how many (for what covers tiles, how much).
    pub fn count(&self) -> Vec<(&Seen, usize)> {
        let mut out: Vec<(&Seen, usize)> = vec![];
        for s in &self.seen { match out.iter_mut().find(|o| (o.0.sort, &o.0.name, &o.0.more, o.0.away) == (s.sort, &s.name, &s.more, s.away)) { Some(o) => o.1 += s.n, None => out.push((s, s.n)) } }
        out
    }
    /// All of it on one line: `key=value` with spaces between, commas in a list, `_` for a space in a name, `*` before a count. In
    /// `found` each is `sort:name@x,y`, with `;` between.
    pub fn line(&self, found: &[&Seen]) -> String {
        let tidy = |s: &str| s.replace(' ', "_").replace(',', "");
        let mut sorts: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (s, n) in self.count().into_iter().filter(|(s, _)| !matches!(s.sort, "room" | "made" | "way")) {
            let name = if s.more.is_empty() || s.sort == "stuff" { tidy(&s.name) } else { format!("{}/{}", tidy(&s.name), tidy(&s.more)) };
            sorts.entry(if s.away { "away" } else { s.sort }).or_default().push(format!("{name}*{n}"));
        }
        // Rooms of a kind are several, and each has its number.
        sorts.insert("room", self.floor.rooms.iter().map(|r| format!("{}:{}", r.id, low(r.kind))).collect());
        sorts.insert("made", self.floor.made.iter().map(|m| format!("{}:{}", m.room, low(m.what))).collect());
        let mut out = format!("seed={} depth={} w={} h={} rate={} toll={} free={} walk={}", self.seed, self.depth, self.floor.w, self.floor.h, self.rate.map_or("-".into(), |r| format!("{r:.1}")), self.floor.toll, self.floor.free_gems, self.walk);
        if self.played.1 > 0 { out += &format!(" steps={}/{} at={:.1},{:.1} {}", self.played.0, self.played.1, self.player.0, self.player.1, self.opts); }
        for (k, v) in sorts.iter().filter(|s| !s.1.is_empty()) { out += &format!(" {k}={}", v.join(",")); }
        if !found.is_empty() { out += &format!(" found={}", found.iter().map(|s| format!("{}:{}@{:.1},{:.1}", s.sort, tidy(&s.name), s.x, s.y)).collect::<Vec<_>>().join(";")); }
        let s = self.strangers();
        if !s.is_empty() { out += &format!(" UNKNOWN={}", s.join(",")); }
        out
    }

    // ------------------------------------------------------------ drawing
    /// What there is to draw, in tiles: x, y, width, height, with a margin.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let f = &self.floor;
        let on: Vec<(i32, i32)> = (0..f.tiles.len()).filter(|&i| f.tiles[i] != Tile::Void).map(|i| (i as i32 % f.w, i as i32 / f.w)).chain(self.hollows.iter().copied()).collect();
        let (a, b) = (on.iter().map(|p| p.0).min().unwrap_or(0) - 2, on.iter().map(|p| p.1).min().unwrap_or(0) - 3);
        (a, b, on.iter().map(|p| p.0).max().unwrap_or(0) + 3 - a, on.iter().map(|p| p.1).max().unwrap_or(0) + 4 - b)
    }
    /// The floor itself, `s` pixels to a tile, with the corner of `bounds` at (ox, oy). On a `sheet` small things are spots of colour.
    pub fn draw(&self, p: &mut Page, ox: i32, oy: i32, s: i32, sheet: bool, found: &[&Seen]) {
        let f = &self.floor;
        let (bx, by, _, _) = self.bounds();
        let (ox, oy) = (ox - bx * s, oy - by * s);
        let at = |x: f32, y: f32| (ox as f32 + x * s as f32, oy as f32 + y * s as f32);
        let k = if sheet { 1 } else { (s / 8).max(1) };
        for y in 0..f.h { for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            if f.tiles[i] == Tile::Void { continue; }
            p.rect(ox + x * s, oy + y * s, s, s, self.ground(i));
        } }
        for &(x, y) in &self.burnt { p.rect(ox + x * s, oy + y * s, s, s, mix(self.ground((y * f.w + x) as usize), PAPER, 0.7)); }
        // Pools, and over them what grows, with a lighter edge so that dark ones are seen on dark ground.
        for cells in [&self.cells, &self.grown] {
            let w = f.w * CELLS;
            let of: BTreeMap<u32, Rgb> = cells.iter().copied().collect();
            for (&c, &rgb) in &of {
                let (x, y) = (c as i32 % w, c as i32 / w);
                let edge = [1, -1, w, -w].iter().any(|d| of.get(&((c as i32 + d) as u32)) != Some(&rgb));
                let (x0, y0) = (x * s / CELLS, y * s / CELLS);
                p.rect(ox + x0, oy + y0, (x + 1) * s / CELLS - x0, (y + 1) * s / CELLS - y0, if edge { mix(rgb, WHITE, 0.3) } else { rgb });
            }
        }
        for &(x, y) in &self.hollows { p.rect(ox + x * s, oy + y * s, s, s, mix(rgb(GOLD[4]), PAPER, 0.75)); }
        for k in &self.weak {
            p.rect(ox + k.x * s, oy + k.y * s, s, s, mix(WEAK, PAPER, 0.55));
            for j in 0..s { let j2 = if j / (s / 4).max(1) % 2 == 0 { 0 } else { s / 5 }; p.rect(ox + k.x * s + s * 2 / 5 + j2, oy + k.y * s + j, (s / 6).max(1), 1, WEAK); }
        }
        for d in &f.doors {
            let c = DOORS.iter().find(|k| k.0 == d.kind).map_or(LOUD, |k| k.1);
            let (x, y, w, h) = if d.across { (d.x * s + s / 3, d.y * s, (s / 3).max(2), s * d.wide) } else { (d.x * s, d.y * s + s / 3, s * d.wide, (s / 3).max(2)) };
            // One that stands open or has no leaf is only its two ends.
            if d.broken || d.open > 0.5 || d.kind == DoorKind::Arch { let q = s / 3; if d.across { p.rect(ox + x, oy + y, w, q, c); p.rect(ox + x, oy + y + h - q, w, q, c); } else { p.rect(ox + x, oy + y, q, h, c); p.rect(ox + x + w - q, oy + y, q, h, c); } } else { p.rect(ox + x, oy + y, w, h, c); }
            if d.locked || d.barred { let c = d.center(); let c = at(c.0, c.1); p.rect(c.0 as i32 - s / 5, c.1 as i32 - s / 5, s * 2 / 5, s * 2 / 5, DARK); }
        }
        for &i in &self.path { let (x, y) = at((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5); let t = (s / 4).max(2); p.rect(x as i32 - t / 2, y as i32 - t / 2, t, t, GREEN); }
        for (n, t) in self.trail.windows(2).enumerate() { p.line(at(t[0].0, t[0].1), at(t[1].0, t[1].1), (s / 8).max(1), mix(rgb(VIOLET[3]), WALKED, n as f32 / self.trail.len() as f32)); }
        for g in &self.grains { let q = at(g.0, g.1); p.rect(q.0 as i32, q.1 as i32, k, k, g.2); }
        if let Some((x, y, a, b)) = self.arena { let q = at(x, y); for r in [a, b] { p.ring(q.0, q.1, r * s as f32, k as f32 * 1.5, rgb(RED[4])); } }

        // Fixed ones first, then small, then the rest: the later ones stand clear of what is there.
        let mut all: Vec<(&Seen, Look)> = self.seen.iter().filter(|s| !s.away).filter_map(|s| s.look.map(|l| (s, l))).collect();
        all.sort_by_key(|(s, l)| (!s.fixed, !l.small));
        let mut held: Vec<(i32, i32, i32)> = vec![];
        let mut last = vec![];
        for (o, l) in all {
            let (x, y) = at(o.x, o.y);
            let spot = sheet && l.small;
            let half = if spot { (s - 2) / 2 } else { 7 * k / 2 };
            let over = |x: i32, y: i32| held.iter().map(|h| { let q = |a: i32, b: i32| (half + h.2 - (a - b).abs()).max(0); q(x, h.0) * q(y, h.1) }).sum::<i32>();
            let mut to = (x as i32, y as i32);
            if !o.fixed && !l.small && over(to.0, to.1) > half * half / 2 {
                let round = (1..=4).flat_map(|r| (0..8).map(move |a| { let a = a as f32 * std::f32::consts::FRAC_PI_4; (a.cos() * r as f32 * 0.5, a.sin() * r as f32 * 0.5) }));
                to = round.map(|d| ((x + d.0 * s as f32) as i32, (y + d.1 * s as f32) as i32)).min_by_key(|q| (over(q.0, q.1) - half * half / 2).max(0) * 100 + (q.0 - x as i32).abs() + (q.1 - y as i32).abs()).unwrap_or(to);
            }
            if l != INSIDE && l != FROZEN { held.push((to.0, to.1, half)); }
            if spot { p.rect(to.0 - half, to.1 - half, half * 2, half * 2, l.rgb); } else if o.name == "player" { last.push((l, to)); } else {
                if to != (x as i32, y as i32) { p.line((x, y), (to.0 as f32, to.1 as f32), 1, l.rgb); }
                p.mark(&l, to.0, to.1, k);
            }
        }
        for (l, to) in last { p.mark(&l, to.0, to.1, k); }
        self.names(p, ox, oy, s, if s >= 14 { 2 } else { 1 });
        for o in found { self.ringed(p, ox, oy, s, o); }
    }
    /// Each room's number and what it is, beside it where there is nothing, or else its number on the corner of its wall.
    fn names(&self, p: &mut Page, ox: i32, oy: i32, s: i32, k: i32) {
        let f = &self.floor;
        let mut used: Vec<(i32, i32, i32, i32)> = vec![];
        let (bx, by, bw, bh) = self.bounds();
        for r in &f.rooms {
            let made = f.made_of(r.id);
            let name = made.map_or(low(r.kind), low);
            let c = if made.is_some() { rgb(GOLD[4]) } else if r.kind == RoomKind::Normal { FAINT } else { WHITE };
            let full = format!("{} {name}", r.id);
            let (w, h) = (wide(&full, k), 9 * k);
            let bare = |x: i32, y: i32| x >= bx * s && y >= by * s && x + w <= (bx + bw) * s && y + h <= (by + bh) * s && (y.div_euclid(s)..=(y + h - 1).div_euclid(s)).all(|j| (x.div_euclid(s)..=(x + w - 1).div_euclid(s)).all(|i| i < 0 || j < 0 || i >= f.w || j >= f.h || f.tiles[(j * f.w + i) as usize] == Tile::Void && !self.hollows.contains(&(i, j))))
                && !used.iter().any(|u| x < u.0 + u.2 && u.0 < x + w && y < u.1 + u.3 && u.1 < y + h);
            let rows = [(r.y - 1) * s - h - 3, (r.y + r.h + 1) * s + 5];
            // Walls are thicker in places, so it may have to stand further off.
            let place = rows.into_iter().enumerate().flat_map(|(n, y)| (0..3).flat_map(move |up| [0, 1, 2, 3, 4, 5].map(|q| ((r.x - 1) * s + q * ((r.w + 2) * s - w).max(0) / 5, y + (if n == 0 { -up } else { up }) * s))))
                .chain((0..=r.h).flat_map(|j| [((r.x - 1) * s - w - 4, (r.y + j) * s), ((r.x + r.w + 1) * s + 5, (r.y + j) * s)])).find(|q| bare(q.0, q.1));
            match place {
                Some((x, y)) => { p.text(ox + x, oy + y, k, c, &full); used.push((x, y, w, h)); }
                None => { let n = r.id.to_string(); let (x, y) = (r.x * s - wide(&n, k), (r.y - 1) * s + (s - 7 * k) / 2); p.rect(ox + x - k, oy + y - k, wide(&n, k) + k, 9 * k, DARK); p.text(ox + x, oy + y, k, c, &n); }
            }
        }
    }
    fn ringed(&self, p: &mut Page, ox: i32, oy: i32, s: i32, o: &Seen) {
        if let Some(r) = o.room {
            let r = &self.floor.rooms[r];
            let (x, y, w, h) = (ox + (r.x - 1) * s, oy + (r.y - 1) * s, (r.w + 2) * s, (r.h + 2) * s);
            p.frame(x - 3, y - 3, w + 6, h + 6, 4, DARK);
            p.frame(x - 2, y - 2, w + 4, h + 4, 2, FOUND);
        } else {
            let (x, y, r) = (ox as f32 + o.x * s as f32, oy as f32 + o.y * s as f32, (1.1 * s as f32).max(9.));
            p.ring(x, y, r, 5., DARK);
            p.ring(x, y, r, 2.4, FOUND);
        }
    }
    fn ground(&self, i: usize) -> Rgb {
        let f = &self.floor;
        let mut c = match f.tiles[i] {
            Tile::Void => PAPER,
            Tile::Wall => if f.tiles.get(i + f.w as usize).is_some_and(|t| t.open()) { [105, 98, 118] } else { [52, 48, 62] },
            Tile::Water => STILL,
            Tile::Floor => {
                // So much of each as it is built like, there.
                let mix = f.mix_at(i);
                Biome::ALL.iter().fold([0; 3], |c: Rgb, b| { let of = match b { Biome::Timber => [128, 96, 66], Biome::Stone => [112, 112, 118], Biome::Moss => [84, 112, 78], Biome::Cistern => [78, 108, 118], Biome::Ember => [128, 78, 66], Biome::Bone => [136, 128, 108] }; std::array::from_fn(|k| c[k] + (of[k] as f32 * mix.share(*b)) as u8) })
            }
        };
        if f.tiles[i].open() && !self.lit[i] { c = c.map(|v| (v as f32 * 0.5) as u8); }
        if f.tiles[i].open() && self.lit[i] { c[0] = c[0].saturating_add(30); c[1] = c[1].saturating_add(18); }
        c
    }
    pub fn title(&self) -> String { format!("seed {}   depth {}{}", self.seed, self.depth, self.rate.map_or(String::new(), |r| format!("   rate {r:.1}"))) }

    /// The whole picture: the floor, and beside it what everything on it is.
    pub fn page(&self, s: i32, found: &[&Seen]) -> Page {
        let (_, _, bw, bh) = self.bounds();
        let rows = self.legend();
        const ROW: i32 = 21;
        let head = 44;
        let wide_ = rows.iter().map(|r| r.wide()).max().unwrap_or(0) + 24;
        let h = (head + bh * s + 8).max((head + 8 + rows.len() as i32 * ROW).min(900));
        let per = ((h - head - 8) / ROW) as usize;
        let cols = rows.len().div_ceil(per) as i32;
        let mut p = Page::new((bw * s + cols * wide_ + 8).max(900), h, PAPER);
        let x = p.text(12, 12, 3, WHITE, &self.title());
        let walked = if self.played.1 > 0 { format!("   played {} of {} steps", self.played.0, self.played.1) } else { String::new() };
        p.text(x + 24, 16, 2, FAINT, &if self.rate.is_some() { format!("toll {}   free gems {}   {} steps to the stair{walked}", self.floor.toll, self.floor.free_gems, self.walk) } else { walked });
        self.draw(&mut p, 0, head, s, false, found);
        for (n, r) in rows.iter().enumerate() { r.draw(&mut p, bw * s + 8 + (n / per) as i32 * wide_, head + (n % per) as i32 * ROW); }
        p
    }
    fn legend(&self) -> Vec<Row> {
        let mut out = vec![Row::head("Rooms")];
        let f = &self.floor;
        for r in &f.rooms { out.push(Row { text: format!("{} {}{}", r.id, low(r.kind), f.made_of(r.id).map_or(String::new(), |m| format!(", {}", low(m)))), dim: r.name.into(), ..Row::default() }); }
        let all = self.count();
        for (head, sorts) in [("Creatures", &["mob"][..]), ("Things", &["thing"]), ("Lies, grows, burns", &["stuff", "fire", "grains", "lost"]), ("Secrets and tales", &["secret", "tale"]), ("Doors and walls", &["door", "wall"]), ("Ways", &["way"])] {
            let mut of: Vec<_> = all.iter().filter(|(s, _)| !s.away && sorts.contains(&s.sort)).collect();
            of.sort_by_key(|(s, _)| (!s.strange, sorts.iter().position(|k| *k == s.sort), s.look.is_some_and(|l| l.small), s.name.clone(), s.more.clone()));
            if of.is_empty() { continue; }
            out.push(Row::head(head));
            for (s, n) in of {
                let count = if *n == 1 || s.sort == "way" { String::new() } else { format!("{n} ") };
                let name = if s.sort == "door" && s.name != "door" { format!("{} door", s.name) } else { s.name.clone() };
                out.push(Row { look: s.look, swatch: s.look.is_none().then_some(s.rgb), text: format!("{count}{}{name}", if s.strange { "UNKNOWN: " } else { "" }), dim: s.more.clone(), loud: s.strange, ..Row::default() });
            }
        }
        if self.walk > 0 { out.push(Row { swatch: Some(GREEN), text: "way to the stair".into(), dim: format!("{} steps", self.walk), ..Row::default() }); }
        if self.played.1 > 0 { out.push(Row { swatch: Some(WALKED), text: "where they walked".into(), ..Row::default() }); }
        if self.arena.is_some() { out.push(Row { swatch: Some(rgb(RED[4])), text: "reach of the arms".into(), ..Row::default() }); }
        let away: Vec<_> = all.iter().filter(|(s, _)| s.away).collect();
        if !away.is_empty() { out.push(Row::head("Away or gone")); }
        for (s, n) in away { out.push(Row { look: s.look, text: format!("{n} {}", s.name), dim: s.more.clone(), loud: s.strange, ..Row::default() }); }
        out
    }
}
const STILL: Rgb = [40, 80, 130];
const WALKED: Rgb = [255, 160, 240];
fn held(w: gem_core::secrets::What) -> String {
    use gem_core::secrets::What;
    match w { What::Item(n) => Item::from_index(n.max(0) as usize).map_or("item".into(), |i| i.info().name.to_lowercase()), What::Charges(n) => format!("{n} charges"), What::Slip(_) => "slip".into(), w => low(w) }
}

/// Every name there could be, and what sort of thing goes by it.
pub fn names() -> Vec<(&'static str, String)> {
    use gem_core::{scene::Place, secrets::Tale};
    let mut out: Vec<(&'static str, String)> = Place::ALL.iter().filter_map(|p| match p { Place::Kind(k) => Some(("room", low(k))), Place::Made(m) => Some(("made", low(m))), Place::Own | Place::Land | Place::Levels | Place::Falls | Place::Cavern | Place::Ravine | Place::Elder | Place::Roots | Place::Course | Place::Odd(_) => None }).collect();
    out.extend(THINGS.iter().map(|t| ("thing", low(t.0))));
    out.extend(MOBS.iter().map(|m| ("mob", low(m.0))));
    out.extend(Stuff::ALL.iter().filter(|s| s.row().flow.is_some() || s.row().grows.is_some()).map(|s| ("stuff", s.row().name.into())));
    out.extend(DOORS.iter().map(|d| ("door", low(d.0))));
    out.extend([Tale::Charred, Tale::Bled, Tale::Disarmed, Tale::Eaten, Tale::Dug, Tale::Cooled, Tale::Followed].map(|t| ("tale", low(t))));
    out.extend([("stuff", "standing water"), ("wall", "cracked wall"), ("fire", "fire"), ("secret", "hollow"), ("secret", "stowed"), ("secret", "frozen")].map(|n| (n.0, n.1.into())));
    out
}
impl Page {
    /// What a mark on a sheet means.
    pub fn sign(&mut self, s: &Seen, x: i32, y: i32, name: &str) {
        let spot = s.look.filter(|l| l.small).map(|l| l.rgb).or(s.look.is_none().then_some(s.rgb));
        Row { look: s.look.filter(|l| !l.small), swatch: spot, text: name.into(), loud: s.strange, ..Row::default() }.draw(self, x, y);
    }
}

/// One line of a legend.
#[derive(Default)]
struct Row { look: Option<Look>, swatch: Option<Rgb>, text: String, dim: String, head: bool, loud: bool }
impl Row {
    fn head(s: &str) -> Row { Row { text: s.into(), head: true, ..Row::default() } }
    fn wide(&self) -> i32 { 24 + wide(&self.text, 2) + if self.dim.is_empty() { 0 } else { 10 + wide(&self.dim, 2) } }
    fn draw(&self, p: &mut Page, x: i32, y: i32) {
        if self.head { p.text(x, y + 4, 2, rgb(GOLD[4]), &self.text); return; }
        if let Some(l) = &self.look { p.mark(l, x + 8, y + 9, 2); }
        if let Some(c) = self.swatch { p.rect(x + 1, y + 2, 14, 14, mix(c, WHITE, 0.3)); p.rect(x + 3, y + 4, 10, 10, c); }
        let to = p.text(x + 24, y + 2, 2, if self.loud { LOUD } else { WHITE }, &self.text);
        p.text(to + 8, y + 2, 2, FAINT, &self.dim);
    }
}
