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
pub mod shock;
pub mod keys;
#[cfg(not(target_arch = "wasm32"))]
mod measure;
pub mod mouse;
pub mod platform;
pub mod shell;
pub mod store;
#[cfg(not(target_arch = "wasm32"))]
pub mod workshop;
pub mod worlds;
pub mod tools;
#[cfg(not(target_arch = "wasm32"))]
mod trace;

pub use shell::run;

/// The program's own icon: a gem, of the same grains as every other.
#[cfg(not(target_arch = "wasm32"))]
pub fn icon() -> (u32, u32, Vec<u8>) {
    const SIDE: u32 = 64;
    let p = gem_art::alone(gem_matter::Figure::Gem, SIDE);
    let mut out = vec![0; (SIDE * SIDE * 4) as usize];
    let (x, y) = ((SIDE - p.w) / 2, (SIDE - p.h) / 2);
    for (row, from) in p.rgba.chunks_exact(p.w as usize * 4).enumerate() { let to = ((y as usize + row) * SIDE as usize + x as usize) * 4; out[to..to + from.len()].copy_from_slice(from); }
    (SIDE, SIDE, out)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() { console_error_panic_hook::set_once(); run(); }
