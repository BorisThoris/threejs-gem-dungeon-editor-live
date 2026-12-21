//! Bakes every sprite in the table: `bake` writes the atlas into assets/, `bake sheet <dir> <name>...` draws contact
//! sheets, `bake board <dir> <title> <name>...` puts small things side by side, `bake stand`
//! lines figures up to scale, `bake tiles` shows surfaces and `bake hands` the first-person frames on their screen.
//! `bake grains <dir> <Figure>...` shows figures as the game builds them.
//!
//! The models are `gem_matter`'s. To add a sprite: a figure there and a row of the same name in `gem_art`'s table.

mod ether;
mod glyphs;
mod grains;
mod hands;
mod holes;
mod pack;
mod raster;
mod sheet;
mod surfaces;

use gem_art::{SPECS, Sprite};
use gem_matter::{Act, Figure};
use raster::{Eye, Frame, Shot};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One frame of one animation, in every direction the sprite has.
fn make(s: Sprite, a: usize, f: usize) -> Vec<Frame> {
    let spec = s.spec();
    let an = &spec.anims[a];
    match s {
        Sprite::HandSword | Sprite::HandSpear | Sprite::HandAxe | Sprite::HandPistol | Sprite::HandBlunderbuss | Sprite::HandShove | Sprite::HandLantern => return vec![hands::frame(s, an.name, f, an.frames as usize)],
        Sprite::CrackFace => return vec![holes::crack()],
        Sprite::Scorch => return vec![ether::scorch(a)],
        Sprite::Writing => return vec![glyphs::build("chalk")],
        Sprite::Glyph => return vec![glyphs::build(an.name)],
        _ if s as u16 >= Sprite::FloorTimber as u16 => return vec![surfaces::build(s)],
        _ => {}
    }
    let mut m = shot(s, an.name, f, an.frames as usize);
    (0..spec.dirs).map(|d| raster::render(&mut m, d as f32 * FRAC_PI_4 + if matches!(s, Sprite::Stairs | Sprite::Flag) { 0. } else { FRAC_PI_2 })).collect()
}
/// The figure a sprite is a picture of, by name, and what it is doing.
fn figure(s: Sprite, anim: &str) -> (Figure, Act) {
    use Sprite::*;
    let name = format!("{s:?}");
    let nth = || anim[1..].parse::<usize>().unwrap_or(0);
    let f = match s {
        Potion => Figure::Potion0.look(nth()),
        _ => *Figure::ALL.iter().find(|f| format!("{f:?}") == name).unwrap_or_else(|| panic!("no figure for {name}")),
    };
    let act = if anim == "dead" { Act::Dead } else { Act::Idle };
    (f, act)
}
fn shot(s: Sprite, anim: &str, f: usize, n: usize) -> Shot {
    use Sprite::*;
    let mut m = Shot::default();
    if s == Stairs { holes::stairs(&mut m); (m.eye, m.below, m.flush) = (Eye::front(0.7), true, Some(0.01)); return m; }
    if s == Flag { holes::flag(&mut m, anim); (m.eye, m.below, m.outline) = (Eye::Above, true, false); return m; }
    let (who, act) = figure(s, anim);
    m.flames = true;
    // A bomb on a shelf is not lit.
    m.lit = s != Bomb;
    gem_matter::figure(&mut m, who, act, f as f32 / n as f32);
    let zoom = gem_matter::scale(who);
    m.eye = match s {
        Snare => Eye::Above,
        Torch | Crown | Vagrant | Robber | Ratcatcher | Courier | Pilgrim => Eye::Front { peek: 0., zoom },
        _ => Eye::front(0.35),
    };
    m.outline = s != Snare;
    m.grounded = s != Torch;
    m
}

/// Runs `job(0..n)` on up to six threads and returns the results in order.
pub fn parallel<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(n)));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |c| c.get()).min(6) {
        s.spawn(|| loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n { break; }
            let out = job(i);
            done.lock().unwrap().push((i, out));
        });
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let named = |from: usize| -> Vec<Sprite> { args[from..].iter().map(|n| *Sprite::ALL.iter().find(|s| s.spec().name == n).unwrap_or_else(|| panic!("no sprite called {n}"))).collect() };
    match args.first().map(String::as_str) {
        Some("sheet") => for s in named(2) { sheet::sheet(Path::new(&args[1]), s); },
        Some("lineup") => sheet::lineup(Path::new(&args[1]), &args[2], &args[3], &named(4)),
        Some("board") => sheet::board(Path::new(&args[1]), &args[2], &named(3)),
        Some("stand") => sheet::stand(Path::new(&args[1]), &args[2], &args[3], &named(4)),
        Some("tiles") => sheet::tiles(Path::new(&args[1]), &args[2], &named(3)),
        Some("hands") => sheet::hands(Path::new(&args[1]), &named(2)),
        Some("grains") => for n in &args[2..] { grains::sheet(Path::new(&args[1]), n); },
        _ => atlas(),
    }
}

/// What only the interface draws, flat: its normals, depth and glow would only weigh down the download.
fn flat(s: Sprite) -> bool { (s as u16) < Sprite::Flag as u16 || s == Sprite::Torch }

fn atlas() {
    let start = std::time::Instant::now();
    let jobs: Vec<(Sprite, usize, usize)> = Sprite::ALL.iter().flat_map(|&s| s.spec().anims.iter().enumerate().flat_map(move |(a, an)| (0..an.frames as usize).map(move |f| (s, a, f)))).collect();
    let made = parallel(jobs.len(), |i| make(jobs[i].0, jobs[i].1, jobs[i].2));
    // The table goes sprite, anim, direction, frame; the jobs came out sprite, anim, frame with all directions together.
    let (mut frames, mut i) = (vec![], 0);
    for (s, &sprite) in SPECS.iter().zip(Sprite::ALL) { for an in s.anims {
        let of = &made[i..i + an.frames as usize];
        for d in 0..s.dirs as usize { for (f, dirs) in of.iter().enumerate() {
            let mut frame = dirs[d].clone();
            if flat(sprite) { frame.aux.fill([0; 4]); }
            assert!(frame.w > 0, "{} {} {f} facing {d} came out empty", s.name, an.name);
            frames.push(frame);
        } }
        i += an.frames as usize;
    } }
    let traced = start.elapsed();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let (w, h, unique) = pack::write(&dir, &frames).expect("write assets/");
    let ink: usize = frames.iter().map(|f| f.w * f.h).sum();
    println!("{} frames ({unique} different, {} kpx) on {w} x {h}; traced in {traced:.1?}, all in {:.1?}", frames.len(), ink / 1000, start.elapsed());
}
