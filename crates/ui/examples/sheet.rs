//! Draws every screen of the interface to PNG, without a GPU: `cargo run -p gem_ui --example sheet -- [folder] [filter]`.
#[path = "shared/stage.rs"]
mod stage;
use gem_ui as ui_api;
use gem_ui::*;

fn blend(dst: &mut [u8], s: [u8; 4], c: [u8; 4]) {
    let a = s[3] as u32 * c[3] as u32 / 255;
    for i in 0..3 { let v = s[i] as u32 * c[i] as u32 / 255; dst[i] = ((v * a + dst[i] as u32 * (255 - a)) / 255) as u8; }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_else(|| "D:/agent-work/gem-dungeon/2026-12-21-pixel-rework/ui".into());
    let only = args.next().unwrap_or_default();
    std::fs::create_dir_all(&dir).unwrap();
    let (atlas, real) = stage::atlas();
    println!("atlas: {}", if real { "baked" } else { "stand-in" });
    let (sw, sh, sheet) = Ui::sheet();
    if only.is_empty() { save(&format!("{dir}/_sheet.png"), sw, sh, &sheet, 2); }
    let sizes: &[(u32, u32)] = if only.is_empty() { &[(640, 360), (480, 270), (360, 640)] } else { &[(640, 360), (480, 270), (854, 360), (360, 640)] };
    for &(w, h) in sizes { for mut sc in stage::scenes() {
        if !sc.name.contains(&only) { continue; }
        let mut ui = Ui::new(&atlas);
        let mut out = UiFrame::default();
        stage::play(&mut ui, &mut sc, w as f32, h as f32, &mut out, |_, _| {});
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h { for x in 0..w {
            // Something like lit flagstones, so the readout is judged over a busy, mid-dark floor.
            let d = ((x as f32 - w as f32 / 2.).hypot((y as f32 - h as f32 / 2.) * 1.3) / (h as f32 * 0.62)).min(1.);
            let joint = y % 15 == 0 || (x + (y / 15) % 2 * 10) % 20 == 0;
            let v = (if joint { 40. } else { 84. + ((x / 20 * 7 + y / 15 * 13) % 5) as f32 * 6. }) * (1. - d * 0.8);
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[(v * 1.1) as u8, (v * 0.92) as u8, (v * 0.86) as u8, 255]);
        } }
        for q in &out.quads {
            let (tw, th, tex): (u32, u32, &[u8]) = match q.tex { Tex::Sheet => (sw, sh, &sheet), Tex::Atlas => (atlas.w, atlas.h, &atlas.color), Tex::Map => (out.map.w, out.map.h, &out.map.rgba) };
            for y in q.y.max(0.) as u32..((q.y + q.h).min(h as f32).max(0.)) as u32 { for x in q.x.max(0.) as u32..((q.x + q.w).min(w as f32).max(0.)) as u32 {
                let u = q.src[0] + (x as f32 + 0.5 - q.x) / q.w * q.src[2];
                let v = q.src[1] + (y as f32 + 0.5 - q.y) / q.h * q.src[3];
                let i = ((v as u32).min(th - 1) * tw + (u as u32).min(tw - 1)) as usize * 4;
                let d = ((y * w + x) * 4) as usize;
                blend(&mut px[d..d + 4], [tex[i], tex[i + 1], tex[i + 2], tex[i + 3]], q.color);
            } }
        }
        save(&format!("{dir}/{}_{w}x{h}.png", sc.name), w, h, &px, 3);
    } }
}
fn save(path: &str, w: u32, h: u32, px: &[u8], k: u32) {
    let mut big = vec![0u8; (w * k * h * k * 4) as usize];
    for y in 0..h * k { for x in 0..w * k { let (a, b) = (((y / k * w + x / k) * 4) as usize, ((y * w * k + x) * 4) as usize); big[b..b + 4].copy_from_slice(&px[a..a + 4]); } }
    std::fs::write(path, stage::png(w * k, h * k, &big)).unwrap();
}
