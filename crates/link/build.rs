//! Sums up what the rules are made of, so that two machines can see whether they have the same: see `rules` in `lib.rs`.

use std::path::{Path, PathBuf};

fn all(at: &Path, o: &mut Vec<PathBuf>) {
    let Ok(d) = std::fs::read_dir(at) else { return };
    for f in d.flatten() { let p = f.path(); if p.is_dir() { all(&p, o) } else { o.push(p) } }
}

fn main() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("it lies among the others").to_path_buf();
    let mut files = vec![];
    for of in ["matter", "core", "link"] {
        for part in ["src", "rooms", "sheets", "data"] {
            let at = crates.join(of).join(part);
            if at.exists() { println!("cargo:rerun-if-changed={}", at.display()); all(&at, &mut files); }
        }
    }
    // By name and in one order, with one kind of slash and of line end: a checkout on Windows is the same rules.
    let mut files: Vec<(String, PathBuf)> = files.into_iter().map(|p| (p.strip_prefix(&crates).expect("found there").to_string_lossy().replace('\\', "/"), p)).collect();
    files.sort();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |b: u8| h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    for (name, p) in &files {
        name.bytes().for_each(&mut add);
        add(0);
        std::fs::read(p).expect("it was there a moment ago").into_iter().filter(|b| *b != b'\r').for_each(&mut add);
        add(0);
    }
    // Where sines come from the system's own library, two systems work out two worlds: there each is rules of its own. The matter's
    // `same.rs` has them for all alike.
    if !crates.join("matter/src/same.rs").exists() { std::env::var("TARGET").expect("cargo says it").bytes().for_each(&mut add); }
    println!("cargo:rustc-env=GEM_RULES={h}");
}
