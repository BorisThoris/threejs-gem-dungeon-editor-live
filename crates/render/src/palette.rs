//! The colours of the country above: one table for each kind of place, by the hour. They are all in `palette.txt`; nobody else
//! up there has a colour of the air, the light or the ground of its own. The shaders ask `tint(NAME, blight)`, with two tables at
//! hand: the fair one and that of the nearest place where something is wrong.

use crate::camera::V3;
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) const BUILT_IN: &str = include_str!("palette.txt");
/// How many colours the uniform has room for.
pub const ROOM: usize = 48;

/// How a colour is meant. `Seen`: so it stands on the screen, whatever the lens does to it. `Light`: what falls on things. `Stuff`:
/// what a thing gives back of that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum As { Seen, Light, Stuff }
use As::*;

/// In the order of the numbers in `common.wgsl`, where they have the same names in capitals.
pub const NAMES: [(&str, As); 43] = [
    ("sky_top", Seen), ("sky_mid", Seen), ("sky_low", Seen), ("haze", Seen), ("glow", Seen),
    ("cloud_lit", Seen), ("cloud_shade", Seen), ("cloud_heavy", Seen), ("cloud_rim", Seen),
    ("ridge_near", Seen), ("ridge_far", Seen), ("ridge_snow", Seen), ("sea_deep", Seen), ("sea_light", Seen),
    ("sun", Light), ("moonlight", Light), ("shade", Light), ("bounce", Light),
    ("meadow_dark", Stuff), ("meadow_light", Stuff), ("lush_dark", Stuff), ("lush_light", Stuff), ("dry_dark", Stuff), ("dry_light", Stuff),
    ("wood_dark", Stuff), ("wood_light", Stuff), ("litter_dark", Stuff), ("litter_light", Stuff), ("sand_dark", Stuff), ("sand_light", Stuff),
    ("rock_dark", Stuff), ("rock_light", Stuff), ("marsh_dark", Stuff), ("marsh_light", Stuff), ("path_dark", Stuff), ("path_light", Stuff),
    ("water", Stuff), ("oak_dark", Stuff), ("oak_light", Stuff), ("pine_dark", Stuff), ("pine_light", Stuff), ("birch_dark", Stuff), ("birch_light", Stuff),
];
pub const SKY_TOP: usize = 0;
pub const SKY_MID: usize = 1;
pub const SKY_LOW: usize = 2;
pub const HAZE: usize = 3;
pub const CLOUD_LIT: usize = 5;
pub const CLOUD_SHADE: usize = 6;
pub const RIDGE_NEAR: usize = 9;
pub const RIDGE_FAR: usize = 10;
pub const SUN: usize = 14;
pub const MOONLIGHT: usize = 15;
pub const SHADE: usize = 16;
pub const BOUNCE: usize = 17;

/// The dark one of two; the light one comes after it.
pub const MEADOW: usize = 18;
pub const LUSH: usize = 20;
pub const DRY: usize = 22;
pub const WOOD: usize = 24;
pub const LITTER: usize = 26;
pub const SAND: usize = 28;
pub const ROCK: usize = 30;
pub const MARSH: usize = 32;
pub const PATH: usize = 34;

/// Linear, and in the last place how strong it is where that is asked.
pub type Tints = [[f32; 4]; ROOM];

/// A kind of place. What one has no block for, or no row, is as in the fair one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Fair, Ember, Frost, Rot }
impl Place { const ALL: [(Place, &str); 4] = [(Place::Fair, "fair"), (Place::Ember, "ember"), (Place::Frost, "frost"), (Place::Rot, "rot")]; }

struct Book { hours: Vec<(f32, f32)>, places: Vec<Vec<Tints>> }
static BOOK: OnceLock<Book> = OnceLock::new();

fn linear(c: f32) -> f32 { if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
fn mix(a: V3, b: V3, k: f32) -> V3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }
fn smooth(a: f32, b: f32, v: f32) -> f32 { let k = ((v - a) / (b - a)).clamp(0., 1.); k * k * (3. - 2. * k) }

/// What `final.wgsl` makes of a colour of the scene in the middle of the picture under the land's grade, which leaves hues alone.
pub fn lens(c: V3) -> V3 {
    let c = c.map(|v| v * 1.25);
    let (top, low) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let kept = c.map(|v| v * (1. + top * 0.12) / (1. + top * 0.62));
    let k = smooth(0.5, 1.6, top) * (1. - smooth(0.15, 0.4, low / top.max(0.001)));
    let c = mix(c.map(|v| v * (1. + v * 0.12) / (1. + v * 0.62)), kept, k);
    let m = c[0].max(c[1]).max(c[2]);
    if m <= 0.8 { c } else { c.map(|v| v * (0.8 + 0.19 * (1. - ((0.8 - m) / 0.19).exp())) / m) }
}
/// What the scene must hold for a colour to stand on the screen.
fn before(seen: V3) -> V3 {
    // Nothing gets quite as far as white.
    let want = seen.map(|v| v.clamp(1e-4, 0.96));
    let mut c = want;
    for _ in 0..60 { let is = lens(c); for i in 0..3 { c[i] = (c[i] * (want[i] / is[i]).clamp(0.5, 2.)).min(12.); } }
    c
}

/// `#rrggbb` or `#rrggbb*2.5`.
fn colour(s: &str, how: As) -> Option<[f32; 4]> {
    let (hex, much) = s.split_once('*').map_or((s, Some(1.)), |(h, m)| (h, m.parse::<f32>().ok()));
    let (hex, much) = (hex.strip_prefix('#').filter(|h| h.len() == 6)?, much.filter(|m| m.is_finite() && *m >= 0.)?);
    let n = u32::from_str_radix(hex, 16).ok()?;
    let c = [n >> 16, n >> 8 & 255, n & 255].map(|v| linear(v as f32 / 255.));
    let c = match how { Seen => before(c), Light => c.map(|v| v * much), Stuff => c };
    Some([c[0], c[1], c[2], much])
}

fn read(text: &str) -> Result<Book, String> {
    let mut hours: Vec<(f32, f32)> = vec![];
    let mut rows: Vec<HashMap<usize, Vec<[f32; 4]>>> = vec![HashMap::new(); Place::ALL.len()];
    let mut place = 0;
    for (n, line) in text.lines().enumerate() {
        let wrong = |what: &str| format!("{}: {what}: {line}", n + 1);
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") { continue; }
        if let Some(p) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { place = Place::ALL.iter().position(|q| q.1 == p).ok_or_else(|| wrong("no such place"))?; continue; }
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default();
        let words: Vec<&str> = words.collect();
        if name == "hours" {
            for w in words { let (a, b) = w.split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).ok_or_else(|| wrong("no hours"))?; hours.push((a, b)); }
            if hours.windows(2).any(|w| w[0].0 > w[0].1 || w[0].1 >= w[1].0) || hours.len() < 2 || hours[hours.len() - 1].1 >= hours[0].0 + 24. { return Err(wrong("hours go up, the night last, on past 24")); }
            continue;
        }
        let k = NAMES.iter().position(|q| q.0 == name).ok_or_else(|| wrong("no such colour"))?;
        let mut all = words.iter().map(|w| colour(w, NAMES[k].1)).collect::<Option<Vec<_>>>().ok_or_else(|| wrong("a colour is #rrggbb or #rrggbb*2.5"))?;
        // The same all day.
        if all.len() == 1 { all = vec![all[0]; hours.len()]; }
        if all.len() != hours.len() { return Err(wrong("one colour, or one for each of the hours")); }
        if rows[place].insert(k, all).is_some() { return Err(wrong("said twice")); }
    }
    if let Some(n) = (0..NAMES.len()).find(|k| !rows[0].contains_key(k)) { return Err(format!("0: the fair place has no {}", NAMES[n].0)); }
    let places = rows.iter().map(|own| (0..hours.len()).map(|h| std::array::from_fn(|k| own.get(&k).or(rows[0].get(&k)).map_or([0.; 4], |r| r[h]))).collect()).collect();
    Ok(Book { hours, places })
}
/// Other colours than the ones built in, before there are any. For the viewer.
#[cfg_attr(not(feature = "look"), allow(dead_code))]
pub(crate) fn from_text(t: &str) -> Result<(), String> { let _ = BOOK.set(read(t)?); Ok(()) }

/// What things are coloured like that have a colour of their own, day and night, and nothing else.
pub fn stuff() -> Tints {
    let all = at(Place::Fair, 12., 0.);
    std::array::from_fn(|k| if NAMES.get(k).is_some_and(|n| matches!(n.1, Stuff)) { all[k] } else { [0.; 4] })
}
/// All the colours of a place at an hour, 0 to 24, with so much of the sky under cloud.
pub fn at(place: Place, hour: f32, cloud: f32) -> Tints {
    let book = BOOK.get_or_init(|| read(BUILT_IN).expect("tests read it"));
    let (n, hour) = (book.hours.len(), hour.rem_euclid(24.));
    let all = &book.places[Place::ALL.iter().position(|p| p.0 == place).unwrap_or(0)];
    // Each holds for a while, and goes over into the next. The last goes on past midnight.
    let hour = if hour < book.hours[0].0 { hour + 24. } else { hour };
    let k = (0..n).rev().find(|&k| hour >= book.hours[k].0).unwrap_or(0);
    let next = (k + 1) % n;
    let much = smooth(book.hours[k].1, book.hours[next].0 + if next == 0 { 24. } else { 0. }, hour);
    let mut t: Tints = std::array::from_fn(|i| std::array::from_fn(|c| all[k][i][c] + (all[next][i][c] - all[k][i][c]) * much));
    // A closed sky takes the colour out of the air, but leaves it blue.
    let shut = smooth(0.5, 1., cloud);
    for (i, (name, how)) in NAMES.iter().enumerate() {
        if *how == Stuff || name.starts_with("ridge") { continue; }
        let grey = 0.3 * t[i][0] + 0.6 * t[i][1] + 0.1 * t[i][2];
        let dull = [grey * 0.62, grey * 0.72, grey * 0.88];
        for c in 0..3 { t[i][c] += (dull[c] - t[i][c]) * 0.8 * shut; }
        if matches!(i, SUN | MOONLIGHT) { for c in 0..3 { t[i][c] *= 1. - 0.75 * shut; } }
        if *name == "glow" { t[i][3] *= 1. - shut; }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chroma(c: &[f32; 4]) -> f32 { let m = c[0].max(c[1]).max(c[2]); (m - c[0].min(c[1]).min(c[2])) / m.max(1e-6) }

    #[test]
    fn every_name_has_its_number_in_the_shader() {
        let wgsl = include_str!("shaders/common.wgsl");
        for (k, (name, _)) in NAMES.iter().enumerate() { let line = format!("const {}: i32 = {k};", name.to_uppercase()); assert!(wgsl.contains(&line), "common.wgsl has no `{line}`"); }
        assert!(NAMES.len() <= ROOM && wgsl.contains(&format!("array<vec4f, {ROOM}>")));
        for (k, name) in [(SKY_TOP, "sky_top"), (SKY_LOW, "sky_low"), (SKY_MID, "sky_mid"), (HAZE, "haze"), (CLOUD_LIT, "cloud_lit"), (CLOUD_SHADE, "cloud_shade"), (RIDGE_NEAR, "ridge_near"), (RIDGE_FAR, "ridge_far"), (SUN, "sun"), (MOONLIGHT, "moonlight"), (SHADE, "shade"), (BOUNCE, "bounce")] { assert_eq!(NAMES[k].0, name); }
    }
    #[test]
    fn a_colour_stands_on_the_screen_as_it_is_written() {
        for hex in ["#2f7fe0", "#10246a", "#ffb45a", "#eaf6ff", "#7fd040", "#ff6a48"] {
            let c = colour(hex, Seen).unwrap();
            let n = u32::from_str_radix(&hex[1..], 16).unwrap();
            let is = lens([c[0], c[1], c[2]]);
            for i in 0..3 { let want = linear((n >> (16 - 8 * i) & 255) as f32 / 255.).min(0.96); assert!((is[i].powf(1. / 2.2) - want.powf(1. / 2.2)).abs() < 0.02, "{hex}: {is:?}"); }
        }
    }
    /// The owner's one wish: blue sky, green grass, and no shadow that is only dark.
    #[test]
    fn above_nothing_is_grey() {
        for m in 0..24 * 12 {
            let hour = m as f32 / 12.;
            let t = at(Place::Fair, hour, 0.25);
            let (top, shade) = (&t[SKY_TOP], &t[SHADE]);
            assert!(chroma(shade) > 0.4 && shade[2] > shade[0], "grey shade at {hour}: {shade:?}");
            assert!(chroma(top) > 0.6 && top[2] > top[1], "a grey sky at {hour}: {top:?}");
        }
        let t = at(Place::Fair, 11., 0.25);
        for name in ["meadow_light", "lush_light", "dry_light", "wood_light"] { let c = t[NAMES.iter().position(|n| n.0 == name).unwrap()]; assert!(c[1] > c[0] && c[1] > 2. * c[2] && chroma(&c) > 0.6, "{name} is not green: {c:?}"); }
        // Warm light and cool shade.
        assert!(t[SUN][0] > 1.2 * t[SUN][2] && t[SHADE][2] > 1.3 * t[SHADE][0]);
    }
    #[test]
    fn one_hour_goes_over_into_the_next() {
        for p in Place::ALL { for m in 0..24 * 360 {
            let (a, b) = (at(p.0, m as f32 / 360., 0.2), at(p.0, (m + 1) as f32 / 360., 0.2));
            for (i, (a, b)) in a.iter().zip(&b).enumerate() { for c in 0..4 { assert!((a[c] - b[c]).abs() < 0.03, "{} jumps at {:.2} in {}", NAMES[i].0, m as f32 / 360., p.1); } }
        } }
    }
    #[test]
    fn what_is_written_wrong_is_named_by_its_line() {
        for (t, says) in [("hours 0-1 2-3\nsun red", "2:"), ("hours 0-1 2-3\nsan #ffffff", "2:"), ("hours 0-1 2-3\nsun #ffffff #ffffff #ffffff", "2:"), ("hours 3-1 4-5", "1:"), ("[nowhere]", "1:"), ("hours 0-1 2-3\nsun #ffffff", "0:")] { let e = read(t).err().unwrap(); assert!(e.starts_with(says), "{e}"); }
    }
}
