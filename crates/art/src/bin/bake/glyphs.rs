//! Marks drawn by hand, flat over a plate or chalked on a wall: `#` burns, `+` is its fading edge. The middle character is the anchor.

use gem_matter::palette::{GEM, LINEN, mat};
use crate::raster::{Frame, Px, finish};
use gem_matter::sdf::v;

const RUNES: [&str; 4] = [
    "....+#+....|...+###+...|..##.#.##..|.##..#..##.|.#.+###+.#.|....###....|.#..+#+..#.|.##..#..##.|...+.#.+...|.....#.....",
    ".+#######+.|.#.......#.|.#..+#+..#.|....###....|..+#####+..|....###....|.#..+#+..#.|.#...#...#.|.##..#..##.|.....#.....",
    "+#.......#+|.##.....##.|..##...##..|...##.##...|....###....|...##.##...|..##...##..|.##..#..##.|+#..###..#+|.....#.....",
    "...+###+...|..##...##..|.##..#..##.|.#..###..#.|.#...#...#.|.#...#...#.|.##..#..##.|..##.#.##..|...+.#.+...|...#####...",
];

/// Chalk on a wall, at the height of a hand: tallies, words worn to strokes, a crossed-out gem.
const CHALK: &str = "#.#.#.#+...##.#.+#..#..|#.#.#.#.#..#..##.#.#.#.|#.#+#.#.#..##.#..#.#.+#|.+........+............|.#.##..#.##.#.#..#+....|##.#.#.#..#.##.##.#.#..|#+.#.#.##.+.#.#.#...#..|.......+...............|#.+...#..##.#.#.....+..|.#.#.#..#.#.##.#...#...|..#.#...#.+.#..#...+#..|.#.#.#.............#...";

/// Doubled, with the stairs of a slope cut to fit the finer grid.
fn twice(art: &[String]) -> Vec<String> {
    let at = |x: i32, y: i32| usize::try_from(y).ok().and_then(|y| art.get(y)).and_then(|r| r.as_bytes().get(usize::try_from(x).ok()?)).copied().unwrap_or(b'.');
    (0..art.len() as i32 * 2).map(|y| (0..art[0].len() as i32 * 2).map(|x| {
        let (i, j) = (x / 2, y / 2);
        // The neighbours this quarter touches, and the ones it does not.
        let (side, over) = (if x % 2 == 0 { -1 } else { 1 }, if y % 2 == 0 { -1 } else { 1 });
        let (a, b, c, d) = (at(i + side, j), at(i, j + over), at(i - side, j), at(i, j - over));
        (if a == b && a != c && b != d { a } else { at(i, j) }) as char
    }).collect()).collect()
}

pub fn build(name: &str) -> Frame {
    let wall = name == "chalk";
    let art: Vec<String> = if wall { CHALK.split('|').map(String::from).collect() } else if let Some(n) = name.strip_prefix("rune") { RUNES[n.parse::<usize>().unwrap()].split('|').map(String::from).collect() } else {
        // Pips as on a die: three columns, three rows.
        let n: usize = name[3..].parse().unwrap();
        let on = [&[4usize][..], &[2, 6], &[2, 4, 6], &[0, 2, 6, 8], &[0, 2, 4, 6, 8], &[0, 2, 3, 5, 6, 8]][n - 1];
        (0..11usize).map(|y| (0..15usize).map(|x| {
            let (dx, dy) = ((x % 6) as i32 - 1, (y % 4) as i32 - 1);
            if x % 6 < 3 && y % 4 < 3 && on.contains(&(y / 4 * 3 + x / 6)) { if dx.abs() + dy.abs() < 2 { '#' } else { '+' } } else { '.' }
        }).collect()).collect()
    };
    let art = twice(&art);
    let (w, h) = (art[0].len(), art.len());
    let ink = if wall { mat(LINEN).glow(0.12) } else { mat(GEM).glow(1.) };
    let grid: Vec<Option<Px>> = art.iter().flat_map(|row| row.chars().map(move |c| {
        let step = match c { '#' => 3, '+' => 1, _ => return None };
        Some(Px { part: 0, mat: ink, step, fine: false, n: v(0., 0., 1.), out: 0., near: 0., rgb: None })
    })).collect();
    finish(&grid, w, h, w as i32 / 2, if wall { 56 } else { h as i32 / 2 }, false)
}
