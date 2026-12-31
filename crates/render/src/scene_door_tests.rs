//! A leaf in the picture stops the creature and the shield where it is drawn.

use super::{Camera, Glide, Level, Pools, Shot};
use gem_core::doors::placement;
use gem_core::map::Biome;
use gem_core::tuning::DT;
use gem_core::{Mode, World};
use gem_matter::{Figure, Part, V, Zone, plan, yaw};
use std::f32::consts::{FRAC_PI_2, PI};

#[test]
fn a_leaf_at_half_a_step_fits_the_arm_and_the_shield_at_the_drawn_angle() {
    let mut w = World::lab(5);
    w.floor.rooms[0].biome = Biome::Timber;
    w.floor.ground.fill(0.);
    w.floor.ceil.fill(5.);
    w.floor.things.clear();
    w.props.clear();
    w.mobs.clear();
    w.lab_leaf(9., 7.);
    w.floor.doors[0].barred = false;
    let was = 0.421875 - gem_core::tuning::building::DOOR_OPEN_SPEED * DT * 0.5;
    w.floor.doors[0].open = was;
    let mut w = World::lab_on(w.floor);
    w.props.clear();
    w.mobs.clear();
    let (x, y) = w.floor.doors[0].center();
    let x = x + 0.95;
    (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);

    let ahead = 0.5;
    let mut glide = Glide::default();
    glide.follow(Some(&w), 1.);
    w.step(&Default::default());
    let now = w.floor.doors[0].open;
    assert!(now > was, "the hinge moved in the tick");
    let drawn = now - (now - was) * (1. - ahead);
    glide.follow(Some(&w), ahead);
    let id = w.lab_guard(8., 7., false);
    w.mobs[0].mode = Mode::Idle;
    w.lab_shield(Some(id));
    let mut reference = w.clone();
    reference.floor.doors[0].open = drawn;
    let before = w.save_pack();

    let mut level = Level::default();
    level.build(&w.floor);
    let shot = Shot {
        struck: &Default::default(), ready_shaft: None, placing: None, lamp: None, pack: None, pack_motion: &Default::default(), floor: &w.floor, world: Some(&w), events: &[],
        level: &level, cam: &Camera::default(), pools: &Pools::default(), glide: &glide, day: None,
        time: w.time, dt: DT * 0.5, alpha: ahead, even: true, still: false, socket_lit: false, departing: false,
    };
    let leaf = shot.door_pose(0);
    assert_eq!(leaf.open, drawn);
    assert_eq!(leaf.ground, 0.);

    let (panel, angle) = placement(&w.floor, &w.floor.doors[0], drawn);
    let mut m = w.mobs[0].clone();
    let mut endpoint = vec![];
    let mut expected = vec![];
    let mut shown = vec![];
    let mut spare = Default::default();
    let (mut arm, mut shield) = (false, false);
    'places: for along in [-0.8, -0.5, 0.] {
        for side in [-1., 1.] {
            for facing in [FRAC_PI_2, -FRAC_PI_2, 0., PI] {
                for n in 0..21 {
                    let at = panel + yaw(angle).go(V(side * (0.22 + n as f32 * 0.0375), along, 0.));
                    (m.x, m.y, m.px, m.py, m.face) = (at.0, at.1, at.0, at.1, angle + facing);
                    m.stand_in(&w, ahead, &mut endpoint, &mut spare);
                    m.stand_in(&reference, ahead, &mut expected, &mut spare);

                    if !arm && grain_moved(m.figure(), &endpoint, &expected, |z| matches!(z, Zone::ArmL | Zone::ArmR)) {
                        shot.fit_mob(&w, &m, w.drawn_mob_at(&m, ahead), &mut shown, &mut spare);
                        assert!(shown == expected, "the rendered arm follows the leaf at {at:?}");
                        arm = true;
                    }
                    // Find a case where only the shield needs to turn on the grip.
                    if !shield && endpoint == expected {
                        m.stand_shield(&w, ahead, &mut endpoint, &mut spare);
                        m.stand_shield(&reference, ahead, &mut expected, &mut spare);
                        if grain_moved(Figure::Shield, &endpoint, &expected, |_| true) {
                            shot.fit_mob_shield(&w, &m, w.drawn_mob_at(&m, ahead), &mut shown, &mut spare);
                            assert!(shown == expected, "the rendered shield rim follows the leaf at {at:?}");
                            shield = true;
                        }
                    }
                    if arm && shield { break 'places; }
                }
            }
        }
    }
    assert!(arm, "an exposed arm grain must respond differently at the two door angles");
    assert!(shield, "a shield grain must respond when only the rim touches the leaf");
    assert!(before == w.save_pack(), "fitting the picture leaves the world unchanged");
}

fn grain_moved(figure: Figure, a: &[Part], b: &[Part], zone: impl Fn(Zone) -> bool) -> bool {
    plan(figure).slots.iter().filter(|s| !s.core && zone(s.zone)).any(|s| {
        let k = s.part as usize;
        (a[k].put(s.at) - b[k].put(s.at)).len() > 0.02
    })
}
