//! Diagnostic floor plan of the same live room as a lab shot. Nothing here is loaded by the game.
use gem_core::{World, map::{SOLID, Tile, is_trap}};
use std::io::Write;

pub fn save(w: &World, path: &str) -> std::io::Result<()> {
    let (f, p) = (&w.floor, &w.player);
    let room = f.room_of(p.x, p.y);
    assert!(room >= 0, "stand inside a room before taking its plan");
    let tiles = || f.room_at.iter().enumerate().filter(|(i, r)| **r == room as i16 && f.tiles[*i].open())
        .map(|(i, _)| (i, i as i32 % f.w, i as i32 / f.w));
    let (x0, y0, x1, y1) = tiles().fold((f.w, f.h, 0, 0), |(l, t, r, b), (_, x, y)| (l.min(x), t.min(y), r.max(x+1), b.max(y+1)));
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    writeln!(out, r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}"><title>Seed {} · depth {} · {:?}</title>"#, x0-1, y0-1, x1-x0+2, y1-y0+2, f.seed, f.depth, f.rooms[room as usize].kind)?;
    for (i, x, y) in tiles() {
        let color = if f.flags[i] & SOLID != 0 { "625855" } else if f.tiles[i] == Tile::Water { "438394" } else { "d4b68b" };
        writeln!(out, r##"<rect x="{x}" y="{y}" width=".97" height=".97" fill="#{color}"/>"##)?;
    }
    for t in f.things.iter().filter(|t| !t.gone && t.room as i32 == room && is_trap(t.kind)) {
        writeln!(out, r##"<circle cx="{}" cy="{}" r=".37" fill="#cb432a"><title>{:?}</title></circle>"##, t.x, t.y, t.kind)?;
    }
    writeln!(out, r##"<path transform="translate({} {}) rotate({})" d="M.8 0L-.5 -.5L-.3 0L-.5 .5Z" fill="#0b5347" stroke="#fff" stroke-width=".08"/></svg>"##, p.x, p.y, p.face.to_degrees())?;
    out.flush()
}
