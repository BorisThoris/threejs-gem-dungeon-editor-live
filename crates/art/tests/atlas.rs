//! The baked atlas against the sprite table: `Atlas::load` itself checks that their lengths agree.

use gem_art::*;
use std::collections::HashSet;

/// Every frame of every sprite, with what to call it when it is wrong.
fn frames(atlas: &Atlas) -> impl Iterator<Item = (Sprite, String, Rect)> + '_ {
    Sprite::ALL.iter().flat_map(move |&s| {
        let spec = s.spec();
        spec.anims.iter().enumerate().flat_map(move |(k, a)| (0..spec.dirs as usize).flat_map(move |d| (0..a.frames as usize).map(move |f| (s, format!("{}/{} dir {d} frame {f}", spec.name, a.name), atlas.rect(s, k, d, f)))))
    })
}

#[test]
fn every_frame_has_a_picture() {
    let atlas = Atlas::load();
    assert_eq!(atlas.color.len(), (atlas.w * atlas.h * 4) as usize);
    assert_eq!(atlas.aux.len(), atlas.color.len());
    assert!(atlas.w.max(atlas.h) <= 4096, "phones stop at 4096");
    for (_, name, r) in frames(&atlas) {
        assert!(r.w > 0 && r.h > 0, "{name} is empty");
        assert!((r.x + r.w) as u32 <= atlas.w && (r.y + r.h) as u32 <= atlas.h, "{name} runs off the page");
        let alpha = |x: u16, y: u16| atlas.color[((r.y + y) as usize * atlas.w as usize + (r.x + x) as usize) * 4 + 3];
        let full = (0..r.h).flat_map(|y| (0..r.w).map(move |x| (x, y))).map(|(x, y)| alpha(x, y)).inspect(|&a| assert!(a == 0 || a == 255, "{name} is half transparent")).filter(|&a| a > 0).count();
        assert!(full >= 6, "{name} has only {full} pixels");
    }
}

#[test]
fn surfaces_tile() {
    let atlas = Atlas::load();
    for (s, name, r) in frames(&atlas).filter(|f| (Sprite::FloorTimber as usize..=Sprite::CeilBone as usize).contains(&(f.0 as usize))) {
        let tall = if (Sprite::WallTimber as usize..=Sprite::WallBone as usize).contains(&(s as usize)) { 128 } else { 256 };
        assert_eq!((r.w, r.h), (256, tall), "{name}");
        for y in 0..r.h { for x in 0..r.w { assert_eq!(atlas.color[((r.y + y) as usize * atlas.w as usize + (r.x + x) as usize) * 4 + 3], 255, "{name} has a hole at {x}, {y}"); } }
    }
}

#[test]
fn sprites_keep_to_a_small_palette() {
    let atlas = Atlas::load();
    let mut used = HashSet::new();
    for (_, _, r) in frames(&atlas).filter(|f| (f.0 as usize) < Sprite::FloorTimber as usize) {
        for y in 0..r.h { for x in 0..r.w {
            let i = ((r.y + y) as usize * atlas.w as usize + (r.x + x) as usize) * 4;
            if atlas.color[i + 3] > 0 { used.insert([atlas.color[i], atlas.color[i + 1], atlas.color[i + 2]]); }
        } }
    }
    println!("{} colours", used.len());
    assert!(used.len() <= 240, "{} colours: something is not drawing from the ramps", used.len());
}

#[test]
fn the_download_stays_small() {
    // The pages are most of the web build. Hands still come as pictures; once they are figures this can drop to 1.2 MB.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let bytes: u64 = ["color.png", "shape.png", "atlas.bin"].iter().map(|n| std::fs::metadata(dir.join(n)).unwrap().len()).sum();
    assert!(bytes < 1_600_000, "the atlas is {bytes} bytes");
}

#[test]
fn the_interface_sprites_carry_no_shape() {
    let atlas = Atlas::load();
    for (_, name, r) in frames(&atlas).filter(|f| (f.0 as usize) < Sprite::Flag as usize || f.0 == Sprite::Torch) {
        for y in 0..r.h { for x in 0..r.w {
            let i = ((r.y + y) as usize * atlas.w as usize + (r.x + x) as usize) * 4;
            assert_eq!(atlas.aux[i..i + 4], [0; 4], "{name} has a shape at {x}, {y}");
        } }
    }
}
