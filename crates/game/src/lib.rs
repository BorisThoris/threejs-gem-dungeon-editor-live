//! Gem Dungeon: the program. `game` is the whole of it without a window; `shell` puts it in one, on the desktop or on a
//! canvas in a page.

pub mod beat;
pub mod card;
pub mod cloud;
#[cfg(not(target_arch = "wasm32"))]
pub mod aside;
pub mod daily;
#[cfg(not(target_arch = "wasm32"))]
pub mod friends;
#[cfg(not(target_arch = "wasm32"))]
pub mod trial;
pub mod game;
mod yard_voice;
mod output;
#[cfg(feature = "diagnostics")]
mod diagnostics;
pub mod hands;
mod keep;
pub mod keys;
#[cfg(not(target_arch = "wasm32"))]
mod measure;
pub mod mouse;
pub mod platform;
pub mod shell;
pub mod store;
#[cfg(not(target_arch = "wasm32"))]
pub mod workshop;
pub mod tools;
#[cfg(not(target_arch = "wasm32"))]
mod trace;

pub use shell::run;

/// The program's own icon, out of the game's own art: a gem at four times its size.
#[cfg(not(target_arch = "wasm32"))]
pub fn icon() -> (u32, u32, Vec<u8>) {
    use gem_art::{Atlas, Sprite};
    let a = Atlas::load();
    let r = a.rect(Sprite::Gem, 0, 0, 0);
    let (w, h) = (r.w as u32, r.h as u32);
    let k = (64 / w.max(h).max(1)).max(1);
    let mut out = vec![0; 64 * 64 * 4];
    let (ox, oy) = ((64 - w * k) / 2, (64 - h * k) / 2);
    for y in 0..h * k { for x in 0..w * k {
        let from = (((r.y as u32 + y / k) * a.w + r.x as u32 + x / k) * 4) as usize;
        let to = (((oy + y) * 64 + ox + x) * 4) as usize;
        out[to..to + 4].copy_from_slice(&a.color[from..from + 4]);
        if out[to + 3] > 0 { out[to + 3] = 255; }
    } }
    (64, 64, out)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() { console_error_panic_hook::set_once(); run(); }
