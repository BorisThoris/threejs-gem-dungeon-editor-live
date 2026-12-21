// A game has no console window behind it. `--autoplay` output still reaches a redirected stdout.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() { gem_dungeon::run(); }
