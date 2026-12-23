//! Draws floors to look at: `cargo run --release -p gem_core --example floors -- <folder> <first seed> <how many> [depth]`.
//! Three PNGs per floor, eight pixels to a tile: what is where, lit where something burns; (-h) how high the ceilings are,
//! with a line at every step of the ground; and (-g) what the ground is like (`gem_core::nature`): blue where it is wet, red where
//! it is hot, yellow for ore and green for ether, faint through the rock. The rooms' names go to the terminal, and what each is most of.
use gem_core::delve::{lit, measure, rate};
use gem_core::map::*;

const S: i32 = 8;
struct Page { w: i32, h: i32, px: Vec<u8> }
impl Page {
    fn dot(&mut self, x: i32, y: i32, c: [u8; 3]) { if x >= 0 && y >= 0 && x < self.w && y < self.h { let i = ((y * self.w + x) * 3) as usize; self.px[i..i + 3].copy_from_slice(&c); } }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) { for y in y..y + h { for x in x..x + w { self.dot(x, y, c); } } }
    fn disc(&mut self, x: f32, y: f32, r: f32, c: [u8; 3]) {
        let (px, py) = (x * S as f32, y * S as f32);
        for y in (py - r) as i32..=(py + r) as i32 { for x in (px - r) as i32..=(px + r) as i32 { if (x as f32 + 0.5 - px).hypot(y as f32 + 0.5 - py) <= r { self.dot(x, y, c); } } }
    }
    fn number(&mut self, x: i32, y: i32, n: usize) {
        const F: [u16; 10] = [0b111101101101111, 0b010110010010111, 0b111001111100111, 0b111001111001111, 0b101101111001001, 0b111100111001111, 0b111100111101111, 0b111001001001001, 0b111101111101111, 0b111101111001111];
        for (k, d) in n.to_string().bytes().enumerate() { for b in 0..15 { if F[(d - b'0') as usize] >> (14 - b) & 1 == 1 { self.rect(x + k as i32 * 8 + b % 3 * 2, y + b / 3 * 2, 2, 2, [255, 255, 255]); } } }
    }
    fn save(&self, path: String) {
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&self.px).unwrap();
    }
}

/// Ceilings from blue (low) to white (high); the ground's steps as lines, warm where it rises and cold where it sinks.
fn heights(f: &Floor) -> Page {
    let mut p = Page { w: f.w * S, h: f.h * S, px: vec![0; (f.w * f.h * S * S * 3) as usize] };
    for y in 0..f.h { for x in 0..f.w {
        let i = (y * f.w + x) as usize;
        if !f.tiles[i].open() { continue; }
        let c = ((f.ceil[i] - 2.4) / 2.2 * 200.) as i32;
        p.rect(x * S, y * S, S, S, [(c + 10).clamp(0, 255) as u8, (c + 25).clamp(0, 255) as u8, (c / 2 + 90).clamp(0, 255) as u8]);
        let g = f.ground[i];
        if g != 0. { p.rect(x * S + 2, y * S + 2, 4, 4, if g > 0. { [90 + (g * 220.) as u8, 60, 20] } else { [10, 60, 90 + (-g * 200.) as u8] }); }
        if f.ground[i + 1] != g && f.tiles[i + 1].open() { p.rect(x * S + S - 1, y * S, 1, S, [255, 60, 60]); }
        if f.ground[i + f.w as usize] != g && f.tiles[i + f.w as usize].open() { p.rect(x * S, y * S + S - 1, S, 1, [255, 60, 60]); }
    } }
    p
}

fn ground(f: &Floor) -> Page {
    let mut p = Page { w: f.w * S, h: f.h * S, px: vec![0; (f.w * f.h * S * S * 3) as usize] };
    for y in 0..f.h { for x in 0..f.w {
        let (i, n) = ((y * f.w + x) as usize, f.nature.has(x as f32, y as f32));
        let lit = if f.tiles[i].open() { 1. } else { 0.4 };
        let c = std::array::from_fn(|k| ((40. + [[20., 90., 255.], [255., 50., 20.], [190., 170., 0.], [0., 210., 90.]].iter().zip(n).map(|(c, n)| c[k] * n * n).sum::<f32>()) * lit).min(255.) as u8);
        p.rect(x * S, y * S, S, S, c);
        if f.tiles[i] == Tile::Water { p.rect(x * S + 2, y * S + 2, 4, 4, [230, 240, 255]); }
    } }
    for t in f.things.iter().filter(|t| t.kind == ThingKind::Vein) { p.disc(t.x, t.y, 5., [0, 0, 0]); p.disc(t.x, t.y, 4., [60, 255, 230]); }
    for r in &f.rooms { p.number(r.x * S - 6, r.y * S - 24, r.id); }
    p
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, from, many) = (&a[1], a[2].parse::<u32>().unwrap(), a[3].parse::<u32>().unwrap());
    let depths = a.get(4).map_or(vec![1, 2, 3], |d| vec![d.parse().unwrap()]);
    for seed in from..from + many { for &depth in &depths {
        let f = Floor::generate(seed, depth, Options::default());
        let light = lit(&f);
        let mut p = Page { w: f.w * S, h: f.h * S, px: vec![0; (f.w * f.h * S * S * 3) as usize] };
        for y in 0..f.h { for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            let mut c = match f.tiles[i] {
                Tile::Void => [8, 8, 12],
                Tile::Wall => if f.tiles.get(i + f.w as usize).is_some_and(|t| t.open()) { [105, 98, 118] } else { [52, 48, 62] },
                Tile::Water => [40, 80, 130],
                Tile::Floor => [96, 90, 84],
            };
            if f.tiles[i].open() && !light[i] { c = c.map(|v| (v as f32 * 0.5) as u8); }
            if f.tiles[i].open() && light[i] { c[0] = c[0].saturating_add(30); c[1] = c[1].saturating_add(18); }
            p.rect(x * S, y * S, S, S, c);
            // What it is laid with, to the square.
            if f.tiles[i] == Tile::Floor { for v in 0..S { for u in 0..S {
                let c: [i32; 3] = match f.laid_at(x as f32 + (u as f32 + 0.5) / S as f32, y as f32 + (v as f32 + 0.5) / S as f32) { Biome::Timber => [128, 92, 56], Biome::Stone => [112, 112, 120], Biome::Moss => [76, 116, 66], Biome::Cistern => [64, 108, 128], Biome::Ember => [138, 66, 52], Biome::Bone => [146, 138, 112] };
                p.dot(x * S + u, y * S + v, c.map(|c| (if light[i] { c + 24 } else { c * 3 / 5 }) as u8));
            } } }
        } }
        for d in &f.doors {
            let c = match d.kind { DoorKind::Door => [170, 110, 50], DoorKind::Vault => [230, 200, 60], DoorKind::Crack => [220, 60, 220], DoorKind::Arch => continue };
            if d.across { p.rect(d.x * S + 2, d.y * S, 4, S * 2, c) } else { p.rect(d.x * S, d.y * S + 2, S * 2, 4, c) }
        }
        for t in &f.things {
            use ThingKind::*;
            // What hangs on a wall is drawn on the wall.
            let (x, y) = if is_hung(t.kind) { (((t.x - t.out().0 * 0.3) * S as f32) as i32, ((t.y - t.out().1 * 0.3) * S as f32) as i32) } else { ((t.x * S as f32) as i32, (t.y * S as f32) as i32) };
            match t.kind {
                Pillar => p.disc(t.x, t.y, 3.4, [190, 190, 200]), Statue => p.disc(t.x, t.y, 3.4, [150, 170, 210]), Barrel => p.disc(t.x, t.y, 3.4, [190, 120, 50]),
                Crate => p.rect(x - 3, y - 3, 7, 7, [200, 150, 80]), Table => p.rect(x - 4, y - 2, 8, 5, [150, 90, 40]), Urn => p.disc(t.x, t.y, 2.4, [200, 110, 90]),
                Gem => { p.disc(t.x, t.y, 3.6, [0, 0, 0]); p.disc(t.x, t.y, 3., [60, 255, 230]) } Chest => p.rect(x - 3, y - 2, 7, 5, [255, 215, 60]), Key => { p.disc(t.x, t.y, 3.8, [0, 0, 0]); p.disc(t.x, t.y, 3., [255, 255, 60]) }
                Brazier => p.disc(t.x, t.y, 3.4, if t.on { [255, 140, 20] } else { [90, 60, 60] }), Torch => p.rect(x - 1, y - 1, 3, 4, [255, 170, 30]),
                Banner => p.rect(x - 2, y - 2, 5, 5, [170, 40, 50]), Shelf => p.rect(x - 3, y - 3, 6, 6, [120, 80, 40]), Writing => p.rect(x - 2, y - 1, 5, 2, [230, 230, 230]), Vein => p.rect(x - 2, y - 2, 4, 4, [60, 255, 230]),
                Spikes => for k in 0..3 { p.rect(x - 3 + k * 3, y - 2, 1, 5, [240, 240, 240]); }, Dart => p.rect(x - 2, y - 2, 4, 4, [230, 60, 60]), Flag => p.rect(x - 3, y - 3, 7, 7, [60, 50, 50]),
                Stairs => p.rect(x - 6, y - 6, 12, 12, [255, 255, 255]), Nest => p.disc(t.x, t.y, 3.4, [200, 70, 200]), Font => p.disc(t.x, t.y, 3.8, [90, 170, 255]),
                Lectern => p.rect(x - 2, y - 3, 5, 6, [250, 230, 180]), Plate => p.rect(x - 3, y - 3, 7, 7, [180, 200, 160]), Plinth => { p.rect(x - 4, y - 4, 8, 8, [220, 220, 220]); p.disc(t.x, t.y, 2.6, [60, 255, 230]) }
                Stand => p.rect(x - 3, y - 3, 7, 6, [220, 180, 240]), Shopkeeper => p.disc(t.x, t.y, 3.4, [240, 120, 240]),
                Rubble => { p.rect(x - 3, y, 2, 2, [180, 175, 170]); p.rect(x, y - 2, 3, 3, [150, 145, 140]); p.rect(x + 1, y + 2, 2, 2, [170, 165, 160]) } Bones => { p.rect(x - 3, y, 6, 1, [240, 235, 210]); p.rect(x, y - 2, 1, 5, [240, 235, 210]) }
                Web => for k in -3..=3 { p.dot(x + k, y + k, [220, 220, 230]); p.dot(x + k, y - k, [220, 220, 230]); }, Mushroom => p.disc(t.x, t.y, 1.8, [230, 120, 160]), Sporecap => p.disc(t.x, t.y, 2.6, [255, 90, 60]), _ => {}
            }
        }
        for m in &f.spawns {
            let (c, r) = match m.kind { MobKind::Warden => ([255, 0, 0], 6.), MobKind::Sentry => ([255, 60, 0], 4.5), MobKind::Bonehand => ([255, 255, 255], 3.), MobKind::Keeper => ([255, 0, 120], 5.), MobKind::Toad => ([90, 230, 60], 2.5), MobKind::Rat => ([150, 130, 110], 2.), MobKind::Bats => ([110, 60, 160], 2.8), _ => ([255, 240, 160], 2.2) };
            p.disc(m.x, m.y, r + 1.2, [0, 0, 0]);
            p.disc(m.x, m.y, r, c);
        }
        p.disc(f.start.0, f.start.1, 5., [0, 0, 0]);
        p.disc(f.start.0, f.start.1, 4., [0, 255, 0]);
        for r in &f.rooms { p.number(r.x * S - 6, r.y * S - 24, r.id); }
        p.save(format!("{dir}/{seed}-{depth}.png"));
        heights(&f).save(format!("{dir}/{seed}-{depth}-h.png"));
        ground(&f).save(format!("{dir}/{seed}-{depth}-g.png"));
        let m = measure(&f);
        println!("{seed}-{depth} {}x{} score {:.1} {m:?}", f.w, f.h, rate(&f, &m));
        println!("   {}", f.rooms.iter().map(|r| format!("{}:{:?}/{}", r.id, r.kind, r.name)).collect::<Vec<_>>().join(", "));
        println!("   {}", f.rooms.iter().map(|r| format!("{} {:?} {} at {},{}", r.id, r.biome, f.room_bent(r.id).map_or("-", |b| b.name()), r.x + r.w / 2, r.y + r.h / 2)).chain(f.made.iter().map(|m| format!("{} is a {}", m.room, m.what.name()))).collect::<Vec<_>>().join(", "));
    } }
}
