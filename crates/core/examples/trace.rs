use gem_core::{bot::Bot, map::*, *};
fn main() {
    let seed: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    let d = Delver::ALL[seed as usize % 5];
    let mut w = World::new(seed * 7919 + 5, d);
    let mut b = Bot::new(seed % 2 == 0);
    for n in 0..60 * 60 * 2 {
        let i = b.play(&w); w.step(&i);
        if n % 300 == 0 { println!("{:.0}s room {} at {:.1},{:.1} mv {:.2},{:.2} gems {} lives {} {} prompt {:?} goal {}", w.time, w.player.room, w.player.x, w.player.y, i.mx, i.my, w.player.gems, w.player.lives, w.warden_says, w.prompt.as_ref().map(|p| &p.text), b.goal_text(&w)); }
        for e in &w.events { if !matches!(e.kind, Ev::Step | Ev::WardenStep | Ev::DoorOpen | Ev::DoorShut | Ev::ToadCroak | Ev::EnterRoom) { print!("{:?} ", e.kind); } }
        w.events.clear();
        if w.phase == Phase::Lost { break; }
    }
    let f = &w.floor;
    for y in 0..f.h { let l: String = (0..f.w).map(|x| { let i = (y * f.w + x) as usize;
        if (w.player.x as i32, w.player.y as i32) == (x, y) { '@' } else if let Some(t) = f.things.iter().find(|t| !t.gone && t.x as i32 == x && t.y as i32 == y) { match t.kind { ThingKind::Gem => '*', ThingKind::Stairs => '>', ThingKind::Spikes | ThingKind::Dart | ThingKind::Flag => '^', ThingKind::Chest => 'C', _ if t.solid => 'o', _ => ',' } } else if f.door_at[i] >= 0 { '+' } else { match f.tiles[i] { Tile::Void => ' ', Tile::Wall => '#', Tile::Water => '~', _ => '.' } } }).collect(); println!("{l}"); }
}
