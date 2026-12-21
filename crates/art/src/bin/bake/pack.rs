//! Skyline packing and the atlas files.

use crate::raster::Frame;
use std::collections::HashMap;
use std::path::Path;

/// Where each size goes on a page `w` wide, one pixel apart, and how tall that page has to be.
fn skyline(sizes: &[(usize, usize)], w: usize) -> (Vec<(usize, usize)>, usize) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| (usize::MAX - sizes[i].1, usize::MAX - sizes[i].0, i));
    let (mut line, mut out, mut tall) = (vec![(1usize, 1usize, w - 1)], vec![(0, 0); sizes.len()], 0);
    for i in order {
        let (bw, bh) = (sizes[i].0 + 1, sizes[i].1 + 1);
        let mut best: Option<(usize, usize, usize)> = None;
        for k in 0..line.len() {
            let x = line[k].0;
            if x + bw > w { break; }
            let y = line[k..].iter().take_while(|s| s.0 < x + bw).map(|s| s.1).max().unwrap();
            if best.is_none_or(|b| (y + bh, x) < (b.0, b.1)) { best = Some((y + bh, x, y)); }
        }
        let (top, x, y) = best.expect("wider than the page");
        out[i] = (x, y);
        tall = tall.max(top);
        let mut next = Vec::with_capacity(line.len() + 2);
        for &(sx, sy, sw) in &line {
            if sx < x { next.push((sx, sy, sw.min(x - sx))); }
            if sx <= x && x < sx + sw { next.push((x, top, bw)); }
            if sx + sw > x + bw { let l = sx.max(x + bw); next.push((l, sy, sx + sw - l)); }
        }
        next.sort_by_key(|s| s.0);
        next.dedup_by(|b, a| if a.1 == b.1 { a.2 += b.2; true } else { false });
        line = next;
    }
    (out, tall)
}

/// Packs the frames, in table order, into color.png, shape.png and atlas.bin. Says how big the page came out.
pub fn write(dir: &Path, frames: &[Frame]) -> std::io::Result<(usize, usize, usize)> {
    let mut seen: HashMap<(&Vec<[u8; 4]>, &Vec<[u8; 4]>, usize), usize> = HashMap::new();
    let mut unique: Vec<&Frame> = vec![];
    let which: Vec<usize> = frames.iter().map(|f| *seen.entry((&f.color, &f.aux, f.w)).or_insert_with(|| { unique.push(f); unique.len() - 1 })).collect();
    let sizes: Vec<(usize, usize)> = unique.iter().map(|f| (f.w, f.h)).collect();
    let (w, h, places) = [(2048, 2048), (4096, 2048), (4096, 4096)].into_iter().find_map(|(w, most)| {
        let (p, h) = skyline(&sizes, w);
        (h <= most).then(|| (w, h.next_multiple_of(64), p))
    }).expect("the atlas does not fit 4096 x 4096");
    let (mut color, mut aux) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
    for (f, &(x, y)) in unique.iter().zip(&places) {
        for (i, (c, a)) in f.color.iter().zip(&f.aux).enumerate() {
            let o = ((y + i / f.w) * w + x + i % f.w) * 4;
            color[o..o + 4].copy_from_slice(c);
            aux[o..o + 4].copy_from_slice(a);
        }
    }
    let mut table = Vec::with_capacity(frames.len() * 12);
    for (f, &u) in frames.iter().zip(&which) {
        let (x, y) = places[u];
        for n in [x as i32, y as i32, f.w as i32, f.h as i32, f.ax, f.ay] { table.extend((n as u16).to_le_bytes()); }
    }
    // Written beside the real thing and moved over it, so whoever is reading never sees half an atlas.
    let mut pages = crate::parallel(2, |i| png(w, h, [&color, &aux][i]));
    let aux = pages.pop().unwrap();
    for (name, bytes) in [("color.png", pages.pop().unwrap()), ("shape.png", aux), ("atlas.bin", table)] {
        let part = dir.join(format!("{name}.part"));
        std::fs::write(&part, bytes)?;
        std::fs::rename(part, dir.join(name))?;
    }
    Ok((w, h, unique.len()))
}

/// With 256 colours or fewer, a page is stored as a palette and an index: the art keeps to one, so its page always is.
pub fn png(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    let mut colors: Vec<[u8; 4]> = vec![];
    let mut index: HashMap<[u8; 4], u8> = HashMap::new();
    let mut last = ([0u8; 4], 0u8);
    let small: Option<Vec<u8>> = rgba.as_chunks::<4>().0.iter().map(|c| {
        if colors.is_empty() || *c != last.0 {
            if !index.contains_key(c) { if colors.len() == 256 { return None; } index.insert(*c, colors.len() as u8); colors.push(*c); }
            last = (*c, index[c]);
        }
        Some(last.1)
    }).collect();
    // Every filter is tried and the smallest file kept: the pages are the bulk of the web download.
    use png::Filter::*;
    let encode = |filter: png::Filter| {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::High);
        e.set_filter(filter);
        if small.is_some() {
            e.set_color(png::ColorType::Indexed);
            e.set_palette(colors.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>());
            e.set_trns(colors.iter().map(|c| c[3]).collect::<Vec<u8>>());
        } else { e.set_color(png::ColorType::Rgba); }
        e.write_header().unwrap().write_image_data(small.as_deref().unwrap_or(rgba)).unwrap();
        out
    };
    crate::parallel(7, |i| encode([NoFilter, Sub, Up, Avg, Paeth, Adaptive, MinEntropy][i])).into_iter().min_by_key(Vec::len).unwrap()
}
