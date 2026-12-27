//! When the Harrier dives or enters, its body has to fit through the room.

use gem_core::map::{MobKind, Tile};
use gem_core::state::{Ev, Input, Mode};
use gem_core::tuning::HARRIER_CORE;
use gem_core::World;
use gem_matter::V;

fn hall() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.floor.things.clear();
    w.lab_beast(MobKind::Harrier, 9.5, 5.65);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.stood) = (9.5, 7.5, 9.5, 7.5, (9.5, 7.5));
    w
}

#[test]
fn the_harriers_body_cannot_dive_through_a_wall() {
    for wall in [false, true] {
        let mut w = hall();
        if wall {
            for x in 7..=12 {
                let i = w.floor.idx(x as f32 + 0.5, 6.5);
                w.floor.tiles[i] = Tile::Wall;
            }
        }
        let m = &mut w.mobs[0];
        (m.gone, m.h, m.tx, m.ty) = (false, 1.6, 9.5, 7.5);
        m.set(Mode::Attack);
        m.t = 0.31;
        w.step(&Input::default());
        let m = &w.mobs[0];
        if wall {
            assert!(m.y + HARRIER_CORE.0 <= 6. && m.h > 0., "the body is at {}, {} high", m.y, m.h);
            assert_eq!(m.mode, Mode::Stagger);
            assert!(!w.events.iter().any(|e| e.kind == Ev::Hurt));
            assert!(!w.floor.body_shut(V(m.x, m.y, m.z + m.h + HARRIER_CORE.1), HARRIER_CORE.0));
        } else {
            assert!(m.y > 6., "the unobstructed dive moves through the same coordinates");
        }
    }
}

#[test]
fn the_harrier_enters_below_the_ceiling() {
    let mut w = hall();
    w.mobs[0].timer = 0.;
    let (r, lift) = HARRIER_CORE;
    for _ in 0..180 {
        w.step(&Input::default());
        let m = &w.mobs[0];
        if m.gone { continue; }
        let core = V(m.x, m.y, m.z + m.h + lift);
        assert!(m.h > 0. && core.2 + r <= w.floor.ceil_at(m.x, m.y));
        assert!(!w.floor.body_shut(core, r), "the first place it appears has room for its body");
        return;
    }
    panic!("no clear entrance in an open room");
}

#[test]
fn a_blast_drops_the_harrier_through_the_air_before_it_touches_down() {
    let mut w = hall();
    let m = &mut w.mobs[0];
    (m.gone, m.h) = (false, 1.6);
    m.set(Mode::Stagger);
    m.timer = 3.;
    let (x, y) = (m.x, m.y);
    w.lab_bomb(x, y);
    for _ in 0..90 {
        w.events.clear();
        w.step(&Input::default());
        let m = &w.mobs[0];
        if m.mode == Mode::Down {
            assert!(m.h > 0. && m.h <= 1.6 && !m.grounded(), "the blast takes away lift at {}", m.h);
            assert!(!w.events.iter().any(|e| e.kind == Ev::HarrierDown));
            for _ in 0..90 {
                w.events.clear();
                w.step(&Input::default());
                if !w.events.iter().any(|e| e.kind == Ev::HarrierDown) { continue; }
                let m = &w.mobs[0];
                assert_eq!(m.h, 0.);
                assert!(m.grounded());
                return;
            }
            panic!("the falling creature never touched down");
        }
    }
    panic!("the blast never reached the creature");
}
